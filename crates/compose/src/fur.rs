//! Fur: short tapered strands, each rooted in a cell of a lattice laid along a flow and never longer than a cell, so a point searches its own and the neighbouring cells only

use std::f32::consts::{PI, TAU};

use texturecraft_core::FurFlow;
use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::pattern_look::{lattice_cell, wrapped_feature, wrapped_run};

// The strands' drawing values: dense, fine strands, the brightest one showing where they cross, so the coat reads as fur rather than loose hairs

/// Strand cells per repeat, across and down
const CELLS: [u32; 2] = [30, 2];
/// Strands rooted in each cell
const STRANDS_PER_CELL: u32 = 6;
/// A strand's longest length, in cells down
const LENGTH: f32 = 0.95;
/// The shortest strand's share of the longest, and the rest up to the longest
const SHORTEST: f32 = 0.6;
const LENGTH_SPREAD: f32 = 0.4;
/// A strand's half-width at its root, in cells across
const HALF_WIDTH: f32 = 0.16;
/// How much a strand narrows towards its tip
const TAPER: f32 = 0.8;
/// How far a strand leans, in cells across per cell down, at the most
const SLANT: f32 = 1.6;
/// How much a strand curls, in cells across at its tip
const CURL: f32 = 0.6;
/// The strands' brightness, and the tone between them
const BRIGHTNESS: f32 = 1.0;
const FLOOR: f32 = 0.1;
/// How quickly a strand fades in at its root and out at its tip
const FADE_POWER: f32 = 0.35;

/// How far each flow bends the lattice, in repeats at waviness 1, and its waves per repeat
const STRAIGHT_REACH: f32 = 0.05;
const STRAIGHT_WAVES: u32 = 3;
const FLOWING_REACH: f32 = 0.6;
const FLOWING_WAVES: [u32; 2] = [1, 2];
/// Partings per repeat, and the most a parting fans the strands (more folds them back over themselves)
const PARTINGS: f32 = 2.0;
const MOST_PARTED: f32 = 0.95;

/// The step of the bend's slope, in repeats, and the narrowest a squeezed strand gets against its width
const SLOPE_STEP: f32 = 1e-3;
const NARROWEST: f32 = 0.05;

const WARP_SALT: u32 = 0x5F;
const SLANT_SALT: u32 = 0x3A;

/// Fur at `point` (in repeats) flowing `flow` bent up to `waviness`, meeting itself every `period` repeats when given
pub(crate) fn value(point: Vec2, flow: FurFlow, waviness: f32, seed: u32, period: Option<u32>) -> f32 {
    let bend = warp(point, flow, waviness, seed, period);

    // Strands keep their width where the bend squeezes or spreads the lattice
    let ahead = warp(Vec2::new(point.x + SLOPE_STEP, point.y), flow, waviness, seed, period);
    let squeeze = ((point.x + SLOPE_STEP + ahead - point.x - bend) / SLOPE_STEP).max(NARROWEST);

    let ((ix, fx), (iy, fy)) = (lattice_cell((point.x + bend) * CELLS[0] as f32), lattice_cell(point.y * CELLS[1] as f32));
    let periods = CELLS.map(|cells| period.map(|repeats| repeats.saturating_mul(cells)));
    let (columns, rows) = (wrapped_run::<3>(ix.wrapping_sub(1), periods[0]), wrapped_run::<2>(iy.wrapping_sub(1), periods[1]));

    let mut tone = FLOOR;
    for dy in [0, -1] {
        for dx in [-1, 0, 1] {
            let cell = [columns[(dx + 1) as usize], rows[(dy + 1) as usize]];
            for strand in 1..=STRANDS_PER_CELL {
                let [root, start, own] = wrapped_feature(cell, seed, strand);
                let along = (fy - dy as f32 - start) / (LENGTH * (SHORTEST + LENGTH_SPREAD * own));
                if !(0.0..=1.0).contains(&along) {
                    continue;
                }

                // A strand that doesn't reach the point needs no lean
                let lean = (wrapped_feature(cell, seed ^ SLANT_SALT, strand)[0] - 0.5) * SLANT;
                let from_strand = (dx as f32 + root - fx) + (lean * along + (own - 0.5) * CURL * along * along);
                let half_width = HALF_WIDTH * squeeze * (1.0 - TAPER * along);
                let profile = (1.0 - from_strand.abs() / half_width).clamp(0.0, 1.0) * (0.5 + 0.5 * own) * BRIGHTNESS;
                tone = tone.max(profile * (along * PI).sin().max(0.0).powf(FADE_POWER));
            }
        }
    }

    tone.clamp(0.0, 1.0)
}

/// How far across (in repeats) `flow` bends the lattice at `point`
fn warp(point: Vec2, flow: FurFlow, waviness: f32, seed: u32, period: Option<u32>) -> f32 {
    match flow {
        FurFlow::Straight => {
            let waves = STRAIGHT_WAVES as f32;
            let periods = [period.map(|repeats| repeats.saturating_mul(STRAIGHT_WAVES)); 2];
            waviness * STRAIGHT_REACH * (noise::tiled_gradient_by_axis([point.x * waves, point.y * waves], periods, seed ^ WARP_SALT) - 0.5)
        }
        FurFlow::Flowing => {
            let periods = FLOWING_WAVES.map(|waves| period.map(|repeats| repeats.saturating_mul(waves)));
            let at = [point.x * FLOWING_WAVES[0] as f32, point.y * FLOWING_WAVES[1] as f32];
            waviness * FLOWING_REACH * (noise::tiled_gradient_by_axis(at, periods, seed ^ WARP_SALT) - 0.5)
        }
        // Strands fan out from the partings, most at the top of each repeat
        FurFlow::Parted => {
            let fan = 0.5 - 0.5 * (TAU * point.y).cos();
            waviness.min(MOST_PARTED) * fan * (TAU * PARTINGS * point.x).sin() / (TAU * PARTINGS)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The separate strands a row across one repeat at `y` passes through
    fn strands_crossed(y: f32, seed: u32) -> usize {
        let side = 2048;
        let lit: Vec<bool> =
            (0..side).map(|x| value(Vec2::new((x as f32 + 0.5) / side as f32, y), FurFlow::Straight, 0.35, seed, Some(1)) > FLOOR + 0.1).collect();
        lit.windows(2).filter(|pair| pair[1] && !pair[0]).count()
    }

    #[test]
    fn fur_is_a_dense_coat_of_fine_strands() {
        // A fur coat packs many thin strands side by side; a sparse look of a few long, wide strands passes far fewer
        for (y, seed) in [(0.13, 1), (0.41, 7), (0.77, 99)] {
            assert!(strands_crossed(y, seed) > 60, "{} strands at y {y}, seed {seed}", strands_crossed(y, seed));
        }
    }
}
