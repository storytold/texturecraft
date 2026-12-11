//! World-space 3D Gaussian blur over covered surface texels, continuous across UV seams

use std::sync::LazyLock;

use rayon::prelude::*;
use texturecraft_core::Blur3d;

use crate::blur_cell::BlurCell;
use crate::cell_table::CellTable;
use crate::eval::Inputs;
use crate::surface_points::SurfacePoints;
use crate::surface_points_cache::SurfacePointsCache;

/// Gaussian standard deviation relative to the blur radius (`sigma = R / 2.5`)
const SIGMA_DIVISOR: f32 = 2.5;

/// Exponent scale at `d = R`: `R^2 / (2 * sigma^2) = SIGMA_DIVISOR^2 / 2`
const GAUSSIAN_EXPONENT_AT_RADIUS: f32 = 0.5 * SIGMA_DIVISOR * SIGMA_DIVISOR;

/// Intervals in the precomputed Gaussian weight LUT over `d^2 / R^2` in `[0, 1]` (max error < 5e-6)
const GAUSSIAN_LUT_STEPS: usize = 512;

/// Narrowest extent of the mesh bounds used when turning a radius fraction into world units
const MIN_BOUNDS_EXTENT: f32 = 1e-6;

/// Smallest cell size as a fraction of the bounds' longest side so cell coordinates stay well inside `i32`
const MIN_CELL_FRACTION: f32 = 1e-5;

/// Minimum accumulated weight to divide by (below this, a texel keeps its original value)
const MIN_WEIGHT: f32 = 1e-12;

/// Initial hash table capacity cap to avoid over-allocating before knowing cell count
const MAX_INITIAL_TABLE_CELLS: usize = 1 << 18;

static CACHE: SurfacePointsCache = SurfacePointsCache::new();

static GAUSSIAN_LUT: LazyLock<[f32; GAUSSIAN_LUT_STEPS + 1]> = LazyLock::new(|| {
    std::array::from_fn(|index| {
        let u = index as f32 / GAUSSIAN_LUT_STEPS as f32;
        (-u * GAUSSIAN_EXPONENT_AT_RADIUS).exp()
    })
});

/// World-space 3D blur of whole-atlas premultiplied `stack_values` (`comps` values per texel: 1 for
/// masks, 4 for content), returning the blurred texels over `output_region` (`(x0, y0, w, h)`).
/// Uncovered texels stay untouched.
pub(crate) fn blur_3d(
    inputs: &Inputs,
    geometry: u64,
    blur: Blur3d,
    stack_values: &[f32],
    comps: usize,
    output_region: (u32, u32, u32, u32),
    opacity: f32,
) -> Vec<f32> {
    let (atlas_w, atlas_h) = (inputs.gbuf.width, inputs.gbuf.height);
    let (out_x, out_y, out_w, out_h) = output_region;
    let mut output = copy_region(stack_values, comps, (atlas_w, atlas_h), output_region);

    let radius = blur.clamped_radius();
    if radius <= 0.0 || opacity <= 0.0 || out_w == 0 || out_h == 0 || comps == 0 || comps > 4 {
        return output;
    }

    let longest = (inputs.bounds.1 - inputs.bounds.0).max_element().max(MIN_BOUNDS_EXTENT);
    let world_radius = radius * longest;
    if !world_radius.is_finite() || world_radius <= 0.0 {
        return output;
    }

    let surface = CACHE.get_or_build(geometry, || SurfacePoints::build(inputs));
    if surface.texels.is_empty() {
        return output;
    }

    // Clamp grid subdivisions so cells never shrink below typical texel spacing or risk integer overflow
    let desired_subdivisions = blur.subdivisions();
    let min_cell = (longest * MIN_CELL_FRACTION).max(MIN_BOUNDS_EXTENT);
    let max_useful = if surface.texel_spacing > min_cell {
        (world_radius / surface.texel_spacing).ceil().clamp(1.0, desired_subdivisions as f32) as i32
    } else {
        desired_subdivisions
    };
    let subdivisions = desired_subdivisions.min(max_useful).max(1);
    let cell_size = (world_radius / subdivisions as f32).max(min_cell);
    let inv_cell = 1.0 / cell_size;

    // Splat all covered texels in the atlas into occupied 3D grid cells and record output-region membership
    let initial_cells = (surface.texels.len() / 8).clamp(16, MAX_INITIAL_TABLE_CELLS);
    let mut table = CellTable::with_capacity(initial_cells);
    let mut cells: Vec<BlurCell> = Vec::with_capacity(initial_cells);
    let mut cell_coords: Vec<[i32; 3]> = Vec::with_capacity(initial_cells);
    let mut output_counts: Vec<u32> = Vec::with_capacity(initial_cells);
    let mut output_members: Vec<(u32, u32)> = Vec::new();
    let out_right = out_x.saturating_add(out_w);
    let out_bottom = out_y.saturating_add(out_h);
    let full_atlas = out_x == 0 && out_y == 0 && out_w == atlas_w && out_h == atlas_h;
    if full_atlas {
        output_members.reserve(surface.texels.len());
    }

    for (surface_index, ((&texel, &pos), &area)) in surface.texels.iter().zip(&surface.positions).zip(&surface.areas).enumerate() {
        let pixel_start = texel as usize * comps;
        let Some(pixel) = stack_values.get(pixel_start..pixel_start + comps) else { continue };

        let coord = cell_coord(pos, inv_cell);
        let (cell_id, inserted) = table.get_or_insert(coord, cells.len() as u32);
        if inserted {
            cells.push(BlurCell::EMPTY);
            cell_coords.push(coord);
            output_counts.push(0);
        }

        if let Some(cell) = cells.get_mut(cell_id as usize) {
            for (sum, &val) in cell.val_sum.iter_mut().zip(pixel) {
                *sum += val * area;
            }
            cell.pos[0] += pos[0] * area;
            cell.pos[1] += pos[1] * area;
            cell.pos[2] += pos[2] * area;
            cell.area_sum += area;

            let in_output = if full_atlas {
                true
            } else {
                let (tx, ty) = (texel % atlas_w, texel / atlas_w);
                tx >= out_x && tx < out_right && ty >= out_y && ty < out_bottom
            };
            if in_output {
                if let Some(count) = output_counts.get_mut(cell_id as usize) {
                    *count = count.saturating_add(1);
                }
                output_members.push((cell_id, surface_index as u32));
            }
        }
    }

    if output_members.is_empty() {
        return output;
    }

    for cell in &mut cells {
        cell.finalize_centroid();
    }

    // Group output texels contiguously by cell so each cell probes the neighbour stencil once
    let mut cell_offsets = Vec::with_capacity(cells.len() + 1);
    let mut running = 0usize;
    for &count in &output_counts {
        cell_offsets.push(running);
        running = running.saturating_add(count as usize);
    }
    cell_offsets.push(running);

    let mut cursors = cell_offsets[..cells.len()].to_vec();
    let mut cell_texels = vec![0u32; running];
    for &(cell_id, surface_index) in &output_members {
        if let Some(cursor) = cursors.get_mut(cell_id as usize) {
            if let Some(slot) = cell_texels.get_mut(*cursor) {
                *slot = surface_index;
            }
            *cursor = cursor.saturating_add(1);
        }
    }

    // Gather in parallel per occupied cell over the precomputed spherical stencil
    let stencil = spherical_stencil(subdivisions);
    let lut = &*GAUSSIAN_LUT;
    let radius_sq = world_radius * world_radius;
    let inv_radius_sq_lut = GAUSSIAN_LUT_STEPS as f32 / radius_sq;

    let mut gathered = vec![[0.0f32; 4]; cell_texels.len()];
    let mut work: Vec<(usize, &mut [[f32; 4]])> = Vec::with_capacity(cells.len());
    let mut remaining = gathered.as_mut_slice();
    for (cell_id, &count) in output_counts.iter().enumerate() {
        let count = count as usize;
        if count == 0 {
            continue;
        }

        let (slice, rest) = remaining.split_at_mut(count);
        remaining = rest;
        work.push((cell_id, slice));
    }

    work.into_par_iter().for_each_init(
        || Vec::with_capacity(stencil.len()),
        |neighbours, (cell_id, dst)| {
            let Some(&[cx, cy, cz]) = cell_coords.get(cell_id) else { return };
            let (Some(&start), Some(&end)) = (cell_offsets.get(cell_id), cell_offsets.get(cell_id + 1)) else { return };
            let Some(texel_slice) = cell_texels.get(start..end) else { return };

            neighbours.clear();
            for &[dx, dy, dz] in &stencil {
                if let Some(nb_id) = table.get([cx.saturating_add(dx), cy.saturating_add(dy), cz.saturating_add(dz)])
                    && let Some(&nb) = cells.get(nb_id as usize)
                {
                    neighbours.push(nb);
                }
            }

            if comps == 1 {
                gather_scalar(texel_slice, dst, (&surface, stack_values), neighbours, (radius_sq, inv_radius_sq_lut, lut), opacity);
            } else {
                gather_rgba(texel_slice, dst, (&surface, stack_values), comps, neighbours, (radius_sq, inv_radius_sq_lut, lut), opacity);
            }
        },
    );

    // Scatter blurred covered texels into the output region (uncovered texels stay untouched)
    for (&surface_index, blurred) in cell_texels.iter().zip(&gathered) {
        let Some(&texel) = surface.texels.get(surface_index as usize) else { continue };
        let dst_index = if full_atlas {
            texel as usize
        } else {
            let (tx, ty) = (texel % atlas_w, texel / atlas_w);
            ((ty - out_y) * out_w + (tx - out_x)) as usize
        };
        let dst_start = dst_index * comps;
        if let Some(dst) = output.get_mut(dst_start..dst_start + comps) {
            dst.copy_from_slice(&blurred[..comps]);
        }
    }

    output
}

#[inline]
fn lookup_gaussian(dist_sq: f32, inv_radius_sq_lut: f32, lut: &[f32; GAUSSIAN_LUT_STEPS + 1]) -> f32 {
    let scaled = dist_sq * inv_radius_sq_lut;
    let index = (scaled as usize).min(GAUSSIAN_LUT_STEPS - 1);
    let frac = scaled - index as f32;
    let low = lut.get(index).copied().unwrap_or(0.0);
    let high = lut.get(index + 1).copied().unwrap_or(low);
    low + (high - low) * frac
}

fn gather_scalar(
    texel_slice: &[u32],
    dst: &mut [[f32; 4]],
    (surface, stack_values): (&SurfacePoints, &[f32]),
    neighbours: &[BlurCell],
    (radius_sq, inv_radius_sq_lut, lut): (f32, f32, &[f32; GAUSSIAN_LUT_STEPS + 1]),
    opacity: f32,
) {
    for (&surface_index, out_val) in texel_slice.iter().zip(dst.iter_mut()) {
        let (Some(&texel), Some(&pos)) = (surface.texels.get(surface_index as usize), surface.positions.get(surface_index as usize)) else {
            continue;
        };
        let orig = stack_values.get(texel as usize).copied().unwrap_or(0.0);

        let mut acc = 0.0f32;
        let mut weight_sum = 0.0f32;
        for nb in neighbours {
            let dx = pos[0] - nb.pos[0];
            let dy = pos[1] - nb.pos[1];
            let dz = pos[2] - nb.pos[2];
            let dist_sq = dx * dx + dy * dy + dz * dz;
            if dist_sq <= radius_sq {
                let gaussian = lookup_gaussian(dist_sq, inv_radius_sq_lut, lut);
                acc += nb.val_sum[0] * gaussian;
                weight_sum += nb.area_sum * gaussian;
            }
        }

        out_val[0] = if weight_sum > MIN_WEIGHT { orig + (acc / weight_sum - orig) * opacity } else { orig };
    }
}

fn gather_rgba(
    texel_slice: &[u32],
    dst: &mut [[f32; 4]],
    (surface, stack_values): (&SurfacePoints, &[f32]),
    comps: usize,
    neighbours: &[BlurCell],
    (radius_sq, inv_radius_sq_lut, lut): (f32, f32, &[f32; GAUSSIAN_LUT_STEPS + 1]),
    opacity: f32,
) {
    for (&surface_index, out_val) in texel_slice.iter().zip(dst.iter_mut()) {
        let (Some(&texel), Some(&pos)) = (surface.texels.get(surface_index as usize), surface.positions.get(surface_index as usize)) else {
            continue;
        };
        let orig_start = texel as usize * comps;
        let Some(orig) = stack_values.get(orig_start..orig_start + comps) else { continue };

        let mut acc0 = 0.0f32;
        let mut acc1 = 0.0f32;
        let mut acc2 = 0.0f32;
        let mut acc3 = 0.0f32;
        let mut weight_sum = 0.0f32;
        for nb in neighbours {
            let dx = pos[0] - nb.pos[0];
            let dy = pos[1] - nb.pos[1];
            let dz = pos[2] - nb.pos[2];
            let dist_sq = dx * dx + dy * dy + dz * dz;
            if dist_sq <= radius_sq {
                let gaussian = lookup_gaussian(dist_sq, inv_radius_sq_lut, lut);
                acc0 += nb.val_sum[0] * gaussian;
                acc1 += nb.val_sum[1] * gaussian;
                acc2 += nb.val_sum[2] * gaussian;
                acc3 += nb.val_sum[3] * gaussian;
                weight_sum += nb.area_sum * gaussian;
            }
        }

        if weight_sum > MIN_WEIGHT {
            let inv_weight = 1.0 / weight_sum;
            let acc = [acc0, acc1, acc2, acc3];
            for ((slot, &orig_v), &acc_v) in out_val.iter_mut().zip(orig).zip(&acc).take(comps) {
                *slot = orig_v + (acc_v * inv_weight - orig_v) * opacity;
            }
        } else {
            for (slot, &orig_v) in out_val.iter_mut().zip(orig).take(comps) {
                *slot = orig_v;
            }
        }
    }
}

/// Copy `output_region` out of a full-atlas buffer (`atlas_w × atlas_h`, `comps` values per texel)
fn copy_region(stack_values: &[f32], comps: usize, (atlas_w, atlas_h): (u32, u32), (out_x, out_y, out_w, out_h): (u32, u32, u32, u32)) -> Vec<f32> {
    if out_x == 0 && out_y == 0 && out_w == atlas_w && out_h == atlas_h {
        return stack_values.to_vec();
    }

    let mut out = vec![0.0f32; out_w as usize * out_h as usize * comps];
    let row_floats = out_w as usize * comps;
    for row in 0..out_h as usize {
        let src_start = ((out_y as usize + row) * atlas_w as usize + out_x as usize) * comps;
        let dst_start = row * row_floats;
        if let (Some(src), Some(dst)) = (stack_values.get(src_start..src_start + row_floats), out.get_mut(dst_start..dst_start + row_floats)) {
            dst.copy_from_slice(src);
        }
    }
    out
}

#[inline]
fn cell_coord(pos: [f32; 3], inv_cell: f32) -> [i32; 3] {
    [(pos[0] * inv_cell).floor() as i32, (pos[1] * inv_cell).floor() as i32, (pos[2] * inv_cell).floor() as i32]
}

/// Conservative integer cell offsets that can hold any point strictly within `subdivisions` cells of a cell
fn spherical_stencil(subdivisions: i32) -> Vec<[i32; 3]> {
    let limit = subdivisions * subdivisions;
    let mut offsets = Vec::new();
    for dz in -subdivisions..=subdivisions {
        let az = (dz.abs() - 1).max(0);
        let az2 = az * az;
        for dy in -subdivisions..=subdivisions {
            let ay = (dy.abs() - 1).max(0);
            let ayz2 = ay * ay + az2;
            if ayz2 >= limit {
                continue;
            }
            for dx in -subdivisions..=subdivisions {
                let ax = (dx.abs() - 1).max(0);
                if ax * ax + ayz2 < limit {
                    offsets.push([dx, dy, dz]);
                }
            }
        }
    }
    offsets
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use texturecraft_core::{Blur3d, Channel, Effect, EffectKind, Fill, Filter, Layer, LayerKind, Mask, MaskBackground, Project, Source, TextureSet};
    use texturecraft_geom::glam::{Vec2, Vec3};
    use texturecraft_geom::{Mesh, UvGBuffer, primitives};
    use texturecraft_texel::{TileImage, to_u16};

    use crate::eval::{Composite, Inputs, all_tiles, composite_tiles};
    use crate::store::{BakedMaps, ImageStore, PixelStore};

    /// A 2 × 1 plane split at x = 0 into two UV islands separated by an uncovered gap:
    /// left half x in [-1, 0] -> u in [0.0, 0.25], right half x in [0, 1] -> u in [0.75, 1.0]
    fn seam_plane() -> Mesh {
        let positions = vec![
            Vec3::new(-1.0, -0.5, 0.0),
            Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::new(-1.0, 0.5, 0.0),
            Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(1.0, -0.5, 0.0),
            Vec3::new(1.0, 0.5, 0.0),
            Vec3::new(0.0, 0.5, 0.0),
        ];
        let uvs = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(0.25, 0.0),
            Vec2::new(0.25, 1.0),
            Vec2::new(0.0, 1.0),
            Vec2::new(0.75, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.75, 1.0),
        ];
        let indices = vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];
        Mesh::from_parts(positions, None, uvs, indices, "seam").unwrap()
    }

    /// The same 2 × 1 plane without a UV seam: x in [-1, 1] -> u in [0.0, 1.0]
    fn seamless_plane() -> Mesh {
        let positions = vec![Vec3::new(-1.0, -0.5, 0.0), Vec3::new(1.0, -0.5, 0.0), Vec3::new(1.0, 0.5, 0.0), Vec3::new(-1.0, 0.5, 0.0)];
        let uvs = vec![Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
        let indices = vec![0, 1, 2, 0, 2, 3];
        Mesh::from_parts(positions, None, uvs, indices, "seamless").unwrap()
    }

    struct SeamSetup {
        mesh: Mesh,
        gbuf: UvGBuffer,
        project: Project,
        pixels: PixelStore,
        baked: BakedMaps,
        images: ImageStore,
        res: u32,
    }

    /// Mesh with a black base fill under a white fill masked white on `x < res / 2` and black on `x >= res / 2`
    fn mask_setup(mesh: Mesh, res: u32, filter: Option<Filter>) -> SeamSetup {
        let gbuf = UvGBuffer::new(&mesh, 0, res, res);
        let mut project = Project::new("seam", "");
        project.texture_sets.push(TextureSet::new("Seam", 0, res));

        let black_id = project.alloc_id();
        let mut black_fill = Fill::default();
        black_fill.sources.insert(Channel::BaseColor, Source::Uniform([0.0, 0.0, 0.0]));
        let black_layer = Layer::new(black_id, "Black", LayerKind::Fill(black_fill), &[Channel::BaseColor]);
        project.insert_layer(0, black_layer, None, false).unwrap();

        let layer_id = project.alloc_id();
        let mut fill = Fill::default();
        fill.sources.insert(Channel::BaseColor, Source::Uniform([1.0, 1.0, 1.0]));
        let mut layer = Layer::new(layer_id, "White", LayerKind::Fill(fill), &[Channel::BaseColor]);

        let paint_id = project.alloc_id();
        let mut mask = Mask::new(MaskBackground::Black);
        mask.effects.push(Effect::new(paint_id, EffectKind::Paint));
        if let Some(filter) = filter {
            let filter_id = project.alloc_id();
            mask.effects.push(Effect::new(filter_id, EffectKind::Filter(filter)));
        }
        layer.mask = Some(mask);
        project.insert_layer(0, layer, None, false).unwrap();

        // Mask paint tiles hold two components: premultiplied value and coverage
        let mut pixels = PixelStore::default();
        let mut mask_img = TileImage::new(res, res, 2);
        for y in 0..res {
            for x in 0..res / 2 {
                mask_img.set(x, y, &[to_u16(1.0), to_u16(1.0)]);
            }
        }
        pixels.masks.insert(paint_id, mask_img);

        SeamSetup { mesh, gbuf, project, pixels, baked: BakedMaps::default(), images: ImageStore::default(), res }
    }

    /// Seam plane with white mask on the left island and black on the right island
    fn seam_mask_setup(res: u32, filter: Option<Filter>) -> SeamSetup {
        mask_setup(seam_plane(), res, filter)
    }

    fn composite_setup(setup: &SeamSetup, tiles: &[(u32, u32)]) -> Composite {
        let inputs = Inputs {
            project: &setup.project,
            ts: 0,
            mesh: &setup.mesh,
            gbuf: &setup.gbuf,
            pixels: &setup.pixels,
            baked: &setup.baked,
            block_scales: setup.project.texture_sets[0].block_scales(),
            preview: None,
            images: &setup.images,
            bounds: setup.mesh.bounds(),
        };
        let mut out = Composite::new(&setup.project.texture_sets[0].channel_list(), setup.res);
        composite_tiles(&inputs, &mut out, tiles);
        out
    }

    #[test]
    fn blur_3d_is_continuous_across_uv_seam_unlike_2d_blur() {
        let res = 128;
        let row = res / 2;
        let left_seam = res / 4 - 1;
        let right_seam = (3 * res) / 4;
        let uncovered_x = res / 2;

        // 2D Blur stops at UV island boundaries and leaves a full step across the 3D seam
        let setup_2d = seam_mask_setup(res, Some(Filter::Blur { radius: 64.0, wrap: false }));
        let out_2d = composite_setup(&setup_2d, &all_tiles(res, res));
        let left_2d = out_2d.value(Channel::BaseColor, left_seam, row)[0];
        let right_2d = out_2d.value(Channel::BaseColor, right_seam, row)[0];
        assert!((left_2d - right_2d).abs() > 0.9, "2D blur leaves a jump at the seam: {left_2d} vs {right_2d}");

        // 3D Blur averages across the seam in world space, matching a seamless plane at the same 3D positions
        let blur = Filter::Blur3d(Blur3d { radius: 0.25, quality: 0.5 });
        let setup_3d = seam_mask_setup(res, Some(blur.clone()));
        let out_3d = composite_setup(&setup_3d, &all_tiles(res, res));
        let seamless_res = res / 2;
        let setup_seamless = mask_setup(seamless_plane(), seamless_res, Some(blur));
        let out_seamless = composite_setup(&setup_seamless, &all_tiles(seamless_res, seamless_res));

        let far_left = out_3d.value(Channel::BaseColor, 1, row)[0];
        let left_3d = out_3d.value(Channel::BaseColor, left_seam, row)[0];
        let right_3d = out_3d.value(Channel::BaseColor, right_seam, row)[0];
        let far_right = out_3d.value(Channel::BaseColor, res - 2, row)[0];

        // At seamless_res = res / 2, texels (seamless_res/2 - 1) and (seamless_res/2) sit at the exact same 3D x as left_seam and right_seam
        let seamless_left = out_seamless.value(Channel::BaseColor, seamless_res / 2 - 1, seamless_res / 2)[0];
        let seamless_right = out_seamless.value(Channel::BaseColor, seamless_res / 2, seamless_res / 2)[0];
        assert!(
            (left_3d - seamless_left).abs() < 0.03 && (right_3d - seamless_right).abs() < 0.03,
            "seam matches seamless surface: seam=({left_3d}, {right_3d}), seamless=({seamless_left}, {seamless_right})"
        );
        assert!((left_3d + right_3d - 1.0).abs() < 0.02, "symmetric across seam: {left_3d} + {right_3d}");
        assert!(far_left > left_3d + 0.1 && right_3d > far_right + 0.1, "smooth ramp across both islands: {far_left} > {left_3d} ~ {right_3d} > {far_right}");

        // Uncovered texels in the UV gap stay untouched at the default BaseColor
        let default_base = Channel::BaseColor.default_value();
        let uncovered_3d = out_3d.value(Channel::BaseColor, uncovered_x, row);
        assert_eq!(uncovered_3d, out_2d.value(Channel::BaseColor, uncovered_x, row));
        assert!(uncovered_3d.iter().zip(default_base).all(|(a, b)| (a - b).abs() < 1e-4), "uncovered texel stays default: {uncovered_3d:?}");
    }

    #[test]
    fn blur_3d_radius_zero_is_identity() {
        let res = 64;
        let unfiltered = seam_mask_setup(res, None);
        let zero_blur = seam_mask_setup(res, Some(Filter::Blur3d(Blur3d { radius: 0.0, quality: 0.5 })));
        let out_plain = composite_setup(&unfiltered, &all_tiles(res, res));
        let out_zero = composite_setup(&zero_blur, &all_tiles(res, res));

        assert_eq!(out_zero.channels[&Channel::BaseColor], out_plain.channels[&Channel::BaseColor]);
    }

    #[test]
    fn blur_3d_subset_of_tiles_matches_whole_set() {
        let res = 128;
        let setup = seam_mask_setup(res, Some(Filter::Blur3d(Blur3d { radius: 0.15, quality: 0.5 })));
        let whole = composite_setup(&setup, &all_tiles(res, res));
        let subset = composite_setup(&setup, &[(0, 0)]);

        for y in 0..64 {
            for x in 0..64 {
                assert_eq!(
                    subset.value(Channel::BaseColor, x, y),
                    whole.value(Channel::BaseColor, x, y),
                    "tile subset must match whole-set composite at ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn blur_3d_matches_when_mesh_is_far_from_origin() {
        let res = 128;
        let blur = Filter::Blur3d(Blur3d { radius: 0.15, quality: 0.5 });
        let shift = Vec3::new(1_000_000.0, 500_000.0, -250_000.0);

        let origin_mesh = seam_plane();
        let shifted_positions: Vec<Vec3> = origin_mesh.positions.iter().map(|&p| p + shift).collect();
        let shifted_mesh = Mesh::from_parts(shifted_positions, None, origin_mesh.uvs.clone(), origin_mesh.indices.clone(), "shifted").unwrap();

        let origin_setup = mask_setup(origin_mesh, res, Some(blur.clone()));
        let shifted_setup = mask_setup(shifted_mesh, res, Some(blur));
        let out_origin = composite_setup(&origin_setup, &all_tiles(res, res));
        let out_shifted = composite_setup(&shifted_setup, &all_tiles(res, res));

        let mut max_diff = 0.0f32;
        for y in 0..res {
            for x in 0..res {
                let a = out_origin.value(Channel::BaseColor, x, y)[0];
                let b = out_shifted.value(Channel::BaseColor, x, y)[0];
                max_diff = max_diff.max((a - b).abs());
            }
        }
        assert!(max_diff < 1e-4, "far-from-origin mesh must match untranslated mesh (max_diff={max_diff})");
    }

    #[test]
    fn blur_3d_subset_through_anchor_matches_whole_set() {
        let res = 256;
        let mesh = seam_plane();
        let gbuf = UvGBuffer::new(&mesh, 0, res, res);
        let mut project = Project::new("anchor_blur3d", "");
        project.texture_sets.push(TextureSet::new("Seam", 0, res));

        // Lower paint layer -> 2D Blur -> Anchor point
        let lower_id = project.alloc_id();
        let mut lower = Layer::new(lower_id, "Lower", LayerKind::Paint, &[Channel::BaseColor]);
        let blur_2d_id = project.alloc_id();
        lower.content_effects.push(Effect::new(blur_2d_id, EffectKind::Filter(Filter::Blur { radius: 128.0, wrap: false })));
        let anchor_id = project.alloc_id();
        lower.content_effects.push(Effect::new(anchor_id, EffectKind::Anchor));
        project.insert_layer(0, lower, None, false).unwrap();

        // Paint white on the far side of the right island (tile tx = 3) and black near the seam and on the left island
        let mut pixels = PixelStore::default();
        let mut base = TileImage::new(res, res, 4);
        let white = [to_u16(1.0), to_u16(1.0), to_u16(1.0), to_u16(1.0)];
        let black = [to_u16(0.0), to_u16(0.0), to_u16(0.0), to_u16(1.0)];
        for y in 0..res {
            for x in 0..res {
                base.set(x, y, if x >= 204 { &white } else { &black });
            }
        }
        pixels.layers.insert((lower_id, Channel::BaseColor), base);

        // Upper fill reading that anchor -> 3D Blur
        let upper_id = project.alloc_id();
        let mut fill = Fill::default();
        fill.sources.insert(Channel::BaseColor, Source::Anchor { anchor: anchor_id, channel: Channel::BaseColor, ramp: Vec::new() });
        let mut upper = Layer::new(upper_id, "Upper", LayerKind::Fill(fill), &[Channel::BaseColor]);
        let blur_3d_id = project.alloc_id();
        upper.content_effects.push(Effect::new(blur_3d_id, EffectKind::Filter(Filter::Blur3d(Blur3d { radius: 0.15, quality: 0.5 }))));
        project.insert_layer(0, upper, None, false).unwrap();

        let setup = SeamSetup { mesh, gbuf, project, pixels, baked: BakedMaps::default(), images: ImageStore::default(), res };
        let whole = composite_setup(&setup, &all_tiles(res, res));
        let subset = composite_setup(&setup, &[(0, 0)]);

        for y in 0..64 {
            for x in 0..64 {
                assert_eq!(
                    subset.value(Channel::BaseColor, x, y),
                    whole.value(Channel::BaseColor, x, y),
                    "tile subset through anchor must match whole-set composite at ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn blur_3d_leaves_normal_map_channel_unchanged() {
        let res = 64;
        let mesh = seam_plane();
        let gbuf = UvGBuffer::new(&mesh, 0, res, res);
        let mut project = Project::new("norm", "");
        project.texture_sets.push(TextureSet::new("Seam", 0, res));

        let layer_id = project.alloc_id();
        let layer = Layer::new(layer_id, "Paint", LayerKind::Paint, &[Channel::BaseColor, Channel::Normal]);
        project.insert_layer(0, layer, None, false).unwrap();

        let mut pixels = PixelStore::default();
        let mut base = TileImage::new(res, res, 4);
        let mut norm = TileImage::new(res, res, 4);
        for y in 0..res {
            for x in 0..res {
                let left = x < res / 2;
                let color = if left { [to_u16(1.0), to_u16(0.0), to_u16(0.0), to_u16(1.0)] } else { [to_u16(0.0), to_u16(0.0), to_u16(1.0), to_u16(1.0)] };
                let nrm = if left { [to_u16(0.8), to_u16(0.5), to_u16(0.9), to_u16(1.0)] } else { [to_u16(0.2), to_u16(0.5), to_u16(0.9), to_u16(1.0)] };
                base.set(x, y, &color);
                norm.set(x, y, &nrm);
            }
        }
        pixels.layers.insert((layer_id, Channel::BaseColor), base);
        pixels.layers.insert((layer_id, Channel::Normal), norm);

        let setup_before = SeamSetup {
            mesh: mesh.clone(),
            gbuf: gbuf.clone(),
            project: project.clone(),
            pixels: pixels.clone(),
            baked: BakedMaps::default(),
            images: ImageStore::default(),
            res,
        };
        let before = composite_setup(&setup_before, &all_tiles(res, res));

        let fx_id = project.alloc_id();
        project
            .layer_mut(layer_id)
            .unwrap()
            .content_effects
            .push(Effect::new(fx_id, EffectKind::Filter(Filter::Blur3d(Blur3d { radius: 0.15, quality: 0.5 }))));
        let setup_after = SeamSetup { mesh, gbuf, project, pixels, baked: BakedMaps::default(), images: ImageStore::default(), res };
        let after = composite_setup(&setup_after, &all_tiles(res, res));

        assert_eq!(after.channels[&Channel::Normal], before.channels[&Channel::Normal], "NormalMap channel is untouched");
        assert_ne!(after.channels[&Channel::BaseColor], before.channels[&Channel::BaseColor], "BaseColor is blurred");
    }

    #[test]
    #[ignore = "2K timing benchmark for world-space 3D blur"]
    fn bench_blur_3d_2k() {
        let res = 2048;
        let mesh = Arc::new(primitives::sphere(1.0, 64, 32));
        let gbuf = UvGBuffer::new(&mesh, 0, res, res);
        let mut project = Project::new("bench", "");
        project.texture_sets.push(TextureSet::new("Sphere", 0, res));

        let layer_id = project.alloc_id();
        let mut fill = Fill::default();
        fill.sources.insert(
            Channel::BaseColor,
            Source::Procedural {
                pattern: texturecraft_core::Procedural::new(texturecraft_core::ProceduralKind::Checker),
                low: [0.0; 3],
                high: [1.0; 3],
                ramp: Vec::new(),
            },
        );
        let mut layer = Layer::new(layer_id, "Fill", LayerKind::Fill(fill), &[Channel::BaseColor]);
        let fx_id = project.alloc_id();
        layer.content_effects.push(Effect::new(fx_id, EffectKind::Filter(Filter::Blur3d(Blur3d::LIBRARY))));
        project.insert_layer(0, layer, None, false).unwrap();

        let pixels = PixelStore::default();
        let baked = BakedMaps::default();
        let images = ImageStore::default();
        let tiles = all_tiles(res, res);
        let bounds = mesh.bounds();

        for (label, radius) in [("default (cold)", Blur3d::LIBRARY.radius), ("default (warm)", Blur3d::LIBRARY.radius), ("max (warm)", Blur3d::MAX_RADIUS)] {
            project.effect_mut(fx_id).unwrap().kind = EffectKind::Filter(Filter::Blur3d(Blur3d { radius, quality: Blur3d::LIBRARY.quality }));
            let inputs = Inputs {
                project: &project,
                ts: 0,
                mesh: &mesh,
                gbuf: &gbuf,
                pixels: &pixels,
                baked: &baked,
                block_scales: project.texture_sets[0].block_scales(),
                preview: None,
                images: &images,
                bounds,
            };
            let mut out = Composite::new(&[Channel::BaseColor], res);
            let start = std::time::Instant::now();
            composite_tiles(&inputs, &mut out, &tiles);
            eprintln!("3D Blur 2K {label} (radius={radius}): {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
        }
    }
}
