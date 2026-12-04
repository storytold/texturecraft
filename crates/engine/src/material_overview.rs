//! A bounded, disposable material image for a viewport with a cold composite.
use std::sync::Arc;

use texturecraft_compose::{BakedMaps, Composite, DisplayKind, Inputs, all_tiles, composite_tiles, kinds_for, tile_bytes};
use texturecraft_core::{AoMixing, Channel, LayerId};
use texturecraft_geom::{Mesh, UvGBuffer};
use texturecraft_texel::TILE;

use crate::Session;

/// Packed display maps, sampled across the entire atlas before full-size tiles arrive.
pub struct MaterialOverview {
    pub size: (u32, u32),
    pub maps: Vec<(DisplayKind, Vec<u8>)>,
}

pub enum ViewportOverview {
    Material(MaterialOverview),
    Mask { size: (u32, u32), rgba: Vec<u8> },
}

impl Session {
    /// Evaluate the ordinary material stack on a small UV grid, sharing its source pixels,
    /// images and bakes. This never enters a paint, undo or export cache.
    pub fn material_overview(&self, ts: usize, max_edge: u32) -> Option<MaterialOverview> {
        let project = self.solo_view();
        self.with_inputs(ts, |inputs| {
            let inputs = Inputs { project: project.as_ref().unwrap_or(inputs.project), block_scales: inputs.block_scales.clone(), ..*inputs };
            match build_overview(&inputs, &self.mesh, None, max_edge)? {
                ViewportOverview::Material(material) => Some(material),
                ViewportOverview::Mask { .. } => None,
            }
        })
    }

    /// Own the inputs so the viewport can prepare a disposable image off the UI thread.
    pub fn viewport_overview_job(&self, ts: usize, mask: Option<LayerId>, max_edge: u32) -> Option<impl FnOnce() -> Option<ViewportOverview> + Send + use<>> {
        let cache = self.caches.get(ts)?;
        let project = mask.is_none().then(|| self.solo_view()).flatten().unwrap_or_else(|| self.doc.project.clone());
        let mesh = self.mesh.clone();
        let gbuf = cache.gbuf.clone();
        let pixels = self.doc.pixels.clone();
        let baked = self.doc.baked.get(&ts).cloned().unwrap_or_default();
        let images = self.images.clone();
        Some(move || {
            let inputs = Inputs {
                project: &project,
                ts,
                mesh: &mesh,
                gbuf: &gbuf,
                pixels: &pixels,
                baked: &baked,
                block_scales: project.texture_sets.get(ts)?.block_scales(),
                preview: None,
                images: &images,
                bounds: mesh.bounds(),
            };
            build_overview(&inputs, &mesh, mask, max_edge)
        })
    }
}

fn build_overview(inputs: &Inputs, mesh: &Arc<Mesh>, mask: Option<LayerId>, max_edge: u32) -> Option<ViewportOverview> {
    let set = inputs.project.texture_sets.get(inputs.ts)?;
    let (w, h) = set.size();
    let limit = max_edge.clamp(TILE, 256);
    let mut step = 1;
    while w.max(h) / step > limit {
        step *= 2;
    }
    let (width, height) = ((w / step).max(1), (h / step).max(1));
    let source = inputs.gbuf;

    // Reuse the full UV raster to avoid traversing the mesh again for an overview
    let positions = (0..height).flat_map(|y| {
        (0..width).map(move |x| {
            let sx = ((x as u64 * 2 + 1) * w as u64 / (2 * width as u64)) as usize;
            let sy = ((y as u64 * 2 + 1) * h as u64 / (2 * height as u64)) as usize;
            sy * w as usize + sx
        })
    });
    let (tri, bary) =
        positions.map(|i| (source.tri.get(i).copied().unwrap_or(texturecraft_geom::NO_TRI), source.bary.get(i).copied().unwrap_or_default())).unzip();
    let gbuf = Arc::new(UvGBuffer { width, height, tri, bary, overlaps: 0, shared_surfaces: false });
    let channels = set.channel_list();
    let scales = set.block_scales().at_reduced_resolution(step);
    let small = Inputs { gbuf: &gbuf, block_scales: scales.clone(), ..*inputs };
    if let Some(id) = mask {
        let size = (width, height);
        let gray = texturecraft_compose::mask_image_sized(&small, id, size)?;
        let rgba = gray.into_iter().flat_map(|g| [g, g, g, 255]).collect();
        return Some(ViewportOverview::Mask { size, rgba });
    }
    let mut composite = Composite { block_scales: scales, ..Composite::with_size(&channels, width, height) };
    let tiles = all_tiles(width, height);
    composite_tiles(&small, &mut composite, &tiles);
    let (block_width, block_height) = set.block_size();
    let block = ((block_width / step).max(1), (block_height / step).max(1));
    let has_coverage = gbuf.tri.iter().any(|&triangle| triangle != texturecraft_geom::NO_TRI);
    let padding = crate::session::DisplayPadding::new(mesh, set, &gbuf, has_coverage, block);
    padding.apply_to_tiles(&mut composite, &tiles);
    let maps = pack_overview(&composite, inputs.baked, set.ao_mixing, &channels, &tiles);
    Some(ViewportOverview::Material(MaterialOverview { size: (width, height), maps }))
}

fn pack_overview(composite: &Composite, baked: &BakedMaps, ao_mixing: AoMixing, channels: &[Channel], tiles: &[(u32, u32)]) -> Vec<(DisplayKind, Vec<u8>)> {
    let (width, height) = (composite.resolution, composite.height);
    kinds_for(channels)
        .map(|kind| {
            let stride = kind.bytes_per_texel();
            let mut image = vec![0; width as usize * height as usize * stride];
            for &(tx, ty) in tiles {
                let data = tile_bytes(composite, baked, ao_mixing, kind, tx, ty);
                let (left, top) = (tx * TILE, ty * TILE);
                let row_bytes = (width - left).min(TILE) as usize * stride;
                for (row, src) in data.chunks_exact(TILE as usize * stride).take((height - top) as usize).enumerate() {
                    let offset = ((top as usize + row) * width as usize + left as usize) * stride;
                    image[offset..offset + row_bytes].copy_from_slice(&src[..row_bytes]);

                    // A preview tile can span several mixed-resolution UDIM blocks
                    if kind == DisplayKind::Extra {
                        for (x, px) in image[offset..offset + row_bytes].chunks_exact_mut(stride).enumerate() {
                            px[3] = (-32.0 * composite.block_scales.at(left + x as u32, top + row as u32).log2()).round().clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            }
            (kind, image)
        })
        .collect()
}
