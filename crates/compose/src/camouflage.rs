//! Woodland camouflage: fields of tiling gradient noise, bent by a tiling warp and cut hard into blobs, so the look still tiles

use texturecraft_geom::glam::Vec2;

use crate::moss::layers;

/// The seed offsets of a warp's two waves, so they don't repeat the noise they bend
const WARP_ACROSS_SALT: u32 = 1001;
const WARP_DOWN_SALT: u32 = 2002;

/// How much each finer layer of a warp wave weighs against the one before
const WARP_ROUGHNESS: f32 = 0.5;

/// `point` pushed around by `amount` of two slow noise waves of `octaves` layers from `frequency` cells per repeat, so the bent look still tiles
fn warp(point: Vec2, period: Option<u32>, seed: u32, amount: f32, frequency: u32, octaves: u32) -> Vec2 {
    let wave = |salt: u32| layers(point, period, seed.wrapping_add(salt), octaves, frequency, WARP_ROUGHNESS, 1) - 0.5;
    point + Vec2::new(wave(WARP_ACROSS_SALT), wave(WARP_DOWN_SALT)) * amount
}

/// `point` moved into the first `period` repeats: the same place on the surface, at numbers small enough that a float still holds the finest noise far out (on a later UV tile)
fn within_one_period(point: Vec2, period: Option<u32>) -> Vec2 {
    period.map_or(point, |repeats| point.rem_euclid(Vec2::splat(repeats as f32)))
}

/// Woodland camouflage: three blob fields of warped noise from one cell per repeat, each cut hard into dark, mid and light blobs over the base
const CAMO_TONES: [f32; 4] = [0.337, 0.22, 0.369, 0.506];
const CAMO_LAYERS: u32 = 3;
const CAMO_ROUGHNESS: f32 = 0.45;
const CAMO_WARP_CELLS: u32 = 2;
const CAMO_WARP_LAYERS: u32 = 2;

/// Where each blob field is cut: mid grey plus `CAMO_CUT_SPREAD` of its offset, each later field cut higher so its tone covers less
const CAMO_CUT_OFFSETS: [f32; 3] = [0.59, 0.83, 0.97];
const CAMO_CUT_SPREAD: f32 = 0.0937;
const CAMO_COVERAGE_REACH: f32 = 1.6;

/// The seed offset between the blob fields
const CAMO_FIELD_SALT: u32 = 101;

/// Woodland camouflage at `point` (in repeats): `coverage` how much the blobs cover, `wobble` how much their edges wander
pub(crate) fn camouflage(point: Vec2, coverage: f32, wobble: f32, seed: u32, period: Option<u32>) -> f32 {
    let point = within_one_period(point, period);
    let bent = warp(point, period, seed, wobble, CAMO_WARP_CELLS, CAMO_WARP_LAYERS);
    let mut tone = CAMO_TONES[0];
    for (index, (offset, blob_tone)) in CAMO_CUT_OFFSETS.into_iter().zip(&CAMO_TONES[1..]).enumerate() {
        let field_seed = seed.wrapping_add(CAMO_FIELD_SALT.wrapping_mul(index as u32 + 1));
        let field = layers(bent, period, field_seed, CAMO_LAYERS, 1, CAMO_ROUGHNESS, 1);
        let cut = 0.5 + CAMO_CUT_SPREAD * (offset + CAMO_COVERAGE_REACH * (0.5 - coverage));
        if field - cut > 0.0 {
            tone = *blob_tone;
        }
    }
    tone
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `look` sampled on an odd grid over three repeats (off every noise lattice)
    fn grid(look: impl Fn(Vec2) -> f32) -> Vec<f32> {
        let side = 97;
        (0..side * side).map(|index| look(Vec2::new((index % side) as f32 + 0.5, (index / side) as f32 + 0.5) / side as f32 * 3.0)).collect()
    }

    #[test]
    fn camouflage_coverage_spreads_the_blobs_over_the_base() {
        let base = |coverage: f32| {
            let camo = grid(|point| camouflage(point, coverage, 0.3, 7, Some(3)));
            camo.iter().filter(|tone| (**tone - CAMO_TONES[0]).abs() < 1e-6).count() as f32 / camo.len() as f32
        };
        assert!(base(0.2) > base(0.8) + 0.1, "base share at coverage 0.2 {}, at 0.8 {}", base(0.2), base(0.8));
    }
}
