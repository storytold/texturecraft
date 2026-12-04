//! Skin pores: grainy, mottled skin crossed by three bent networks of fine creases, with small round pores sitting along the creases

use texturecraft_geom::glam::Vec2;

use super::{BlobSizes, LAYER_SEED_STRIDE, blobs, grain, layers};

mod nearest_two;

use nearest_two::NearestTwo;

/// The crease networks: cells per repeat and how deep each cuts, from the widest cells to the finest
const CREASE_NETWORKS: [(u32, f32); 3] = [(14, 1.0), (24, 0.8), (40, 0.6)];

/// How far a crease network's points stray from their cells' middles, 0 (a grid) to 1 (anywhere in the cell)
const CREASE_JITTER: f32 = 0.9;

/// How wide a crease is, in cells of its network: where the two nearest points' distances differ by less than this
const CREASE_WIDTH: f32 = 0.12;

/// The deepest the crossing creases add up to, so a junction of three is no pit
const DEEPEST_CREASES: f32 = 1.3;

/// The slow wave that bends the creases: its reach (repeats), cells per repeat, layers and each layer's strength against the last
const CREASE_WARP: f32 = 0.06;
const CREASE_WARP_CELLS: u32 = 4;
const CREASE_WARP_LAYERS: u32 = 2;
const CREASE_WARP_ROUGHNESS: f32 = 0.5;

/// The quick wobble that makes the creases jagged: its reach (repeats) and cells per repeat
const CREASE_WOBBLE: f32 = 0.01;
const CREASE_WOBBLE_CELLS: u32 = 48;

/// The noise that cuts the creases into broken pieces: cells per repeat, the level below which a crease is gone, and how quickly it comes back above it
const CREASE_BREAK_CELLS: u32 = 10;
const CREASE_BREAK_BELOW: f32 = 0.1;
const CREASE_BREAK_HARDNESS: f32 = 4.0;

/// How the grain breaks a crease up: its depth where the grain is darkest, and how much more it reaches where the grain is brightest
const CREASE_GRAIN_FLOOR: f32 = 0.1;
const CREASE_GRAIN_REACH: f32 = 1.8;

/// The network whose cells shade the skin (the widest one), and the network the pores follow (the middle one) and how close to its creases a pore shows, in cells of that network: fully on a crease, gone this far away
const SHADE_NETWORK: usize = 0;
const PORE_NETWORK: usize = 1;
const PORE_CREASE_REACH: f32 = 0.3;

/// The pores: cells per repeat (finer than every crease network, so several sit along one crease), how far they stray from their cells' middles, and their radii at Pore size 1 (cells), spread evenly
const PORE_CELLS: u32 = 44;
const PORE_JITTER: f32 = 0.6;
const PORE_RADII: BlobSizes = BlobSizes { smallest: 0.25, largest: 0.34, skew: 1.0 };

/// A pore's depth: half at the shallowest, full at the deepest
const SHALLOWEST_PORE: f32 = 0.5;

/// How far each widest crease cell's own tone moves the skin, faded out this close to its border (cells) so no step shows where the nearest cell changes
const CELL_SHADE: f32 = 0.06;
const CELL_SHADE_FADE: f32 = 0.3;

/// The skin's tone: its middle, how far mottling and grain move it, and how deep creases and pores cut
const SKIN_MIDDLE: f32 = 0.5;
const SKIN_MOTTLING: f32 = 0.42;
const SKIN_GRAIN: f32 = 0.8;
const SKIN_CREASE_DEPTH: f32 = 0.3;
const SKIN_PORE_DEPTH: f32 = 0.5;

/// The mottling: layers from one cell per repeat, each 0.6 as strong as the last
const MOTTLING_LAYERS: u32 = 4;
const MOTTLING_ROUGHNESS: f32 = 0.6;

/// The grain: cells per repeat of its first layer, and layers
const SKIN_GRAIN_CELLS: u32 = 192;
const SKIN_GRAIN_LAYERS: u32 = 2;

/// The seed offsets of the skin's parts
const CREASE_WARP_ACROSS_SALT: u32 = 1006;
const CREASE_WARP_DOWN_SALT: u32 = 2007;
const CREASE_WOBBLE_ACROSS_SALT: u32 = 61;
const CREASE_WOBBLE_DOWN_SALT: u32 = 62;
const CREASE_BREAK_SALT: u32 = 77;
const SKIN_GRAIN_SALT: u32 = 7;
const MOTTLING_SALT: u32 = 9;
const PORES_SALT: u32 = 101;

/// `point` bent by the slow wave and the quick wobble, where the crease networks are read
fn crease_point(point: Vec2, seed: u32, period: Option<u32>) -> Vec2 {
    let bend = |salt: u32| layers(point, period, seed.wrapping_add(salt), CREASE_WARP_LAYERS, CREASE_WARP_CELLS, CREASE_WARP_ROUGHNESS, 1) - 0.5;
    let wobble = |salt: u32| noise(point, period, seed.wrapping_add(salt), CREASE_WOBBLE_CELLS) - 0.5;
    point
        + Vec2::new(bend(CREASE_WARP_ACROSS_SALT), bend(CREASE_WARP_DOWN_SALT)) * CREASE_WARP
        + Vec2::new(wobble(CREASE_WOBBLE_ACROSS_SALT), wobble(CREASE_WOBBLE_DOWN_SALT)) * CREASE_WOBBLE
}

/// One layer of gradient noise at `cells` per repeat, around mid grey
fn noise(point: Vec2, period: Option<u32>, seed: u32, cells: u32) -> f32 {
    layers(point, period, seed, 1, cells, 1.0, 1)
}

/// Skin pores at `point` (in repeats): a height, grainy mottled skin crossed by three bent networks of fine broken creases, with small round pores along the middle network's creases; `pores` the share of places along them holding one, `pore_size` their size, `creases` how deep the creases cut
pub(crate) fn skin_pores(point: Vec2, pores: f32, pore_size: f32, creases: f32, seed: u32, period: Option<u32>) -> f32 {
    let warped = crease_point(point, seed, period);

    let (mut crease, mut near_crease, mut shade) = (0.0, 0.0, 0.0);
    for (index, (cells, depth)) in CREASE_NETWORKS.into_iter().enumerate() {
        let network_seed = seed.wrapping_add(index as u32 * LAYER_SEED_STRIDE);
        let nearest = NearestTwo::at(warped * cells as f32, period.map(|repeats| repeats.saturating_mul(cells)), network_seed);
        let edge = (nearest.gap / CREASE_WIDTH).clamp(0.0, 1.0);
        crease += depth * (1.0 - edge) * (1.0 - edge);
        if index == PORE_NETWORK {
            near_crease = (1.0 - nearest.gap / PORE_CREASE_REACH).clamp(0.0, 1.0);
        }
        if index == SHADE_NETWORK {
            shade = (nearest.tone - 0.5) * (nearest.gap / CELL_SHADE_FADE).clamp(0.0, 1.0);
        }
    }

    let fine = grain(point, period, seed.wrapping_add(SKIN_GRAIN_SALT), SKIN_GRAIN_CELLS, SKIN_GRAIN_LAYERS);
    let unbroken = noise(point, period, seed.wrapping_add(CREASE_BREAK_SALT), CREASE_BREAK_CELLS);
    let mottling = layers(point, period, seed.wrapping_add(MOTTLING_SALT), MOTTLING_LAYERS, 1, MOTTLING_ROUGHNESS, 1);
    let crease = crease.min(DEEPEST_CREASES)
        * ((unbroken - CREASE_BREAK_BELOW) * CREASE_BREAK_HARDNESS).clamp(0.0, 1.0)
        * (CREASE_GRAIN_FLOOR + CREASE_GRAIN_REACH * fine);

    let sizes = BlobSizes { smallest: PORE_RADII.smallest * pore_size, largest: PORE_RADII.largest * pore_size, ..PORE_RADII };
    // Only a point near a crease can hold a pore, so the rest skips the search
    let pits = if near_crease > 0.0 {
        blobs(point, (PORE_CELLS, PORE_JITTER, period), seed.wrapping_add(PORES_SALT), pores, sizes, 0.0, |blob| {
            // A smooth bowl, deepest in its middle
            let t = blob.reach.clamp(0.0, 1.0);
            (1.0 - t * t).powi(2) * (SHALLOWEST_PORE + (1.0 - SHALLOWEST_PORE) * blob.tone)
        }) * near_crease
    } else {
        0.0
    };

    let height = SKIN_MIDDLE + SKIN_MOTTLING * (mottling - 0.5) + SKIN_GRAIN * (fine - 0.5) - SKIN_CREASE_DEPTH * creases * crease - SKIN_PORE_DEPTH * pits
        + CELL_SHADE * shade;
    height.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: usize = 256;
    const REPEATS: u32 = 2;
    const SEED: u32 = 3;

    /// The middle of texel `index` of a `SIDE` × `SIDE` grid over `REPEATS` repeats
    fn grid_point(index: usize) -> Vec2 {
        Vec2::new((index % SIDE) as f32 + 0.5, (index / SIDE) as f32 + 0.5) / SIDE as f32 * REPEATS as f32
    }

    /// Skin pores sampled on the grid
    fn skin(pores: f32, creases: f32) -> Vec<f32> {
        (0..SIDE * SIDE).map(|index| skin_pores(grid_point(index), pores, 1.0, creases, SEED, Some(REPEATS))).collect()
    }

    #[test]
    fn pores_sit_along_the_creases_not_between_them() {
        let (bare, pitted) = (skin(0.0, 0.0), skin(1.0, 0.0));
        let near_crease = |index: usize| {
            let point = grid_point(index);
            let cells = CREASE_NETWORKS[PORE_NETWORK].0;
            let network_seed = SEED.wrapping_add(PORE_NETWORK as u32 * LAYER_SEED_STRIDE);
            // Well inside the pores' reach, where a pore shows at half its depth or more
            NearestTwo::at(crease_point(point, SEED, Some(REPEATS)) * cells as f32, Some(REPEATS * cells), network_seed).gap < PORE_CREASE_REACH / 2.0
        };

        // How much the pores sink the skin on and off the middle network's creases
        let (mut on, mut on_count, mut off, mut off_count) = (0.0, 0, 0.0, 0);
        for (index, (before, after)) in bare.iter().zip(&pitted).enumerate() {
            if near_crease(index) {
                on += before - after;
                on_count += 1;
            } else {
                off += before - after;
                off_count += 1;
            }
        }
        let (on, off) = (on / on_count as f32, off / off_count as f32);
        // On the creases the pores sink the skin visibly; between them at most a third as much (the fading rim of the reach)
        assert!(on > 0.01, "pores sink the creases by {on}");
        assert!(off < on / 3.0, "pores sink the skin between creases by {off}, on them by {on}");
    }

    #[test]
    fn creases_darken_more_of_the_skin_with_more_creases_but_stay_lines() {
        let share_below = |values: &[f32], below: f32| values.iter().filter(|value| **value < below).count() as f32 / values.len() as f32;

        // How much more of the skin is dark (below 0.4, the darkest tail of the smooth skin around 0.5) than without creases
        let dark = 0.4;
        let smooth = share_below(&skin(0.0, 0.0), dark);
        let (half, full) = (share_below(&skin(0.0, 0.5), dark) - smooth, share_below(&skin(0.0, 1.0), dark) - smooth);
        assert!(0.0 < half && half < full, "creases 0.5 darken {half}, creases 1 darken {full}");

        // Creases are lines, not patches: even at full depth they darken well under half the skin
        assert!(full < 0.4, "creases darken {full} of the skin");
    }
}
