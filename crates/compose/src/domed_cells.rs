//! Domed cells: a jittered lattice of cells, each a dome brightest in its middle with a brightness of its own, in layers each twice as fine as the last

use texturecraft_core::PatternLook;
use texturecraft_geom::glam::Vec2;

use crate::pattern_look::{lattice_cell, wrapped_feature, wrapped_run};

/// A dome's radius, in cells: about a cell, so neighbouring domes meet halfway down and only the corners where three meet reach the floor
const RADIUS: f32 = 0.95;

/// The tip's rounding at roundness 0 and 1, in cells: a small rounding keeps a cone's tip from drawing a point, a large one turns the cone into a bowl-shaped dome
const SHARPEST_TIP: f32 = 0.02;
const ROUNDEST_TIP: f32 = 1.0;

/// How far a cell's point strays from the cell's middle, 0 (a grid) to 1 (anywhere in the cell)
const JITTER: f32 = 0.9;

/// The seed step between layers, so their lattices don't line up
const LAYER_SEED_STRIDE: u32 = 31;

/// Each layer's weight against the one before
const LAYER_WEIGHT: f32 = 0.5;

/// Domed cells at `point` (in cells: one per repeat), meeting themselves every `period` cells when given
pub(crate) fn value(point: Vec2, detail: u32, roundness: f32, variation: f32, seed: u32, period: Option<u32>) -> f32 {
    let detail = detail.clamp(*PatternLook::DOMED_CELLS_DETAIL.start(), *PatternLook::DOMED_CELLS_DETAIL.end());

    let (mut sum, mut amplitude, mut total) = (0.0, 1.0, 0.0);
    for layer in 0..detail {
        let frequency = 1u32 << layer;
        let layer_period = period.map(|cells| cells.saturating_mul(frequency));
        sum += amplitude * dome(point * frequency as f32, roundness, variation, seed.wrapping_add(layer * LAYER_SEED_STRIDE), layer_period);
        total += amplitude;
        amplitude *= LAYER_WEIGHT;
    }

    (sum / total).clamp(0.0, 1.0)
}

/// One layer: every nearby cell's dome, the highest one drawn, so neighbouring domes meet in a crease without a step in height or tone
fn dome(point: Vec2, roundness: f32, variation: f32, seed: u32, period: Option<u32>) -> f32 {
    let ((ix, fx), (iy, fy)) = (lattice_cell(point.x), lattice_cell(point.y));
    let (columns, rows) = (wrapped_run::<3>(ix.wrapping_sub(1), period), wrapped_run::<3>(iy.wrapping_sub(1), period));

    // A cone with a rounded tip, sqrt(d² + tip²) - tip: straight sides, so no rim lights as a bevel
    let tip = SHARPEST_TIP + (ROUNDEST_TIP - SHARPEST_TIP) * roundness * roundness;
    let drop = (RADIUS * RADIUS + tip * tip).sqrt() - tip;
    let mut height: f32 = 0.0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let [jitter_x, jitter_y, height_random] = wrapped_feature([columns[(dx + 1) as usize], rows[(dy + 1) as usize]], seed, 0);
            let offset_x = dx as f32 + 0.5 + (jitter_x - 0.5) * JITTER - fx;
            let offset_y = dy as f32 + 0.5 + (jitter_y - 0.5) * JITTER - fy;
            let fall = (offset_x * offset_x + offset_y * offset_y + tip * tip).sqrt() - tip;
            height = height.max((1.0 - fall / drop).max(0.0) * (1.0 - variation * height_random));
        }
    }

    height
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbouring_domes_blend_without_a_step_where_they_meet() {
        // Along a line crossing many cells, with the most brightness variation: a step between two cells' tones would jump far more than the slope between two near samples
        let steps = 4000;
        let samples: Vec<f32> =
            (0..=steps).map(|i| value(Vec2::new(0.13, 0.37) + Vec2::new(1.0, 0.61) * (i as f32 * 6.0 / steps as f32), 1, 0.3, 1.0, 9, Some(8))).collect();
        let largest = samples.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
        assert!(largest < 0.02, "largest jump between near samples {largest}");
    }

    #[test]
    fn a_domes_sides_fall_at_an_even_slope_so_no_rim_lights_as_a_bevel() {
        // From each cell's point outward: the fall over the outer stretch is no steeper than over the inner one past the rounded tip (a flat top with a steep rim falls far faster further out)
        let (seed, period) = (9, Some(8));
        let fall = |from: Vec2, direction: Vec2, near: f32, far: f32| {
            value(from + direction * near, 1, 0.37, 0.0, seed, period) - value(from + direction * far, 1, 0.37, 0.0, seed, period)
        };
        let mut ratios: Vec<f32> = (0..64)
            .flat_map(|index| {
                let cell = [index % 8, index / 8];
                let [a, b, _] = wrapped_feature(cell, seed, 0);
                let point = Vec2::new(cell[0] as f32 + 0.5 + (a - 0.5) * JITTER, cell[1] as f32 + 0.5 + (b - 0.5) * JITTER);
                [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y].map(|direction| fall(point, direction, 0.3, 0.4) / fall(point, direction, 0.15, 0.25).max(1e-6))
            })
            .collect();
        ratios.sort_by(f32::total_cmp);
        let median = ratios[ratios.len() / 2];
        assert!(median < 1.4, "outer fall against inner fall {median}");
    }
}
