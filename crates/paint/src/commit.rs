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

mod commit_batch;
mod resampled_tile;

pub use commit_batch::CommitBatch;
use resampled_tile::ResampledTile;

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
        let mut pending = HashMap::new();
        let remaining = BTreeSet::new();
        over_resampled_batched(img, b, src, stroke_alpha, &mut pending, &remaining);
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

/// Blend one source batch into `img`, preserving pending cross-resolution accumulators until
/// every source tile overlapping a destination tile has arrived.
fn over_with_pending(
    img: &mut TileImage,
    blend: &Blend,
    src: &CommitSource,
    staged: Option<StagedImage>,
    pending: &mut HashMap<(u32, u32), ResampledTile>,
    remaining: &BTreeSet<(u32, u32)>,
) {
    let stroke_alpha = blend.alpha.unwrap_or(src.alpha);
    if (img.width(), img.height()) != (stroke_alpha.width(), stroke_alpha.height()) {
        over_resampled_batched(img, blend, src, stroke_alpha, pending, remaining);
    } else {
        over(img, blend, src, staged);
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

/// Precomputed 1D resampling taps `(source_coord, weight)`, grouped into contiguous per-tile
/// runs `(tile_coord, tap_start, tap_end)`, and per-pixel slices of those runs along one tile edge
type AxisTileTaps = (Vec<(u32, f32)>, Vec<(u32, usize, usize)>, [(usize, usize); TILE as usize]);

/// Active source tile slices `(alpha_tile, optional_carried_tile)`
type ActiveSourceTile<'a> = (&'a [u16], Option<&'a [u16]>);

/// Pending cross-resolution accumulators keyed by destination tile coordinate
type PendingTiles = HashMap<(u32, u32), ResampledTile>;

/// Active source tiles overlapping a destination tile, plus their active x and y tile coordinates
type ActiveSourceGrid<'a> = (HashMap<(u32, u32), ActiveSourceTile<'a>>, BTreeSet<u32>, BTreeSet<u32>);

/// One destination tile queued for cross-resolution accumulation or finalization
type ResampledWork = ((u32, u32), bool, bool, Option<ResampledTile>);

/// Finished tile pixels or deferred accumulator produced for one destination tile
type ResampledOutcome = ((u32, u32), Option<Vec<u16>>, Option<ResampledTile>);

/// Precompute 1D resampling taps `(source_coord, weight)` restricted to source tile coordinates
/// in `active_tiles`, grouped by source tile for each pixel along one tile edge.
/// Uses bilinear interpolation when `source <= dest` and exact area box-averaging when
/// `source > dest`, preserving exact original area weights while skipping untouched source tiles.
fn axis_taps_for_tiles(origin: u32, count: u32, source: u32, dest: u32, active_tiles: &BTreeSet<u32>) -> AxisTileTaps {
    let mut taps = Vec::new();
    let mut tile_runs = Vec::new();
    let mut pixel_runs = [(0usize, 0usize); TILE as usize];
    for (local, pixel_range) in pixel_runs.iter_mut().take(count as usize).enumerate() {
        let run_start = tile_runs.len();
        let pixel = origin + local as u32;
        if source > dest {
            let lo = u64::from(pixel) * u64::from(source);
            let hi = u64::from(pixel + 1) * u64::from(source);
            let dest_u64 = u64::from(dest);
            let first = (lo / dest_u64) as u32;
            let last_excl = (hi.div_ceil(dest_u64) as u32).min(source);
            if first < last_excl {
                let inv_source = 1.0 / source as f32;
                let first_tile = first / TILE;
                let last_tile_incl = (last_excl - 1) / TILE;
                for &tile_coord in active_tiles.range(first_tile..=last_tile_incl) {
                    let tap_start = taps.len();
                    let sample_lo = first.max(tile_coord * TILE);
                    let sample_hi = last_excl.min((tile_coord + 1).saturating_mul(TILE));
                    for sample in sample_lo..sample_hi {
                        let cell_lo = u64::from(sample) * dest_u64;
                        let cell_hi = u64::from(sample + 1) * dest_u64;
                        let overlap = hi.min(cell_hi).saturating_sub(lo.max(cell_lo));
                        if overlap > 0 {
                            taps.push((sample, overlap as f32 * inv_source));
                        }
                    }
                    if taps.len() > tap_start {
                        tile_runs.push((tile_coord, tap_start, taps.len()));
                    }
                }
            }
        } else {
            let (first, second, weight) = resize_axis(pixel, source, dest);
            let pair: [(u32, f32); 2] = if first == second || weight == 0 {
                [(first, 1.0), (first, 0.0)]
            } else if weight >= RESIZE_ONE {
                [(second, 1.0), (second, 0.0)]
            } else {
                let fraction = weight as f32 / RESIZE_ONE as f32;
                [(first, 1.0 - fraction), (second, fraction)]
            };
            for (sample, tap_weight) in pair {
                if tap_weight <= 0.0 {
                    continue;
                }

                let tile_coord = sample / TILE;
                if !active_tiles.contains(&tile_coord) {
                    continue;
                }

                let tap_index = taps.len();
                taps.push((sample, tap_weight));
                if tile_runs.len() > run_start
                    && let Some(last) = tile_runs.last_mut()
                    && last.0 == tile_coord
                {
                    last.2 = taps.len();
                } else {
                    tile_runs.push((tile_coord, tap_index, taps.len()));
                }
            }
        }
        *pixel_range = (run_start, tile_runs.len());
    }

    (taps, tile_runs, pixel_runs)
}

/// Whether destination tile `(tile_x, tile_y)` has any allocated source tile from `tiles` in its
/// resampling footprint.
fn footprint_overlaps_tiles(
    stroke_alpha: &TileImage,
    carried: Option<&TileImage>,
    tiles: &BTreeSet<(u32, u32)>,
    dst_size: [u32; 2],
    (tile_x, tile_y): (u32, u32),
) -> bool {
    if tiles.is_empty() {
        return false;
    }

    let (start, end) = stroke_alpha.resize_footprint(dst_size, [tile_x..tile_x + 1, tile_y..tile_y + 1]);
    let (min_sx, max_sx) = (start[0] / TILE, end[0].div_ceil(TILE));
    let (min_sy, max_sy) = (start[1] / TILE, end[1].div_ceil(TILE));
    let tile_active = |sx: u32, sy: u32| stroke_alpha.is_allocated(sx, sy) && carried.is_none_or(|img| img.is_allocated(sx, sy));
    let footprint_area = u64::from(max_sx.saturating_sub(min_sx)) * u64::from(max_sy.saturating_sub(min_sy));
    if (tiles.len() as u64) <= footprint_area {
        tiles.iter().any(|&(sx, sy)| sx >= min_sx && sx < max_sx && sy >= min_sy && sy < max_sy && tile_active(sx, sy))
    } else {
        (min_sy..max_sy).any(|sy| (min_sx..max_sx).any(|sx| tiles.contains(&(sx, sy)) && tile_active(sx, sy)))
    }
}

/// Collect allocated source tiles from `batch_tiles` overlapping destination tile `(tile_x, tile_y)`
/// together with their active x and y tile coordinates.
fn active_tiles_for_dest<'a>(
    stroke_alpha: &'a TileImage,
    carried: Option<&'a TileImage>,
    batch_tiles: &BTreeSet<(u32, u32)>,
    dst_size: [u32; 2],
    (tile_x, tile_y): (u32, u32),
) -> ActiveSourceGrid<'a> {
    let (start, end) = stroke_alpha.resize_footprint(dst_size, [tile_x..tile_x + 1, tile_y..tile_y + 1]);
    let (min_sx, max_sx) = (start[0] / TILE, end[0].div_ceil(TILE));
    let (min_sy, max_sy) = (start[1] / TILE, end[1].div_ceil(TILE));
    let mut active = HashMap::new();
    let mut active_x = BTreeSet::new();
    let mut active_y = BTreeSet::new();

    let mut insert_if_allocated = |sx: u32, sy: u32| {
        let Some(alpha_tile) = stroke_alpha.tile(sx, sy) else {
            return;
        };

        let carried_tile = match carried {
            Some(img) => match img.tile(sx, sy) {
                Some(tile) => Some(tile),
                None => return,
            },
            None => None,
        };
        active.insert((sx, sy), (alpha_tile, carried_tile));
        active_x.insert(sx);
        active_y.insert(sy);
    };

    let footprint_area = u64::from(max_sx.saturating_sub(min_sx)) * u64::from(max_sy.saturating_sub(min_sy));
    if (batch_tiles.len() as u64) <= footprint_area {
        for &(sx, sy) in batch_tiles {
            if sx >= min_sx && sx < max_sx && sy >= min_sy && sy < max_sy {
                insert_if_allocated(sx, sy);
            }
        }
    } else {
        for sy in min_sy..max_sy {
            for sx in min_sx..max_sx {
                if batch_tiles.contains(&(sx, sy)) {
                    insert_if_allocated(sx, sy);
                }
            }
        }
    }

    (active, active_x, active_y)
}

/// Blend a cross-resolution stroke batch into `img` while keeping `img`'s size and untouched tiles
/// intact. Any destination tile that still has unsubmitted source tiles in `remaining` stays in
/// `pending` until its final contributing batch arrives, so each destination pixel blends once.
fn over_resampled_batched(
    img: &mut TileImage,
    blend: &Blend,
    source: &CommitSource,
    stroke_alpha: &TileImage,
    pending: &mut HashMap<(u32, u32), ResampledTile>,
    remaining: &BTreeSet<(u32, u32)>,
) {
    let (dst_w, dst_h) = (img.width(), img.height());
    let (src_w, src_h) = (stroke_alpha.width(), stroke_alpha.height());
    if dst_w == 0 || dst_h == 0 || src_w == 0 || src_h == 0 || (source.tiles.is_empty() && pending.is_empty()) {
        return;
    }

    let comps = img.comps();
    let empty = empty_texel(blend.kind, comps);
    let gray_source = if source.erase || blend.carried.is_some() { None } else { blend.gray };
    let track_values = blend.carried.is_some() || (blend.stencil_color && gray_source.is_none());
    let dst_size = [dst_w, dst_h];
    let dst_tiles_x = dst_w.div_ceil(TILE);
    let dst_tiles_y = dst_h.div_ceil(TILE);

    let mut work: Vec<ResampledWork> = Vec::new();
    for tile_y in 0..dst_tiles_y {
        for tile_x in 0..dst_tiles_x {
            let coord = (tile_x, tile_y);
            if source.erase && !img.is_allocated(tile_x, tile_y) {
                pending.remove(&coord);
                continue;
            }

            let overlaps_batch = footprint_overlaps_tiles(stroke_alpha, blend.carried, source.tiles, dst_size, coord);
            let has_pending = pending.contains_key(&coord);
            if !overlaps_batch && !has_pending {
                continue;
            }

            let overlaps_remaining = footprint_overlaps_tiles(stroke_alpha, blend.carried, remaining, dst_size, coord);
            if !overlaps_batch && overlaps_remaining {
                continue;
            }

            work.push((coord, overlaps_batch, overlaps_remaining, pending.remove(&coord)));
        }
    }

    let image = &*img;
    let outcomes: Vec<ResampledOutcome> = work
        .into_par_iter()
        .filter_map(|(coord, overlaps_batch, overlaps_remaining, existing)| {
            let mut accum = existing.unwrap_or_else(|| ResampledTile::new(track_values));
            if overlaps_batch {
                accumulate_tile_resampled(&mut accum, (dst_w, dst_h, comps), coord, stroke_alpha, blend, source);
            }
            if overlaps_remaining {
                return accum.has_contributions.then_some((coord, None, Some(accum)));
            }

            if !accum.has_contributions {
                return None;
            }

            let mut dst = match image.tile(coord.0, coord.1) {
                Some(tile) => tile.to_vec(),
                None => empty.repeat(TILE_AREA),
            };
            let changed = blend_accumulated_tile(&mut dst, &accum, (dst_w, dst_h, comps), coord, blend, source);
            changed.then_some((coord, Some(dst), None))
        })
        .collect();

    for ((tile_x, tile_y), finished, deferred) in outcomes {
        if let Some(data) = finished {
            img.set_tile(tile_x, tile_y, Some(Arc::new(data)));
        } else if let Some(accum) = deferred {
            pending.insert((tile_x, tile_y), accum);
        }
    }
}

/// Accumulate cross-resolution stroke contributions from `source.tiles` into destination tile
/// `(tile_x, tile_y)`.
fn accumulate_tile_resampled(
    accum: &mut ResampledTile,
    (dst_w, dst_h, components): (u32, u32, usize),
    (tile_x, tile_y): (u32, u32),
    stroke_alpha: &TileImage,
    blend: &Blend,
    source: &CommitSource,
) {
    let (src_w, src_h) = (stroke_alpha.width(), stroke_alpha.height());
    let value_count = components.saturating_sub(1);
    let carried_comps = blend.carried.map_or(0, TileImage::comps);
    let gray_source = if source.erase || blend.carried.is_some() { None } else { blend.gray };
    let left = tile_x * TILE;
    let top = tile_y * TILE;
    let columns = TILE.min(dst_w.saturating_sub(left));
    let rows = TILE.min(dst_h.saturating_sub(top));
    let (active_tiles, active_x, active_y) = active_tiles_for_dest(stroke_alpha, blend.carried, source.tiles, [dst_w, dst_h], (tile_x, tile_y));
    if active_tiles.is_empty() {
        return;
    }

    let (x_taps, x_runs, x_pixel_runs) = axis_taps_for_tiles(left, columns, src_w, dst_w, &active_x);
    let (y_taps, y_runs, y_pixel_runs) = axis_taps_for_tiles(top, rows, src_h, dst_h, &active_y);

    for local_y in 0..rows {
        let (yr_start, yr_end) = y_pixel_runs.get(local_y as usize).copied().unwrap_or((0, 0));
        if yr_start == yr_end {
            continue;
        }

        let y_run_slice = y_runs.get(yr_start..yr_end).unwrap_or(&[]);
        for local_x in 0..columns {
            let (xr_start, xr_end) = x_pixel_runs.get(local_x as usize).copied().unwrap_or((0, 0));
            if xr_start == xr_end {
                continue;
            }

            let x_run_slice = x_runs.get(xr_start..xr_end).unwrap_or(&[]);
            let mut alpha_sum = 0.0f32;
            let mut value_sum = [0.0f32; 3];
            let mut has_stencil_color = false;

            for &(sty, yt_start, yt_end) in y_run_slice {
                let y_slice = y_taps.get(yt_start..yt_end).unwrap_or(&[]);
                for &(stx, xt_start, xt_end) in x_run_slice {
                    let Some(&(alpha_tile, carried_tile)) = active_tiles.get(&(stx, sty)) else {
                        continue;
                    };

                    let x_slice = x_taps.get(xt_start..xt_end).unwrap_or(&[]);
                    for &(sy, wy) in y_slice {
                        let row_offset = (sy % TILE) * TILE;
                        for &(sx, wx) in x_slice {
                            let local_idx = (row_offset + sx % TILE) as usize;
                            let alpha = from_u16(alpha_tile.get(local_idx).copied().unwrap_or(0));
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

                            if let Some(carried_data) = carried_tile {
                                let base = local_idx * carried_comps;
                                let raw = carried_data.get(base..base + carried_comps).unwrap_or(&[]);
                                for (acc, &v) in value_sum.iter_mut().zip(raw.iter().take(value_count)) {
                                    *acc += contrib * dec(blend.kind, v);
                                }
                            } else if blend.stencil_color && gray_source.is_none() {
                                if let Some(color) = tap_stencil_color {
                                    for (acc, &c) in value_sum.iter_mut().zip(&color) {
                                        *acc += contrib * c;
                                    }
                                    has_stencil_color = true;
                                } else {
                                    for (acc, &v) in value_sum.iter_mut().zip(blend.value.iter().take(3)) {
                                        *acc += contrib * v;
                                    }
                                }
                            }

                            alpha_sum += contrib;
                        }
                    }
                }
            }

            if alpha_sum <= 0.0 {
                continue;
            }

            let texel_index = (local_y * TILE + local_x) as usize;
            if let Some(slot) = accum.alpha.get_mut(texel_index) {
                *slot += alpha_sum;
            }
            if let Some(values) = accum.values.as_mut()
                && let Some(slot) = values.get_mut(texel_index)
            {
                for (acc, &v) in slot.iter_mut().zip(&value_sum) {
                    *acc += v;
                }
            }
            if has_stencil_color {
                accum.mark_stencil_color(texel_index);
            }
            accum.has_contributions = true;
        }
    }
}

/// Blend completed cross-resolution contributions from `accum` once into destination tile `dst`.
/// Returns whether any texel in `dst` changed.
fn blend_accumulated_tile(
    dst: &mut [u16],
    accum: &ResampledTile,
    (dst_w, dst_h, components): (u32, u32, usize),
    (tile_x, tile_y): (u32, u32),
    blend: &Blend,
    source: &CommitSource,
) -> bool {
    if !accum.has_contributions {
        return false;
    }

    let opacity = source.opacity.clamp(0.0, 1.0);
    let gray_source = if source.erase || blend.carried.is_some() { None } else { blend.gray };
    let left = tile_x * TILE;
    let top = tile_y * TILE;
    let columns = TILE.min(dst_w.saturating_sub(left));
    let rows = TILE.min(dst_h.saturating_sub(top));
    let mut changed = false;

    for local_y in 0..rows {
        let dy = top + local_y;
        for local_x in 0..columns {
            let texel_index = (local_y * TILE + local_x) as usize;
            let alpha_sum = accum.alpha.get(texel_index).copied().unwrap_or(0.0);
            if alpha_sum <= 0.0 {
                continue;
            }

            let weight = (alpha_sum * opacity).clamp(0.0, 1.0);
            if weight <= 0.0 {
                continue;
            }

            let accumulated_value = accum.values.as_ref().and_then(|values| values.get(texel_index)).map(|sum| sum.map(|v| v / alpha_sum));
            let carried_value = blend.carried.is_some().then_some(accumulated_value).flatten();
            let stencil = (blend.carried.is_none() && accum.has_stencil_color(texel_index)).then_some(accumulated_value).flatten();

            let Some((coverage_slot, values)) = dst.get_mut(texel_index * components..(texel_index + 1) * components).and_then(<[u16]>::split_last_mut) else {
                continue;
            };

            let dx = left + local_x;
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

    #[test]
    fn axis_taps_exclude_untouched_source_tiles_and_preserve_sparse_weights() {
        // 8192×8192 -> 128×128 with only tile (0, 0) allocated expands taps only for pixel 0
        let active: BTreeSet<u32> = [0].into_iter().collect();
        let (taps, tile_runs, pixel_runs) = axis_taps_for_tiles(0, TILE, 8192, 128, &active);
        assert_eq!(taps.len(), TILE as usize, "only the 64 texels of the one allocated source tile are emitted");
        assert_eq!(tile_runs, vec![(0, 0, TILE as usize)]);
        assert_eq!(pixel_runs[0], (0, 1));
        assert!(pixel_runs[1..].iter().all(|&(start, end)| start == end), "untouched pixels have zero tap runs");
        assert!(taps.iter().all(|&(_, weight)| (weight - 1.0 / 64.0).abs() < 1e-6), "exact 1/64 area weights preserved");

        // End-to-end 8192×8192 -> 128×128 sparse mark keeps exact 1/4096 area-weighted coverage
        let mut pixels = PixelStore::default();
        let mask_id = LayerId(40);
        let mut sparse_8k = TileImage::new(8192, 8192, 1);
        for y in 0..8 {
            for x in 0..8 {
                sparse_8k.set(x, y, &[to_u16(1.0)]);
            }
        }
        let tiles_8k: BTreeSet<(u32, u32)> = [(0, 0)].into_iter().collect();
        commit_mask(&mut pixels, mask_id, (128, 128), &MaskGray::Value(1.0), src(&sparse_8k, &tiles_8k, 1.0, false), &mut Staging::default());
        let reduced = pixels.masks[&mask_id].get(0, 0);
        assert!((from_u16(reduced[1]) - (64.0 / 4096.0)).abs() < 1e-3, "expected 64/4096 coverage, got {}", from_u16(reduced[1]));
        assert_eq!(pixels.masks[&mask_id].get(1, 0)[1], 0, "untouched destination texel remains unpainted");
    }

    #[test]
    fn cross_resolution_batched_stencil_commit_matches_single_batch() {
        let red: BTreeMap<Channel, [f32; 3]> = [(Channel::BaseColor, [1.0, 0.0, 0.0])].into_iter().collect();

        // 1) 1024×1024 -> 2048×2048 upsampling across batch boundary between source columns 511 and 512
        let mut alpha_1k = TileImage::new(1024, 1024, 1);
        let full_tile = Arc::new(vec![u16::MAX; TILE_AREA]);
        let batch_a: BTreeSet<(u32, u32)> = [(7, 0)].into_iter().collect();
        let batch_b: BTreeSet<(u32, u32)> = [(8, 0)].into_iter().collect();
        let all_tiles: BTreeSet<(u32, u32)> = batch_a.union(&batch_b).copied().collect();
        for &(tx, ty) in &all_tiles {
            alpha_1k.set_tile(tx, ty, Some(Arc::clone(&full_tile)));
        }

        let stencil_fn = |x: u32, _y: u32| -> Option<(Option<[f32; 3]>, f32)> {
            let color = if x < 512 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
            Some((Some(color), 1.0))
        };
        let per_texel: Option<TexelFn> = Some(&stencil_fn);

        let mut single = PixelStore::default();
        let mut batched = PixelStore::default();
        let layer = LayerId(50);
        let mask = LayerId(51);
        commit_layer(&mut single, layer, (2048, 2048), &red, CommitSource { per_texel, ..src(&alpha_1k, &all_tiles, 1.0, false) }, &mut Staging::default());
        commit_mask(
            &mut single,
            mask,
            (2048, 2048),
            &MaskGray::Value(1.0),
            CommitSource { per_texel, ..src(&alpha_1k, &all_tiles, 1.0, false) },
            &mut Staging::default(),
        );

        let mut layer_batch = CommitBatch::new(&all_tiles);
        let mut mask_batch = CommitBatch::new(&all_tiles);
        for batch in [&batch_a, &batch_b] {
            layer_batch.commit_layer(
                &mut batched,
                layer,
                (2048, 2048),
                &red,
                CommitSource { per_texel, ..src(&alpha_1k, batch, 1.0, false) },
                &mut Staging::default(),
            );
            mask_batch.commit_mask(
                &mut batched,
                mask,
                (2048, 2048),
                &MaskGray::Value(1.0),
                CommitSource { per_texel, ..src(&alpha_1k, batch, 1.0, false) },
                &mut Staging::default(),
            );
        }
        assert!(!layer_batch.has_pending(), "layer batch flushed all boundary accumulators");
        assert!(!mask_batch.has_pending(), "mask batch flushed all boundary accumulators");
        assert_eq!(batched.layers, single.layers, "two-batch cross-res stencil layer commit matches single-batch commit");
        assert_eq!(batched.masks, single.masks, "two-batch cross-res stencil mask commit matches single-batch commit");
        assert_eq!(batched.layer(layer, Channel::BaseColor).unwrap().get(1023, 32)[3], u16::MAX, "straddling pixel reaches full coverage");
        assert_eq!(batched.masks[&mask].get(1023, 32)[1], u16::MAX, "straddling mask pixel reaches full coverage");

        // Erasing the same straddling tiles in two batches matches a single-batch erase
        commit_layer(&mut single, layer, (2048, 2048), &red, CommitSource { per_texel, ..src(&alpha_1k, &all_tiles, 1.0, true) }, &mut Staging::default());
        let mut erase_batch = CommitBatch::new(&all_tiles);
        for batch in [&batch_a, &batch_b] {
            erase_batch.commit_layer(
                &mut batched,
                layer,
                (2048, 2048),
                &red,
                CommitSource { per_texel, ..src(&alpha_1k, batch, 1.0, true) },
                &mut Staging::default(),
            );
        }
        assert!(!erase_batch.has_pending());
        assert_eq!(batched.layers, single.layers, "two-batch cross-res stencil erase matches single-batch erase");
        assert_eq!(batched.layer(layer, Channel::BaseColor).unwrap().get(1023, 32)[3], 0, "straddling pixel erases cleanly to zero");

        // 2) 512×512 -> 128×128 (4:1 reduction) across two batches preserves sparse reduction marks identically
        let mut alpha_512 = TileImage::new(512, 512, 1);
        alpha_512.set(32, 32, &[to_u16(1.0)]);
        alpha_512.set(64, 32, &[to_u16(1.0)]);
        let red_a: BTreeSet<(u32, u32)> = [(0, 0)].into_iter().collect();
        let red_b: BTreeSet<(u32, u32)> = [(1, 0)].into_iter().collect();
        let red_all: BTreeSet<(u32, u32)> = red_a.union(&red_b).copied().collect();
        let all_pass = |_: u32, _: u32| -> Option<(Option<[f32; 3]>, f32)> { Some((Some([0.0, 1.0, 0.0]), 1.0)) };
        let per_texel_512: Option<TexelFn> = Some(&all_pass);

        let mut single_down = PixelStore::default();
        let mut batched_down = PixelStore::default();
        let layer_down = LayerId(52);
        commit_layer(
            &mut single_down,
            layer_down,
            (128, 128),
            &red,
            CommitSource { per_texel: per_texel_512, ..src(&alpha_512, &red_all, 1.0, false) },
            &mut Staging::default(),
        );
        let mut down_batch = CommitBatch::new(&red_all);
        for batch in [&red_a, &red_b] {
            down_batch.commit_layer(
                &mut batched_down,
                layer_down,
                (128, 128),
                &red,
                CommitSource { per_texel: per_texel_512, ..src(&alpha_512, batch, 1.0, false) },
                &mut Staging::default(),
            );
        }
        assert!(!down_batch.has_pending());
        assert_eq!(batched_down.layers, single_down.layers, "two-batch 4:1 reduction commit matches single-batch commit");
        assert!((from_u16(batched_down.layer(layer_down, Channel::BaseColor).unwrap().get(8, 8)[3]) - 0.0625).abs() < 1e-3);
        assert!((from_u16(batched_down.layer(layer_down, Channel::BaseColor).unwrap().get(16, 8)[3]) - 0.0625).abs() < 1e-3);

        // 2b) 192×192 -> 128×128 (3:2 reduction): destination pixel (42, 42) straddles tiles (0, 0) and (1, 0)
        let mut alpha_192 = TileImage::new(192, 192, 1);
        for &(tx, ty) in &[(0, 0), (1, 0)] {
            alpha_192.set_tile(tx, ty, Some(Arc::clone(&full_tile)));
        }
        let mut single_3_2 = PixelStore::default();
        let mut batched_3_2 = PixelStore::default();
        let layer_3_2 = LayerId(54);
        commit_layer(
            &mut single_3_2,
            layer_3_2,
            (128, 128),
            &red,
            CommitSource { per_texel: per_texel_512, ..src(&alpha_192, &red_all, 1.0, false) },
            &mut Staging::default(),
        );
        let mut batch_3_2 = CommitBatch::new(&red_all);
        for batch in [&red_a, &red_b] {
            batch_3_2.commit_layer(
                &mut batched_3_2,
                layer_3_2,
                (128, 128),
                &red,
                CommitSource { per_texel: per_texel_512, ..src(&alpha_192, batch, 1.0, false) },
                &mut Staging::default(),
            );
        }
        assert!(!batch_3_2.has_pending());
        assert_eq!(batched_3_2.layers, single_3_2.layers, "two-batch 3:2 straddling reduction matches single-batch commit");
        assert_eq!(batched_3_2.layer(layer_3_2, Channel::BaseColor).unwrap().get(42, 10)[3], u16::MAX, "straddling 3:2 reduction pixel reaches full coverage");

        // 3) Blocking stencil across batches leaves zero allocated tiles and no pending state
        let blocked = |_: u32, _: u32| -> Option<(Option<[f32; 3]>, f32)> { None };
        let per_texel_blocked: Option<TexelFn> = Some(&blocked);
        let mut blocked_pixels = PixelStore::default();
        let blocked_layer = LayerId(53);
        let mut blocked_batch = CommitBatch::new(&all_tiles);
        for batch in [&batch_a, &batch_b] {
            blocked_batch.commit_layer(
                &mut blocked_pixels,
                blocked_layer,
                (2048, 2048),
                &red,
                CommitSource { per_texel: per_texel_blocked, ..src(&alpha_1k, batch, 1.0, false) },
                &mut Staging::default(),
            );
        }
        assert!(!blocked_batch.has_pending());
        assert_eq!(blocked_pixels.layer(blocked_layer, Channel::BaseColor).unwrap().allocated_count(), 0);
    }
}
