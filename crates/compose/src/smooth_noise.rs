//! Smooth noise and Ridged noise: layers of tiling gradient noise, each twice as fine as the last (Smooth noise's squashed down a whole number of times more), so they still tile

use texturecraft_core::PatternLook;
use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

/// Each layer's weight against the one before
const ROUGHNESS: f32 = 0.5;

/// How far the summed noise spreads around mid grey, set at the default 24 noise cells across
const GAIN: f32 = 1.3;

/// The most a layer is squashed: past it, a layer's streaks are finer than a texel at any useful scale
const MOST_SQUASHED: u32 = 128;

/// The seed step between layers, so their lattices don't line up
const LAYER_SEED_STRIDE: u32 = 31;

/// Smooth noise at `point` (in noise cells: one per repeat) with `detail` layers, each squashed `stretch` times more than the last (coarse blots, fine streaks), meeting itself every `period` cells when given
pub(crate) fn value(point: Vec2, detail: u32, stretch: u32, seed: u32, period: Option<u32>) -> f32 {
    let counts = PatternLook::SMOOTH_NOISE_COUNTS;
    let (detail, stretch) = (detail.clamp(*counts.start(), *counts.end()), stretch.clamp(*counts.start(), *counts.end()));

    let (mut sum, mut amplitude, mut total, mut squash) = (0.0, 1.0, 0.0, 1);
    for layer in 0..detail {
        squash = (squash * stretch).min(MOST_SQUASHED);
        let across = 1u32 << layer;
        let down = across * squash;
        let periods = [period.map(|cells| cells.saturating_mul(across)), period.map(|cells| cells.saturating_mul(down))];
        let at = [point.x * across as f32, point.y * down as f32];
        sum += amplitude * (noise::tiled_gradient_by_axis(at, periods, seed.wrapping_add(layer * LAYER_SEED_STRIDE)) - 0.5);
        total += amplitude;
        amplitude *= ROUGHNESS;
    }

    (sum / total * GAIN + 0.5).clamp(0.0, 1.0)
}

/// How far from mid grey a ridged layer's noise is folded to full height: the creases are where the noise crosses mid grey
const RIDGE_FOLD: f32 = 3.2;

/// The summed folds' tone that lands on mid grey, and how far the tone spreads around it
const RIDGE_MIDDLE: f32 = 0.6;
const RIDGE_GAIN: f32 = 0.8;

/// The fold's power at Sharpness 0 and how much Sharpness 1 takes off it: a lower power lifts the bulges and leaves the creases thin
const RIDGE_SOFTEST_POWER: f32 = 1.0;
const RIDGE_POWER_RANGE: f32 = 0.8;

/// Ridged noise at `point` (in noise cells: one per repeat) with `detail` layers, each twice as fine as the last, folded into creases `sharpness` thin, meeting itself every `period` cells when given
pub(crate) fn ridged_value(point: Vec2, detail: u32, sharpness: f32, seed: u32, period: Option<u32>) -> f32 {
    let counts = PatternLook::SMOOTH_NOISE_COUNTS;
    let detail = detail.clamp(*counts.start(), *counts.end());
    let power = RIDGE_SOFTEST_POWER - RIDGE_POWER_RANGE * sharpness.clamp(0.0, 1.0);

    let (mut sum, mut amplitude, mut total) = (0.0, 1.0, 0.0);
    for layer in 0..detail {
        let frequency = 1u32 << layer;
        let layer_period = period.map(|cells| cells.saturating_mul(frequency));
        let at = [point.x * frequency as f32, point.y * frequency as f32];
        let noise = noise::tiled_gradient_by_axis(at, [layer_period, layer_period], seed.wrapping_add(layer * LAYER_SEED_STRIDE));
        let fold = ((noise - 0.5).abs() * RIDGE_FOLD).clamp(0.0, 1.0);
        sum += amplitude * if fold > 0.0 { fold.powf(power) } else { 0.0 };
        total += amplitude;
        amplitude *= ROUGHNESS;
    }

    ((sum / total - RIDGE_MIDDLE) * RIDGE_GAIN + 0.5).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much faster the noise changes down than across: the mean change over a small step down divided by the mean change over the same step across
    fn streakiness(detail: u32, stretch: u32) -> f32 {
        let (step, side) = (1e-3, 64);
        let (mut down, mut across) = (0.0, 0.0);
        for y in 0..side {
            for x in 0..side {
                let point = Vec2::new(x as f32 + 0.31, y as f32 + 0.17) / side as f32 * 4.0;
                let here = value(point, detail, stretch, 5, Some(4));
                down += (value(point + Vec2::new(0.0, step), detail, stretch, 5, Some(4)) - here).abs();
                across += (value(point + Vec2::new(step, 0.0), detail, stretch, 5, Some(4)) - here).abs();
            }
        }
        down / across
    }

    #[test]
    fn stretch_draws_the_finer_layers_in_longer_streaks() {
        // The coarse layer stays a blot; each finer layer is squashed more, so more layers streak harder
        assert!(streakiness(4, 3) > 2.0 * streakiness(1, 3), "{} vs {}", streakiness(4, 3), streakiness(1, 3));
    }

    /// The mean tone and the share of points darker than a quarter, at `sharpness`
    fn tone_and_creases(sharpness: f32) -> (f32, f32) {
        let side = 96;
        let values: Vec<f32> = (0..side * side)
            .map(|index| {
                let point = Vec2::new((index % side) as f32 + 0.5, (index / side) as f32 + 0.5) / side as f32 * 3.0;
                ridged_value(point, 4, sharpness, 5, Some(3))
            })
            .collect();
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        (mean, values.iter().filter(|value| **value < 0.25).count() as f32 / values.len() as f32)
    }

    #[test]
    fn ridged_noise_draws_thin_dark_creases_that_sharpness_thins() {
        // At the default Sharpness the darkest tones are a thin minority (the creases), not dark blots
        let (default_mean, creases) = tone_and_creases(0.5);
        assert!((0.02..0.3).contains(&creases), "creases {creases}");

        // Higher Sharpness lifts the bulges and leaves the creases thinner
        let ((soft_mean, soft_creases), (sharp_mean, sharp_creases)) = (tone_and_creases(0.0), tone_and_creases(1.0));
        assert!(sharp_mean > default_mean + 0.1 && default_mean > soft_mean + 0.05, "{soft_mean} {default_mean} {sharp_mean}");
        assert!(sharp_creases < creases && creases < soft_creases, "{soft_creases} {creases} {sharp_creases}");
    }
}
