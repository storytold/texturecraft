//! Hammered: shallow round dents of their own size and depth around the points of a jittered lattice, the surface at each point as low as the deepest dent there, so dents meet in low crisp ridges without a step

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::pattern_look::{lattice_cell, wrapped_feature, wrapped_run};

/// Dents across one repeat: at Hammered's default scale of two repeats, 110 small hammer blows across the pattern
pub(crate) const DENTS: u32 = 55;

/// How far a dent's point strays from the middle of its lattice cell, as a share of the cell
const JITTER: f32 = 0.6;

/// A dent's radius, in cells, and how much each dent's own size differs from it (a dent spans 0.95 to 1.05 radii)
const RADIUS: f32 = 1.0;
const SMALLEST: f32 = 0.95;
const SIZE_SPREAD: f32 = 0.1;

/// The undented surface's tone and how far the deepest dent at Depth 1 takes it down
const SURFACE: f32 = 0.85;
const DEEPEST: f32 = 1.2;

/// How much a slow two-layer wave (one and two waves per dent) moves the tone, so the metal isn't perfectly even
const WAVINESS: f32 = 0.08;
const WAVE_LAYERS: u32 = 2;
const WAVE_SALT: u32 = 9;

/// The wave's first layer's weight, and each layer's weight against the one before
const WAVE_FIRST_WEIGHT: f32 = 0.5;
const WAVE_LAYER_WEIGHT: f32 = 0.5;

/// The seed step between the wave's layers, so their lattices don't line up
const LAYER_SEED_STRIDE: u32 = 31;

/// Hammered at `point` (in repeats) with dents `depth` deep, `roundness` round and `variation` different in depth, meeting itself every `period` repeats when given
pub(crate) fn value(point: Vec2, depth: f32, roundness: f32, variation: f32, seed: u32, period: Option<u32>) -> f32 {
    let lattice_period = period.map(|repeats| repeats.saturating_mul(DENTS));
    let point = point * DENTS as f32;
    let ((ix, fx), (iy, fy)) = (lattice_cell(point.x), lattice_cell(point.y));
    let (columns, rows) = (wrapped_run::<3>(ix.wrapping_sub(1), lattice_period), wrapped_run::<3>(iy.wrapping_sub(1), lattice_period));

    // The deepest dent of the nine around: a max of continuous dents is continuous, so ridges have no step
    let mut deepest: f32 = 0.0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let [jitter_x, jitter_y, depth_random] = wrapped_feature([columns[(dx + 1) as usize], rows[(dy + 1) as usize]], seed, 0);
            let offset_x = dx as f32 + 0.5 + (jitter_x - 0.5) * JITTER - fx;
            let offset_y = dy as f32 + 0.5 + (jitter_y - 0.5) * JITTER - fy;

            // A dent's size follows its across jitter
            let reach = (offset_x * offset_x + offset_y * offset_y).sqrt() / (RADIUS * (SMALLEST + SIZE_SPREAD * jitter_x));

            // A round dish (1 - reach²) blended toward a cone (1 - reach)
            let profile = roundness * (1.0 - reach * reach) + (1.0 - roundness) * (1.0 - reach);
            deepest = deepest.max(profile.max(0.0) * (1.0 - variation * depth_random));
        }
    }

    (SURFACE - DEEPEST * depth * deepest + WAVINESS * (wave(point, seed, lattice_period) - 0.5)).clamp(0.0, 1.0)
}

/// The slow wave: two layers of tiling gradient noise, one and two waves per dent
fn wave(point: Vec2, seed: u32, period: Option<u32>) -> f32 {
    let (mut sum, mut amplitude, mut total) = (0.0, WAVE_FIRST_WEIGHT, 0.0);
    for layer in 0..WAVE_LAYERS {
        let frequency = 1u32 << layer;
        let layer_period = period.map(|cells| cells.saturating_mul(frequency));
        let at = [point.x * frequency as f32, point.y * frequency as f32];
        sum +=
            amplitude * noise::tiled_gradient_by_axis(at, [layer_period, layer_period], seed.wrapping_add(WAVE_SALT).wrapping_add(layer * LAYER_SEED_STRIDE));
        total += amplitude;
        amplitude *= WAVE_LAYER_WEIGHT;
    }

    sum / total
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mean squared tone change between neighbouring points a tenth of a dent apart: how hard the surface lights
    fn relief(depth: f32) -> f32 {
        let (side, step) = (48, 0.1 / DENTS as f32);
        let mut sum = 0.0;
        for index in 0..side * side {
            let point = Vec2::new((index % side) as f32 + 0.37, (index / side) as f32 + 0.61) / side as f32;
            let here = value(point, depth, 0.8, 0.2, 3, Some(1));
            sum += (value(point + Vec2::new(step, 0.0), depth, 0.8, 0.2, 3, Some(1)) - here).powi(2);
        }
        sum / (side * side) as f32
    }

    #[test]
    fn deeper_dents_light_harder_and_the_rest_is_a_gentle_wave() {
        assert!(relief(1.0) > 10.0 * relief(0.0), "{} vs {}", relief(1.0), relief(0.0));
    }

    #[test]
    fn dents_meet_without_a_step() {
        // Along a line through many dents, no neighbouring samples a hundredth of a dent apart jump more than the dent slope allows
        let step = 0.01 / DENTS as f32;
        let mut previous = value(Vec2::new(0.0, 0.3), 1.0, 0.8, 0.2, 3, Some(1));
        for index in 1..4000 {
            let here = value(Vec2::new(index as f32 * step, 0.3), 1.0, 0.8, 0.2, 3, Some(1));
            assert!((here - previous).abs() < 0.05, "a step of {} at {index}", (here - previous).abs());
            previous = here;
        }
    }
}
