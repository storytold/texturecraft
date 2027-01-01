//! Committing a stroke: premultiplied "over" (paint) or scale-down (erase) of the stroke alpha
//! into a layer's channels or a mask's paint effect. Only touched tiles are un-shared, so the
//! previous state stays intact in undo snapshots. A [`Staging`] does most of that work while
//! the stroke is drawn, so the commit itself is quick even at 8K.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Weak};

use rayon::prelude::*;
use texturecraft_compose::{ImageRes, MaskGray, PixelStore};
use texturecraft_core::{Channel, ChannelKind, LayerId};
use texturecraft_texel::{TILE, TILE_AREA, TileData, TileImage, from_u16, from_u16_signed, to_u16, to_u16_signed};

pub(crate) fn dec(kind: ChannelKind, v: u16) -> f32 {
    if kind == ChannelKind::Signed { from_u16_signed(v) } else { from_u16(v) }
}

pub(crate) fn enc(kind: ChannelKind, v: f32) -> u16 {
    if kind == ChannelKind::Signed { to_u16_signed(v) } else { to_u16(v) }
}

/// What one image receives: its channel kind, the painted value (unused when erasing or for coverage images), whether a stencil's color replaces it (base color) and the values a clone or smudge stroke carries for it, and the image whose gray a mask stroke paints in place of `value`
struct Blend<'a> {
    kind: ChannelKind,
    value: &'a [f32],
    stencil_color: bool,
    carried: Option<&'a TileImage>,
    /// The stroke alpha of this image when it differs from the stroke's (a smudge of one layer
    /// gives each channel only where the layer has it)
    alpha: Option<&'a TileImage>,
    gray: Option<&'a MaskGray>,
}

/// Blend `alpha × opacity` into one image of `n` value components plus coverage. With a
/// per-texel source, its alpha factor scales the stroke and, when `stencil_color`, its color
/// replaces `value`; `carried` (clone, smudge) replaces `value` per texel. `staged` holds the
/// destination tiles prepared while the stroke was drawn.
fn over(img: &mut TileImage, b: &Blend, src: &CommitSource, mut staged: Option<StagedImage>) {
    let stroke_alpha = b.alpha.unwrap_or(src.alpha);
    if (img.width(), img.height()) != (stroke_alpha.width(), stroke_alpha.height()) {
        over_resampled(img, b, src, stroke_alpha);
        return;
    }

    let comps = img.comps();
    let empty = empty_texel(b.kind, comps);
    let key = BlendKey::new(b, src);

    // Compute replacement tiles in parallel while undo snapshots share the old tiles
    let image = &*img;
    let tiles: Vec<_> = src.tiles.iter().map(|&t| (t, staged.as_mut().and_then(|s| s.take(image, stroke_alpha, &key, &empty, t)))).collect();
    let updated: Vec<((u32, u32), Vec<u16>)> = tiles
        .into_par_iter()
        .filter_map(|((tx, ty), staged)| {
            let a = stroke_alpha.tile(tx, ty)?;
            if let Some((data, true)) = staged {
                return Some(((tx, ty), data));
            }

            if src.erase && !image.is_allocated(tx, ty) {
                return None;
            }

            let carried = match b.carried.map(|c| c.tile(tx, ty)) {
                Some(None) => return None,
                Some(Some(t)) => Some(t),
                None => None,
            };
            let mut dst = match (staged, image.tile(tx, ty)) {
                (Some((d, _)), _) => d,
                (None, Some(t)) => t.to_vec(),
                (None, None) => empty.repeat(TILE_AREA),
            };
            blend_tile(&mut dst, comps, a, (tx, ty), b, src, carried);
            Some(((tx, ty), dst))
        })
        .collect();
    for ((tx, ty), data) in updated {
        img.set_tile(tx, ty, Some(Arc::new(data)));
    }
}

/// Fixed-point unit matching `TileImage::resampled_tile`
const RESIZE_ONE: u32 = 1 << 16;

/// Map an output pixel center onto two source texels with a 16-bit fractional weight
fn resize_axis(pixel: u32, source: u32, dest: u32) -> (u32, u32, u32) {
    let (source, dest) = (u64::from(source), u64::from(dest));
    let scaled = u64::from(pixel) * source;
    let base = scaled / dest;
    let center = 2 * (scaled % dest) + source;
    let (base, fraction) = if center >= dest {
        (base + (center - dest) / (2 * dest), (center - dest) % (2 * dest))
    } else if base == 0 {
        (0, 0)
    } else {
        (base - 1, center + dest)
    };
    let weight = ((fraction * u64::from(RESIZE_ONE) + dest) / (2 * dest)) as u32;
    (base.min(source - 1) as u32, (base + 1).min(source - 1) as u32, weight)
}

/// Precomputed 1D resampling taps `(source_coord, weight)` and per-pixel slices along one tile edge
type AxisTaps = (Vec<(u32, f32)>, [(usize, usize); TILE as usize]);

/// Precompute 1D resampling taps `(source_coord, weight)` for each pixel along one tile edge.
/// Uses bilinear interpolation when `source <= dest` and exact area box-averaging when
/// `source > dest` so sparse high-resolution marks cannot fall between sample points.
fn axis_taps(origin: u32, count: u32, source: u32, dest: u32) -> AxisTaps {
    let mut taps = Vec::new();
    let mut ranges = [(0usize, 0usize); TILE as usize];
    for (local, range) in ranges.iter_mut().take(count as usize).enumerate() {
        let start = taps.len();
        let pixel = origin + local as u32;
        if source > dest {
            let lo = u64::from(pixel) * u64::from(source);
            let hi = u64::from(pixel + 1) * u64::from(source);
            let dest_u64 = u64::from(dest);
            let first = (lo / dest_u64) as u32;
            let last_excl = (hi.div_ceil(dest_u64) as u32).min(source);
            let inv_source = 1.0 / source as f32;
            for sample in first..last_excl {
                let sample_lo = u64::from(sample) * dest_u64;
                let sample_hi = u64::from(sample + 1) * dest_u64;
                let overlap = hi.min(sample_hi).saturating_sub(lo.max(sample_lo));
                if overlap > 0 {
                    taps.push((sample, overlap as f32 * inv_source));
                }
            }
        } else {
            let (first, second, weight) = resize_axis(pixel, source, dest);
            if first == second || weight == 0 {
                taps.push((first, 1.0));
            } else if weight >= RESIZE_ONE {
                taps.push((second, 1.0));
            } else {
                let fraction = weight as f32 / RESIZE_ONE as f32;
                taps.push((first, 1.0 - fraction));
                taps.push((second, fraction));
            }
        }
        *range = (start, taps.len());
    }

    (taps, ranges)
}

/// Blend a stroke rasterized at another resolution into `img` while keeping `img`'s size and
/// untouched tiles intact.
fn over_resampled(img: &mut TileImage, blend: &Blend, source: &CommitSource, stroke_alpha: &TileImage) {
    let (dst_w, dst_h) = (img.width(), img.height());
    let (src_w, src_h) = (stroke_alpha.width(), stroke_alpha.height());
    if dst_w == 0 || dst_h == 0 || src_w == 0 || src_h == 0 || source.tiles.is_empty() {
        return;
    }

    let comps = img.comps();
    let empty = empty_texel(blend.kind, comps);
    let dst_tiles_x = dst_w.div_ceil(TILE);
    let dst_tiles_y = dst_h.div_ceil(TILE);
    let mut candidate_tiles = Vec::new();
    for tile_y in 0..dst_tiles_y {
        for tile_x in 0..dst_tiles_x {
            if source.erase && !img.is_allocated(tile_x, tile_y) {
                continue;
            }

            let (start, end) = stroke_alpha.resize_footprint([dst_w, dst_h], [tile_x..tile_x + 1, tile_y..tile_y + 1]);
            let overlaps = (start[1] / TILE..end[1].div_ceil(TILE))
                .any(|sy| (start[0] / TILE..end[0].div_ceil(TILE)).any(|sx| source.tiles.contains(&(sx, sy)) && stroke_alpha.is_allocated(sx, sy)));
            if overlaps {
                candidate_tiles.push((tile_x, tile_y));
            }
        }
    }

    let image = &*img;
    let updated: Vec<((u32, u32), Vec<u16>)> = candidate_tiles
        .into_par_iter()
        .filter_map(|(tile_x, tile_y)| {
            let mut dst = match image.tile(tile_x, tile_y) {
                Some(existing) => existing.to_vec(),
                None => empty.repeat(TILE_AREA),
            };
            let changed = blend_tile_resampled(&mut dst, (dst_w, dst_h, comps), (tile_x, tile_y), stroke_alpha, blend, source);
            changed.then_some(((tile_x, tile_y), dst))
        })
        .collect();
    for ((tile_x, tile_y), data) in updated {
        img.set_tile(tile_x, tile_y, Some(Arc::new(data)));
    }
}

/// Resample and blend a cross-resolution stroke into destination tile `(tile_x, tile_y)`.
/// Returns whether any texel in `dst` changed.
fn blend_tile_resampled(
    dst: &mut [u16],
    (dst_w, dst_h, components): (u32, u32, usize),
    (tile_x, tile_y): (u32, u32),
    stroke_alpha: &TileImage,
    blend: &Blend,
    source: &CommitSource,
) -> bool {
    let (src_w, src_h) = (stroke_alpha.width(), stroke_alpha.height());
    let value_count = components.saturating_sub(1);
    let opacity = source.opacity.clamp(0.0, 1.0);
    let gray_source = if source.erase || blend.carried.is_some() { None } else { blend.gray };
    let left = tile_x * TILE;
    let top = tile_y * TILE;
    let columns = TILE.min(dst_w.saturating_sub(left));
    let rows = TILE.min(dst_h.saturating_sub(top));
    let alpha_at = |sx: u32, sy: u32| -> f32 {
        let tile = (sx / TILE, sy / TILE);
        if source.tiles.contains(&tile) && stroke_alpha.is_allocated(tile.0, tile.1) { from_u16(stroke_alpha.get(sx, sy)[0]) } else { 0.0 }
    };

    let (x_taps, x_ranges) = axis_taps(left, columns, src_w, dst_w);
    let (y_taps, y_ranges) = axis_taps(top, rows, src_h, dst_h);

    let mut changed = false;
    for local_y in 0..rows {
        let dy = top + local_y;
        let (y_start, y_end) = y_ranges.get(local_y as usize).copied().unwrap_or((0, 0));
        let y_slice = y_taps.get(y_start..y_end).unwrap_or(&[]);

        for local_x in 0..columns {
            let dx = left + local_x;
            let (x_start, x_end) = x_ranges.get(local_x as usize).copied().unwrap_or((0, 0));
            let x_slice = x_taps.get(x_start..x_end).unwrap_or(&[]);
            let mut alpha_sum = 0.0f32;
            let mut color_sum = [0.0f32; 3];
            let mut carried_sum = [0.0f32; 3];
            let mut has_stencil_color = false;
            let mut has_carried = false;

            for &(sy, wy) in y_slice {
                for &(sx, wx) in x_slice {
                    let alpha = alpha_at(sx, sy);
                    if alpha <= 0.0 {
                        continue;
                    }

                    let mut contrib = wx * wy * alpha;
                    let mut tap_stencil_color = None;
                    if let Some(per_texel) = source.per_texel {
                        let Some((color, alpha_factor)) = per_texel(sx, sy) else {
                            continue;
                        };
                        if !alpha_factor.is_finite() || alpha_factor <= 0.0 {
                            continue;
                        }

                        contrib *= alpha_factor;
                        tap_stencil_color = color;
                    }
                    if contrib <= 0.0 {
                        continue;
                    }

                    if let Some(carried_img) = blend.carried {
                        if !carried_img.is_allocated(sx / TILE, sy / TILE) {
                            continue;
                        }

                        let raw = carried_img.get(sx, sy);
                        for (acc, &v) in carried_sum.iter_mut().zip(raw.iter().take(value_count)) {
                            *acc += contrib * dec(blend.kind, v);
                        }
                        has_carried = true;
                    } else if blend.stencil_color && gray_source.is_none() {
                        if let Some(color) = tap_stencil_color {
                            for (acc, &c) in color_sum.iter_mut().zip(&color) {
                                *acc += contrib * c;
                            }
                            has_stencil_color = true;
                        } else {
                            for (acc, &v) in color_sum.iter_mut().zip(blend.value.iter().take(3)) {
                                *acc += contrib * v;
                            }
                        }
                    }

                    alpha_sum += contrib;
                }
            }

            if alpha_sum <= 0.0 {
                continue;
            }

            let weight = (alpha_sum * opacity).clamp(0.0, 1.0);
            if weight <= 0.0 {
                continue;
            }

            let carried_value = has_carried.then(|| carried_sum.map(|sum| sum / alpha_sum));
            let stencil = has_stencil_color.then(|| color_sum.map(|sum| sum / alpha_sum));

            let texel_index = (local_y * TILE + local_x) as usize;
            let Some((coverage_slot, values)) = dst.get_mut(texel_index * components..(texel_index + 1) * components).and_then(<[u16]>::split_last_mut) else {
                continue;
            };

            let gray = gray_source.map(|gray| gray.at(dx, dy, (dst_w, dst_h)));
            let coverage = from_u16(*coverage_slot);
            for (component, slot) in values.iter_mut().enumerate() {
                let previous = dec(blend.kind, *slot);
                let target = match (carried_value, stencil) {
                    (Some(carried), _) => carried.get(component).copied().unwrap_or(0.0),
                    (None, _) if let Some(gray) = gray => gray,
                    (None, Some(color)) if blend.stencil_color => color.get(component).copied().unwrap_or(0.0),
                    _ => blend.value.get(component).copied().unwrap_or(0.0),
                };
                let blended = if source.erase { previous * (1.0 - weight) } else { target * weight + previous * (1.0 - weight) };
                *slot = enc(blend.kind, blended);
            }
            *coverage_slot = to_u16(if source.erase { coverage * (1.0 - weight) } else { weight + coverage * (1.0 - weight) });
            changed = true;
        }
    }

    changed
}

/// Blend the stroke's alpha tile `stroke_alpha` into tile `(tile_x, tile_y)` of an image (`dst`, `components` per texel)
fn blend_tile(
    dst: &mut [u16],
    components: usize,
    stroke_alpha: &[u16],
    (tile_x, tile_y): (u32, u32),
    blend: &Blend,
    source: &CommitSource,
    carried: Option<&[u16]>,
) {
    // The last component is the coverage, the ones before it the value
    let value_count = components.saturating_sub(1);
    let opacity = source.opacity.clamp(0.0, 1.0);
    let gray_source = if source.erase || carried.is_some() { None } else { blend.gray };

    for texel_index in 0..TILE_AREA {
        let mut weight = from_u16(stroke_alpha.get(texel_index).copied().unwrap_or(0)) * opacity;
        if weight <= 0.0 {
            continue;
        }

        let mut stencil = None;
        let (x, y) = (tile_x * TILE + texel_index as u32 % TILE, tile_y * TILE + texel_index as u32 / TILE);
        if let Some(per_texel) = source.per_texel {
            match per_texel(x, y) {
                Some((color, alpha_factor)) => {
                    weight *= alpha_factor;
                    stencil = color;
                }
                None => continue,
            }
            if weight <= 0.0 {
                continue;
            }
        }

        let Some((coverage_slot, values)) = dst.get_mut(texel_index * components..(texel_index + 1) * components).and_then(<[u16]>::split_last_mut) else {
            continue;
        };

        let gray = gray_source.map(|gray| gray.at(x, y, (source.alpha.width(), source.alpha.height())));
        let coverage = from_u16(*coverage_slot);
        for (component, slot) in values.iter_mut().enumerate() {
            let previous = dec(blend.kind, *slot);
            let target = match (carried, stencil) {
                (Some(carried_tile), _) => dec(blend.kind, carried_tile.get(texel_index * value_count + component).copied().unwrap_or(0)),
                (None, _) if let Some(gray) = gray => gray,
                (None, Some(color)) if blend.stencil_color => color.get(component).copied().unwrap_or(0.0),
                _ => blend.value.get(component).copied().unwrap_or(0.0),
            };
            let blended = if source.erase { previous * (1.0 - weight) } else { target * weight + previous * (1.0 - weight) };
            *slot = enc(blend.kind, blended);
        }
        *coverage_slot = to_u16(if source.erase { coverage * (1.0 - weight) } else { weight + coverage * (1.0 - weight) });
    }
}

/// One empty texel of an image with `comps` components: zero coverage and a zero value (32768
/// in signed encoding). New tiles start as this.
fn empty_texel(kind: ChannelKind, comps: usize) -> Vec<u16> {
    let mut t = vec![enc(kind, 0.0); comps.saturating_sub(1)];
    t.push(0);
    t
}

/// `dst` as a copy of tile `from` (None: an empty tile of `empty` texels), reusing its memory.
fn fill_from(dst: &mut Vec<u16>, from: Option<&[u16]>, empty: &[u16]) {
    dst.clear();
    match from {
        Some(t) => dst.extend_from_slice(t),
        None => {
            for _ in 0..TILE_AREA {
                dst.extend_from_slice(empty);
            }
        }
    }
}

/// What a pre-blended tile was blended with, besides the stroke alpha.
#[derive(Clone, Debug)]
struct BlendKey {
    value: Vec<f32>,
    image: Option<(Weak<ImageRes>, (u32, u32))>,
    opacity: f32,
    erase: bool,
}

impl BlendKey {
    fn new(blend: &Blend, source: &CommitSource) -> Self {
        let image = match blend.gray {
            Some(MaskGray::Image { image, .. }) if !source.erase => Some((Arc::downgrade(image), (source.alpha.width(), source.alpha.height()))),
            _ => None,
        };
        Self { value: blend.value.to_vec(), image, opacity: source.opacity, erase: source.erase }
    }
}

impl PartialEq for BlendKey {
    fn eq(&self, other: &Self) -> bool {
        let same_image = match (&self.image, &other.image) {
            (Some((image, size)), Some((other_image, other_size))) => Weak::ptr_eq(image, other_image) && size == other_size,
            (None, None) => true,
            _ => false,
        };
        same_image && self.value == other.value && self.opacity == other.opacity && self.erase == other.erase
    }
}

/// One destination tile prepared while the stroke is drawn.
#[derive(Clone, Debug)]
struct StagedTile {
    /// The layer tile it was copied from (None: the layer had no tile there).
    from: Option<TileData>,
    /// The stroke alpha tile it is blended with (None: a plain copy of `from`).
    alpha: Option<TileData>,
    data: Vec<u16>,
}

impl StagedTile {
    fn matches_source(&self, source: Option<&TileData>, components: usize) -> bool {
        self.data.len() == TILE_AREA * components && self.from.as_ref().map(Arc::as_ptr) == source.map(Arc::as_ptr)
    }
}

/// The staged tiles of one image and what pre-blended ones were blended with.
#[derive(Debug, Default)]
struct StagedImage {
    key: Option<BlendKey>,
    tiles: HashMap<(u32, u32), StagedTile>,
}

impl StagedImage {
    /// The staged tile at `coordinates` for a commit with `key` and the stroke `alpha`, when it still
    /// matches `image` (the document can change while a stroke is drawn, e.g. through an
    /// agent's command): `(data, true)` when it is final, `(copy of the image tile, false)`
    /// when it still needs blending.
    fn take(&mut self, image: &TileImage, alpha: &TileImage, key: &BlendKey, empty: &[u16], coordinates: (u32, u32)) -> Option<(Vec<u16>, bool)> {
        if (image.width(), image.height()) != (alpha.width(), alpha.height()) {
            return None;
        }

        let mut tile = self.tiles.remove(&coordinates)?;
        let current = image.tile_handle(coordinates.0, coordinates.1);
        if !tile.matches_source(current, image.comps()) {
            return None;
        }

        if let Some(staged_alpha) = &tile.alpha
            && self.key.as_ref() == Some(key)
            && alpha.tile_handle(coordinates.0, coordinates.1).is_some_and(|current_alpha| Arc::ptr_eq(staged_alpha, current_alpha))
        {
            return Some((tile.data, true));
        }

        if tile.alpha.is_some() {
            // Discard blends for superseded stroke alpha
            fill_from(&mut tile.data, tile.from.as_deref().map(Vec::as_slice), empty);
        }

        Some((tile.data, false))
    }

    /// Prepare the tiles `source.tiles` of `image` (re-blending those staged before): a copy of the
    /// image tile, blended with the stroke when it has no stencil or carried values
    /// (those blend at the commit)
    fn stage(&mut self, image: Option<&TileImage>, components: usize, blend: &Blend, source: &CommitSource) {
        let key = BlendKey::new(blend, source);
        if self.key.as_ref() != Some(&key) {
            // A changed dependency invalidates the staged blend
            self.tiles.clear();
            self.key = Some(key);
        }

        let stroke_alpha = blend.alpha.unwrap_or(source.alpha);
        if image.is_some_and(|img| (img.width(), img.height()) != (stroke_alpha.width(), stroke_alpha.height())) {
            self.tiles.clear();
            self.key = None;
            return;
        }

        let preblend = source.per_texel.is_none() && blend.carried.is_none();
        let empty = empty_texel(blend.kind, components);
        let todo: Vec<((u32, u32), Option<StagedTile>)> = source.tiles.iter().map(|t| (*t, self.tiles.remove(t))).collect();
        let staged: Vec<((u32, u32), StagedTile)> = todo
            .into_par_iter()
            .filter_map(|((tx, ty), old)| {
                let alpha = stroke_alpha.tile_handle(tx, ty);
                if blend.alpha.is_some() && alpha.is_none() {
                    return None;
                }

                let from = image.and_then(|i| i.tile_handle(tx, ty));

                // Erasing can only change an existing tile
                if from.is_none() && source.erase {
                    return None;
                }

                // Pickups and stencils reuse the unblended destination until its source tile changes
                let mut data = match old {
                    Some(tile) if !preblend && tile.alpha.is_none() && tile.matches_source(from, components) => return Some(((tx, ty), tile)),
                    Some(tile) => tile.data,
                    None => Vec::new(),
                };
                fill_from(&mut data, from.map(|f| f.as_slice()), &empty);
                let alpha = alpha.filter(|_| preblend).cloned();
                if let Some(a) = &alpha {
                    blend_tile(&mut data, components, a, (tx, ty), blend, source, None);
                }
                Some(((tx, ty), StagedTile { from: from.cloned(), alpha, data }))
            })
            .collect();
        self.tiles.extend(staged);
    }
}

/// Destination tiles prepared while a stroke is drawn, so the commit only swaps them in. At 8K
/// a commit of 1300 tiles of five channels spends ~45 ms on fresh memory alone; staged as the
/// stroke reaches the tiles (and re-blended when it passes again) it costs a few milliseconds.
#[derive(Debug, Default)]
pub struct Staging {
    /// By layer channel (None: a mask paint effect).
    images: BTreeMap<Option<Channel>, StagedImage>,
}

impl Staging {
    /// Prepare tiles `src.tiles` of every image a [`commit_layer`] of `layer` with the same
    /// arguments will write (call after the stroke alpha of those tiles changed).
    pub fn stage_layer(&mut self, pixels: &PixelStore, layer: LayerId, values: &BTreeMap<Channel, [f32; 3]>, src: &CommitSource) {
        for c in commit_channels(pixels, layer, values, src.erase) {
            let b = layer_blend(c, values, src);
            self.images.entry(Some(c)).or_default().stage(pixels.layer(layer, c), c.components() + 1, &b, src);
        }
    }

    /// Prepare tiles `src.tiles` of the mask paint effect a [`commit_mask`] of `effect` with the same arguments will write
    pub fn stage_mask(&mut self, pixels: &PixelStore, effect: LayerId, gray: &MaskGray, src: &CommitSource) {
        let value = mask_value(gray);
        let b = Blend { carried: src.carried_mask, ..mask_blend(gray, &value) };
        self.images.entry(None).or_default().stage(pixels.masks.get(&effect), 2, &b, src);
    }

    /// Copy only the destination tiles the live viewport is about to show.
    pub fn snapshot(&self, tiles: &BTreeSet<(u32, u32)>) -> Self {
        let images = self
            .images
            .iter()
            .map(|(channel, image)| {
                let tiles = tiles.iter().filter_map(|tile| image.tiles.get(tile).map(|data| (*tile, data.clone()))).collect();
                (*channel, StagedImage { key: image.key.clone(), tiles })
            })
            .collect();
        Self { images }
    }

    fn take(&mut self, key: Option<Channel>) -> Option<StagedImage> {
        self.images.remove(&key)
    }
}

/// The channels a layer commit writes: the painted ones, or every painted channel of the layer
/// when erasing (only those in `values` when it is not empty).
pub fn commit_channels(pixels: &PixelStore, layer: LayerId, values: &BTreeMap<Channel, [f32; 3]>, erase: bool) -> Vec<Channel> {
    if erase {
        let painted: BTreeSet<Channel> = pixels.layers.keys().filter(|(id, _)| *id == layer).map(|(_, c)| *c).collect();
        painted.into_iter().filter(|c| values.is_empty() || values.contains_key(c)).collect()
    } else {
        values.keys().copied().collect()
    }
}

/// How channel `c` of a layer commit blends.
fn layer_blend<'a>(c: Channel, values: &'a BTreeMap<Channel, [f32; 3]>, src: &CommitSource<'a>) -> Blend<'a> {
    static ZERO: [f32; 3] = [0.0; 3];
    let value = values.get(&c).map_or(&ZERO[..], |v| &v[..]);
    Blend {
        kind: c.kind(),
        value: value.get(..c.components()).unwrap_or(value),
        stencil_color: c == Channel::BaseColor,
        carried: src.carried.and_then(|m| m.get(&c)),
        alpha: src.carried_alpha.and_then(|m| m.get(&c)),
        gray: None,
    }
}

/// The one value a mask stroke painting `gray` blends (0 under an image, which gives its own per texel)
fn mask_value(gray: &MaskGray) -> [f32; 1] {
    match gray {
        MaskGray::Value(value) => [value.clamp(0.0, 1.0)],
        MaskGray::Image { .. } => [0.0],
    }
}

/// How a mask stroke painting `gray` blends (`value` from [`mask_value`])
fn mask_blend<'a>(gray: &'a MaskGray, value: &'a [f32; 1]) -> Blend<'a> {
    let gray = matches!(gray, MaskGray::Image { .. }).then_some(gray);
    Blend { kind: ChannelKind::Scalar, value, stencil_color: false, carried: None, alpha: None, gray }
}

/// Per-texel override of a stroke: `(x, y)` → (base color, alpha factor), None = no paint; a None color keeps the stroke's own value
pub type TexelFn<'a> = &'a (dyn Fn(u32, u32) -> Option<(Option<[f32; 3]>, f32)> + Sync);

/// The stroke being committed: its alpha, touched tiles, opacity cap and mode.
#[derive(Clone, Copy)]
pub struct CommitSource<'a> {
    pub alpha: &'a TileImage,
    pub tiles: &'a BTreeSet<(u32, u32)>,
    pub opacity: f32,
    pub erase: bool,
    /// The stencil: alpha per texel and, on the Projection tool, base color
    pub per_texel: Option<TexelFn<'a>>,
    /// Clone and smudge: straight values per channel carried by the stroke (replace `values`).
    pub carried: Option<&'a BTreeMap<Channel, TileImage>>,
    /// Smudge of one layer: per channel, the stroke alpha that replaces `alpha` (see
    /// [`crate::Pickup::channel_alphas`]).
    pub carried_alpha: Option<&'a BTreeMap<Channel, TileImage>>,
    /// Scalar values sampled from a mask by clone or smudge.
    pub carried_mask: Option<&'a TileImage>,
}

/// Commit a stroke into paint layer `layer` (channels in `values`; erase clears every painted
/// channel of the layer, or only those in `values` when it is not empty). `staging` holds the
/// tiles prepared while the stroke was drawn (empty for one-shot fills).
pub fn commit_layer(pixels: &mut PixelStore, layer: LayerId, size: (u32, u32), values: &BTreeMap<Channel, [f32; 3]>, src: CommitSource, staging: &mut Staging) {
    let mut channels = commit_channels(pixels, layer, values, src.erase);
    if let Some(alphas) = src.carried_alpha {
        channels.retain(|channel| alphas.get(channel).is_none_or(|alpha| src.tiles.iter().any(|&(x, y)| alpha.is_allocated(x, y))));
    }

    for &c in &channels {
        pixels.layers.entry((layer, c)).or_insert_with(|| TileImage::new(size.0, size.1, c.components() + 1));
    }

    // The channels blend in parallel too: an 8K stroke touches hundreds of tiles per channel
    let images: Vec<(Channel, &mut TileImage, Option<StagedImage>)> =
        pixels.layers.iter_mut().filter(|((id, c), _)| *id == layer && channels.contains(c)).map(|((_, c), img)| (*c, img, staging.take(Some(*c)))).collect();
    images.into_par_iter().for_each(|(c, img, staged)| over(img, &layer_blend(c, values, &src), &src, staged));
}

/// Commit a stroke into the paint effect `effect` of a mask, painting `gray`
pub fn commit_mask(pixels: &mut PixelStore, effect: LayerId, size: (u32, u32), gray: &MaskGray, src: CommitSource, staging: &mut Staging) {
    let img = pixels.masks.entry(effect).or_insert_with(|| TileImage::new(size.0, size.1, 2));
    let value = mask_value(gray);
    over(img, &Blend { carried: src.carried_mask, ..mask_blend(gray, &value) }, &src, staging.take(None));
}

/// Commit a stroke into a coverage-only image (1 component), e.g. the quick mask
pub fn commit_coverage(img: &mut TileImage, src: CommitSource) {
    over(img, &Blend { kind: ChannelKind::Scalar, value: &[], stencil_color: false, carried: None, alpha: None, gray: None }, &src, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src<'a>(alpha: &'a TileImage, tiles: &'a BTreeSet<(u32, u32)>, opacity: f32, erase: bool) -> CommitSource<'a> {
        CommitSource { alpha, tiles, opacity, erase, per_texel: None, carried: None, carried_alpha: None, carried_mask: None }
    }

    fn alpha(v: f32) -> (TileImage, BTreeSet<(u32, u32)>) {
        let mut a = TileImage::new(64, 64, 1);
        a.set(5, 5, &[to_u16(v)]);
        (a, [(0, 0)].into_iter().collect())
    }

    #[test]
    fn paint_then_paint_then_erase_is_premultiplied_over() {
        let mut px = PixelStore::default();
        let id = LayerId(1);
        let vals: BTreeMap<Channel, [f32; 3]> = [(Channel::Roughness, [0.8; 3])].into_iter().collect();
        let (a, tiles) = alpha(0.5);
        commit_layer(&mut px, id, (64, 64), &vals, src(&a, &tiles, 1.0, false), &mut Staging::default());
        let t = px.layer(id, Channel::Roughness).unwrap().get(5, 5);
        assert!((from_u16(t[0]) - 0.4).abs() < 1e-3, "premul v·a");
        assert!((from_u16(t[1]) - 0.5).abs() < 1e-3, "coverage a");
        commit_layer(&mut px, id, (64, 64), &vals, src(&a, &tiles, 1.0, false), &mut Staging::default());
        let t = px.layer(id, Channel::Roughness).unwrap().get(5, 5);
        assert!((from_u16(t[1]) - 0.75).abs() < 1e-3);
        assert!((from_u16(t[0]) - 0.6).abs() < 1e-3);
        commit_layer(&mut px, id, (64, 64), &BTreeMap::new(), src(&a, &tiles, 1.0, true), &mut Staging::default());
        let t = px.layer(id, Channel::Roughness).unwrap().get(5, 5);
        assert!((from_u16(t[1]) - 0.375).abs() < 1e-3);
        assert!((from_u16(t[0]) - 0.3).abs() < 1e-3);
    }

    #[test]
    fn signed_height_and_stroke_opacity() {
        let mut px = PixelStore::default();
        let id = LayerId(2);
        let vals: BTreeMap<Channel, [f32; 3]> = [(Channel::Height, [-0.5; 3])].into_iter().collect();
        let (a, tiles) = alpha(1.0);
        commit_layer(&mut px, id, (64, 64), &vals, src(&a, &tiles, 0.5, false), &mut Staging::default());
        let t = px.layer(id, Channel::Height).unwrap().get(5, 5);
        assert!((from_u16_signed(t[0]) + 0.25).abs() < 1e-3);
        assert!((from_u16(t[1]) - 0.5).abs() < 1e-3);
    }

    #[test]
    fn mask_commit_and_untouched_tiles_stay_shared() {
        let mut px = PixelStore::default();
        let (a, tiles) = alpha(1.0);
        commit_mask(&mut px, LayerId(9), (64, 64), &MaskGray::Value(1.0), src(&a, &tiles, 1.0, false), &mut Staging::default());
        let before = px.clone();
        commit_mask(&mut px, LayerId(9), (64, 64), &MaskGray::Value(0.0), src(&a, &tiles, 1.0, true), &mut Staging::default());

        assert_eq!(from_u16(before.masks[&LayerId(9)].get(5, 5)[1]), 1.0);
        assert_eq!(px.masks[&LayerId(9)].get(5, 5)[1], 0);
    }

    #[test]
    fn carried_values_replace_the_tool_value_and_coverage_images_work() {
        let mut px = PixelStore::default();
        let (a, tiles) = alpha(1.0);
        let mut carried = TileImage::new(64, 64, 1);
        carried.set(5, 5, &[to_u16(0.25)]);
        let carried: BTreeMap<Channel, TileImage> = [(Channel::Roughness, carried)].into_iter().collect();
        let vals: BTreeMap<Channel, [f32; 3]> = [(Channel::Roughness, [0.8; 3])].into_iter().collect();
        commit_layer(&mut px, LayerId(3), (64, 64), &vals, CommitSource { carried: Some(&carried), ..src(&a, &tiles, 1.0, false) }, &mut Staging::default());
        assert!((from_u16(px.layer(LayerId(3), Channel::Roughness).unwrap().get(5, 5)[0]) - 0.25).abs() < 1e-3);
        let mut cov = TileImage::new(64, 64, 1);
        commit_coverage(&mut cov, src(&a, &tiles, 0.5, false));
        assert!((from_u16(cov.get(5, 5)[0]) - 0.5).abs() < 1e-3);
    }

    fn source<'a>(a: &'a TileImage, tiles: &'a BTreeSet<(u32, u32)>, carried: Option<&'a BTreeMap<Channel, TileImage>>, erase: bool) -> CommitSource<'a> {
        CommitSource { carried, ..src(a, tiles, 0.8, erase) }
    }

    #[test]
    fn layer_roughness_does_not_override_mask_coverage() {
        let (alpha, tiles) = alpha(1.0);
        let mut roughness = TileImage::new(64, 64, 1);
        roughness.set(5, 5, &[to_u16(0.25)]);
        let carried = [(Channel::Roughness, roughness)].into();
        let source = CommitSource { carried: Some(&carried), ..src(&alpha, &tiles, 1.0, false) };
        let mut pixels = PixelStore::default();

        commit_mask(&mut pixels, LayerId(1), (64, 64), &MaskGray::Value(1.0), source, &mut Staging::default());

        assert_eq!(pixels.masks[&LayerId(1)].get(5, 5)[0], u16::MAX);
    }

    #[test]
    fn staged_commits_match_and_stale_copies_are_ignored() {
        let vals: BTreeMap<Channel, [f32; 3]> = [(Channel::BaseColor, [0.2, 0.4, 0.6]), (Channel::Height, [-0.5; 3])].into_iter().collect();
        let (a, tiles) = alpha(0.7);
        let mut base = PixelStore::default();
        commit_layer(&mut base, LayerId(1), (64, 64), &vals, src(&a, &tiles, 1.0, false), &mut Staging::default());
        commit_mask(&mut base, LayerId(2), (64, 64), &MaskGray::Value(0.5), src(&a, &tiles, 1.0, false), &mut Staging::default());
        let carried: BTreeMap<Channel, TileImage> = vals.keys().map(|c| (*c, a.clone())).collect();

        // The final unstaged alpha change still belongs in the commit
        for (erase, carry, stage_last) in [(false, false, true), (true, false, true), (false, false, false), (false, true, true)] {
            let mut a = a.clone();
            let mut staged = base.clone();
            let mut staging = Staging::default();
            let c = carry.then_some(&carried);
            staging.stage_layer(&staged, LayerId(1), &vals, &source(&a, &tiles, c, erase));
            staging.stage_mask(&staged, LayerId(2), &MaskGray::Value(1.0), &source(&a, &tiles, c, erase));
            a.set(7, 9, &[to_u16(0.3)]);
            staging.stage_layer(&staged, LayerId(1), &vals, &source(&a, &tiles, c, erase));
            staging.stage_mask(&staged, LayerId(2), &MaskGray::Value(1.0), &source(&a, &tiles, c, erase));
            a.set(8, 9, &[to_u16(0.9)]);
            if stage_last {
                staging.stage_layer(&staged, LayerId(1), &vals, &source(&a, &tiles, c, erase));
                staging.stage_mask(&staged, LayerId(2), &MaskGray::Value(1.0), &source(&a, &tiles, c, erase));
            }
            let mut plain = base.clone();
            commit_layer(&mut plain, LayerId(1), (64, 64), &vals, source(&a, &tiles, c, erase), &mut Staging::default());
            commit_mask(&mut plain, LayerId(2), (64, 64), &MaskGray::Value(1.0), source(&a, &tiles, c, erase), &mut Staging::default());
            commit_layer(&mut staged, LayerId(1), (64, 64), &vals, source(&a, &tiles, c, erase), &mut staging);
            commit_mask(&mut staged, LayerId(2), (64, 64), &MaskGray::Value(1.0), source(&a, &tiles, c, erase), &mut staging);

            assert_eq!((&staged.layers, &staged.masks), (&plain.layers, &plain.masks), "erase {erase}, carried {carry}, staged last {stage_last}");
        }

        // The commit must read the current tile when its staged values are stale
        let mut px = base.clone();
        let mut staging = Staging::default();
        staging.stage_layer(&px, LayerId(1), &vals, &src(&a, &tiles, 1.0, false));
        staging.stage_mask(&px, LayerId(2), &MaskGray::Value(0.25), &src(&a, &tiles, 1.0, false));
        commit_layer(&mut px, LayerId(1), (64, 64), &vals, src(&a, &tiles, 1.0, false), &mut Staging::default());
        let mut expected = px.clone();
        commit_layer(&mut expected, LayerId(1), (64, 64), &vals, src(&a, &tiles, 1.0, false), &mut Staging::default());
        commit_mask(&mut expected, LayerId(2), (64, 64), &MaskGray::Value(1.0), src(&a, &tiles, 1.0, false), &mut Staging::default());
        commit_layer(&mut px, LayerId(1), (64, 64), &vals, src(&a, &tiles, 1.0, false), &mut staging);
        commit_mask(&mut px, LayerId(2), (64, 64), &MaskGray::Value(1.0), src(&a, &tiles, 1.0, false), &mut staging);

        assert_eq!((&px.layers, &px.masks), (&expected.layers, &expected.masks));
    }

    #[test]
    fn a_mask_stroke_paints_an_images_gray_per_texel_staged_or_not() {
        use std::sync::Arc;
        use texturecraft_compose::ImageRes;

        // A 2 × 1 image: black on the left half of the texture, white on the right
        let image = |name: &str, left: f32| MaskGray::Image { name: name.into(), image: Arc::new(ImageRes::new(2, 1, vec![[left; 4], [1.0; 4]], false)) };
        let mut a = TileImage::new(64, 64, 1);
        for (x, y) in [(16, 5), (48, 5)] {
            a.set(x, y, &[to_u16(1.0)]);
        }
        let tiles: BTreeSet<(u32, u32)> = [(0, 0)].into_iter().collect();
        let gray_at = |px: &PixelStore, x| from_u16(px.masks[&LayerId(4)].get(x, 5)[0]);

        let mut plain = PixelStore::default();
        commit_mask(&mut plain, LayerId(4), (64, 64), &image("scratches", 0.0), src(&a, &tiles, 1.0, false), &mut Staging::default());

        assert!(gray_at(&plain, 16) < 0.05 && gray_at(&plain, 48) > 0.95, "left {} right {}", gray_at(&plain, 16), gray_at(&plain, 48));

        // A resource replaced under the same name must invalidate its staged blend
        let mut staged = PixelStore::default();
        let mut staging = Staging::default();
        let previous_image = image("scratches", 0.5);
        staging.stage_mask(&staged, LayerId(4), &image("other", 0.5), &src(&a, &tiles, 1.0, false));
        staging.stage_mask(&staged, LayerId(4), &previous_image, &src(&a, &tiles, 1.0, false));

        commit_mask(&mut staged, LayerId(4), (64, 64), &image("scratches", 0.0), src(&a, &tiles, 1.0, false), &mut staging);

        assert_eq!(staged.masks, plain.masks);
    }

    #[test]
    fn cross_resolution_mask_commit_preserves_existing_pixels_and_untouched_tiles() {
        let mut pixels = PixelStore::default();
        let effect = LayerId(10);

        // Existing 256×256 mask has paint in tile (3, 3) outside the upcoming 128×128 stroke
        let mut existing_alpha = TileImage::new(256, 256, 1);
        existing_alpha.set(220, 220, &[to_u16(1.0)]);
        let existing_tiles: BTreeSet<(u32, u32)> = [(3, 3)].into_iter().collect();
        commit_mask(&mut pixels, effect, (256, 256), &MaskGray::Value(0.75), src(&existing_alpha, &existing_tiles, 1.0, false), &mut Staging::default());
        let untouched_before = Arc::clone(pixels.masks[&effect].tile_handle(3, 3).unwrap());

        // A 128×128 stroke in tile (0, 0) must keep the 256×256 image and its untouched tile
        let mut small_alpha = TileImage::new(128, 128, 1);
        for y in 8..16 {
            for x in 8..16 {
                small_alpha.set(x, y, &[to_u16(1.0)]);
            }
        }
        let small_tiles: BTreeSet<(u32, u32)> = [(0, 0)].into_iter().collect();
        let mut staging = Staging::default();
        staging.stage_mask(&pixels, effect, &MaskGray::Value(1.0), &src(&small_alpha, &small_tiles, 1.0, false));
        commit_mask(&mut pixels, effect, (128, 128), &MaskGray::Value(1.0), src(&small_alpha, &small_tiles, 1.0, false), &mut staging);

        let mask = &pixels.masks[&effect];
        assert_eq!((mask.width(), mask.height()), (256, 256));
        assert!(Arc::ptr_eq(mask.tile_handle(3, 3).unwrap(), &untouched_before), "untouched tile stays shared");
        assert!((from_u16(mask.get(220, 220)[0]) - 0.75).abs() < 1e-3);
        assert!((from_u16(mask.get(24, 24)[0]) - 1.0).abs() < 1e-3, "new 128×128 stroke mapped into 256×256");

        // Erasing at 128×128 removes only the mapped stroke and preserves far pixels
        commit_mask(&mut pixels, effect, (128, 128), &MaskGray::Value(0.0), src(&small_alpha, &small_tiles, 1.0, true), &mut Staging::default());
        let mask = &pixels.masks[&effect];
        assert_eq!((mask.width(), mask.height()), (256, 256));
        assert!(from_u16(mask.get(24, 24)[1]) < 1e-3);
        assert!((from_u16(mask.get(220, 220)[0]) - 0.75).abs() < 1e-3);

        // Reverse direction: a 256×256 stroke into an existing 128×128 mask preserves its size and existing paint
        let small_effect = LayerId(11);
        commit_mask(&mut pixels, small_effect, (128, 128), &MaskGray::Value(0.5), src(&small_alpha, &small_tiles, 1.0, false), &mut Staging::default());
        let mut big_alpha = TileImage::new(256, 256, 1);
        for y in 200..220 {
            for x in 200..220 {
                big_alpha.set(x, y, &[to_u16(1.0)]);
            }
        }
        let big_tiles: BTreeSet<(u32, u32)> = [(3, 3)].into_iter().collect();
        commit_mask(&mut pixels, small_effect, (256, 256), &MaskGray::Value(1.0), src(&big_alpha, &big_tiles, 1.0, false), &mut Staging::default());

        let small_mask = &pixels.masks[&small_effect];
        assert_eq!((small_mask.width(), small_mask.height()), (128, 128));
        assert!((from_u16(small_mask.get(12, 12)[0]) - 0.5).abs() < 1e-3);
        assert!((from_u16(small_mask.get(105, 105)[0]) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn cross_resolution_layer_commit_preserves_existing_pixels_with_carried_and_stencil() {
        let mut pixels = PixelStore::default();
        let layer = LayerId(20);
        let red: BTreeMap<Channel, [f32; 3]> = [(Channel::BaseColor, [1.0, 0.0, 0.0])].into_iter().collect();
        let mut existing_alpha = TileImage::new(256, 256, 1);
        existing_alpha.set(220, 220, &[to_u16(1.0)]);
        let existing_tiles: BTreeSet<(u32, u32)> = [(3, 3)].into_iter().collect();
        commit_layer(&mut pixels, layer, (256, 256), &red, src(&existing_alpha, &existing_tiles, 1.0, false), &mut Staging::default());

        // Carried straight green on a 128×128 stroke blends without dark fringes and keeps existing red
        let mut small_alpha = TileImage::new(128, 128, 1);
        let mut carried_green = TileImage::new(128, 128, 3);
        for y in 8..16 {
            for x in 8..16 {
                small_alpha.set(x, y, &[to_u16(1.0)]);
                carried_green.set(x, y, &[0, to_u16(1.0), 0]);
            }
        }
        let small_tiles: BTreeSet<(u32, u32)> = [(0, 0)].into_iter().collect();
        let carried: BTreeMap<Channel, TileImage> = [(Channel::BaseColor, carried_green)].into_iter().collect();
        commit_layer(
            &mut pixels,
            layer,
            (256, 256),
            &red,
            CommitSource { carried: Some(&carried), ..src(&small_alpha, &small_tiles, 1.0, false) },
            &mut Staging::default(),
        );

        let img = pixels.layer(layer, Channel::BaseColor).unwrap();
        assert_eq!((img.width(), img.height()), (256, 256));
        assert!(from_u16(img.get(220, 220)[0]) > 0.95, "existing red pixel preserved");
        assert!(from_u16(img.get(24, 24)[1]) > 0.95, "carried green mapped into 256×256");

        // Edge of carried stroke must keep pure green ratio (no dark fringe from unpainted neighbors)
        let edge = img.get(16, 24);
        let edge_cov = from_u16(edge[3]);
        assert!(edge_cov > 0.1, "edge has coverage: {edge_cov}");
        assert!((from_u16(edge[1]) / edge_cov - 1.0).abs() < 0.02, "straight carried green stays 1.0 at stroke edge");

        // Stencil coordinates passed to per_texel stay within the 128×128 stroke canvas
        let mut stencil_alpha = TileImage::new(128, 128, 1);
        for y in 80..96 {
            for x in 80..96 {
                stencil_alpha.set(x, y, &[to_u16(1.0)]);
            }
        }
        let stencil_tiles: BTreeSet<(u32, u32)> = [(1, 1)].into_iter().collect();
        let stencil_fn = |x: u32, y: u32| -> Option<(Option<[f32; 3]>, f32)> {
            assert!(x < 128 && y < 128, "per_texel coordinate out of stroke bounds: ({x}, {y})");
            Some((Some([0.0, 0.0, 1.0]), 1.0))
        };
        let per_texel: Option<TexelFn> = Some(&stencil_fn);
        commit_layer(
            &mut pixels,
            layer,
            (256, 256),
            &red,
            CommitSource { per_texel, ..src(&stencil_alpha, &stencil_tiles, 1.0, false) },
            &mut Staging::default(),
        );

        let img = pixels.layer(layer, Channel::BaseColor).unwrap();
        assert!(from_u16(img.get(176, 176)[2]) > 0.95, "stencil blue mapped into 256×256");
        assert!(from_u16(img.get(220, 220)[0]) > 0.95, "existing red still preserved");
    }

    #[test]
    fn cross_resolution_reduction_preserves_sparse_marks_with_and_without_stencil() {
        let red: BTreeMap<Channel, [f32; 3]> = [(Channel::BaseColor, [1.0, 0.0, 0.0])].into_iter().collect();

        // 4:1 reduction (512×512 -> 128×128): single texels at (32, 32) and (35, 35) survive without stencil
        let mut pixels = PixelStore::default();
        let mask_4x = LayerId(30);
        let mut big_alpha = TileImage::new(512, 512, 1);
        big_alpha.set(32, 32, &[to_u16(1.0)]);
        big_alpha.set(35, 35, &[to_u16(1.0)]);
        let tiles_4x: BTreeSet<(u32, u32)> = [(0, 0)].into_iter().collect();
        commit_mask(&mut pixels, mask_4x, (128, 128), &MaskGray::Value(1.0), src(&big_alpha, &tiles_4x, 1.0, false), &mut Staging::default());
        let reduced_4x = pixels.masks[&mask_4x].get(8, 8);
        assert!((from_u16(reduced_4x[1]) - 0.125).abs() < 1e-3, "expected 2/16 coverage at (8, 8), got {}", from_u16(reduced_4x[1]));
        assert!((from_u16(reduced_4x[0]) - 0.125).abs() < 1e-3, "expected premultiplied mask value 2/16 at (8, 8)");

        // Single-texel 4:1 mark at (32, 32) alone also survives (4n+0 falls between bilinear samples)
        let mask_4x_single = LayerId(31);
        let mut single_512 = TileImage::new(512, 512, 1);
        single_512.set(32, 32, &[to_u16(1.0)]);
        commit_mask(&mut pixels, mask_4x_single, (128, 128), &MaskGray::Value(1.0), src(&single_512, &tiles_4x, 1.0, false), &mut Staging::default());
        let single_reduced = pixels.masks[&mask_4x_single].get(8, 8);
        assert!((from_u16(single_reduced[1]) - 0.0625).abs() < 1e-3, "expected 1/16 coverage at (8, 8), got {}", from_u16(single_reduced[1]));

        // 4:1 reduction with all-pass stencil preserves sparse mark and pure stencil color
        let layer_4x = LayerId(32);
        let all_pass_512 = |x: u32, y: u32| -> Option<(Option<[f32; 3]>, f32)> {
            assert!(x < 512 && y < 512, "per_texel coordinate out of 512×512 bounds: ({x}, {y})");
            Some((Some([0.0, 0.0, 1.0]), 1.0))
        };
        let per_texel_512: Option<TexelFn> = Some(&all_pass_512);
        commit_layer(
            &mut pixels,
            layer_4x,
            (128, 128),
            &red,
            CommitSource { per_texel: per_texel_512, ..src(&single_512, &tiles_4x, 1.0, false) },
            &mut Staging::default(),
        );
        let px_4x = pixels.layer(layer_4x, Channel::BaseColor).unwrap().get(8, 8);
        let cov_4x = from_u16(px_4x[3]);
        assert!((cov_4x - 0.0625).abs() < 1e-3, "expected 1/16 stencil coverage at (8, 8), got {cov_4x}");
        assert!((from_u16(px_4x[2]) / cov_4x - 1.0).abs() < 0.02, "stencil blue keeps full straight value");

        // 2:1 reduction (256×256 -> 128×128) at even coordinate (32, 32): survives both without stencil and with all-pass stencil
        let mut single_256 = TileImage::new(256, 256, 1);
        single_256.set(32, 32, &[to_u16(1.0)]);
        let tiles_2x: BTreeSet<(u32, u32)> = [(0, 0)].into_iter().collect();
        let mask_2x = LayerId(33);
        commit_mask(&mut pixels, mask_2x, (128, 128), &MaskGray::Value(1.0), src(&single_256, &tiles_2x, 1.0, false), &mut Staging::default());
        assert!((from_u16(pixels.masks[&mask_2x].get(16, 16)[1]) - 0.25).abs() < 1e-3, "2:1 sparse mark keeps 1/4 coverage");

        let layer_2x = LayerId(34);
        let all_pass_256 = |x: u32, y: u32| -> Option<(Option<[f32; 3]>, f32)> {
            assert!(x < 256 && y < 256, "per_texel coordinate out of 256×256 bounds: ({x}, {y})");
            Some((Some([0.0, 1.0, 0.0]), 1.0))
        };
        let per_texel_256: Option<TexelFn> = Some(&all_pass_256);
        commit_layer(
            &mut pixels,
            layer_2x,
            (128, 128),
            &red,
            CommitSource { per_texel: per_texel_256, ..src(&single_256, &tiles_2x, 1.0, false) },
            &mut Staging::default(),
        );
        let px_2x = pixels.layer(layer_2x, Channel::BaseColor).unwrap().get(16, 16);
        let cov_2x = from_u16(px_2x[3]);
        assert!((cov_2x - 0.25).abs() < 1e-3, "2:1 stencil sparse mark at even coord keeps 1/4 coverage, got {cov_2x}");
        assert!((from_u16(px_2x[1]) / cov_2x - 1.0).abs() < 0.02, "2:1 stencil green keeps full straight value");

        // Nearby rejection: a blocking stencil still rejects the sparse mark completely
        let layer_blocked = LayerId(35);
        let blocked_256 = |_: u32, _: u32| -> Option<(Option<[f32; 3]>, f32)> { None };
        let per_texel_blocked: Option<TexelFn> = Some(&blocked_256);
        commit_layer(
            &mut pixels,
            layer_blocked,
            (128, 128),
            &red,
            CommitSource { per_texel: per_texel_blocked, ..src(&single_256, &tiles_2x, 1.0, false) },
            &mut Staging::default(),
        );
        assert_eq!(pixels.layer(layer_blocked, Channel::BaseColor).unwrap().allocated_count(), 0, "blocked stencil writes no tiles");

        // 4:1 carried stroke preserves sparse straight color without dark fringing
        let layer_carried = LayerId(36);
        let mut carried_512 = TileImage::new(512, 512, 3);
        carried_512.set(32, 32, &[0, to_u16(1.0), 0]);
        let carried_map: BTreeMap<Channel, TileImage> = [(Channel::BaseColor, carried_512)].into_iter().collect();
        commit_layer(
            &mut pixels,
            layer_carried,
            (128, 128),
            &red,
            CommitSource { carried: Some(&carried_map), ..src(&single_512, &tiles_4x, 1.0, false) },
            &mut Staging::default(),
        );
        let px_carried = pixels.layer(layer_carried, Channel::BaseColor).unwrap().get(8, 8);
        let cov_carried = from_u16(px_carried[3]);
        assert!((cov_carried - 0.0625).abs() < 1e-3, "4:1 carried sparse mark keeps 1/16 coverage, got {cov_carried}");
        assert!((from_u16(px_carried[1]) / cov_carried - 1.0).abs() < 0.02, "4:1 carried green keeps full straight value");
    }
}
