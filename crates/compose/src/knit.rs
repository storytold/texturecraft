//! Knit stitches: columns of V-shaped stitches whose rounded, twisted yarn legs interlock half a row, each stitch its own tone, under a haze of fine wool fibres

use std::f32::consts::PI;

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::pattern_look::{lattice_cell, lattice_feature};
use crate::tile_looks::times;

/// Stitch rows per column width: a stitch is half as tall as it is wide
const ROWS_PER_COLUMN: f32 = 2.0;

/// A leg's height: what is left at its edges, and how far its middle rises above that
const LEG_EDGE: f32 = 0.3;
const LEG_RISE: f32 = 0.7;

/// How far a leg runs along before it dips under the next row (of its half column), where its rise starts, and how sharp the rise is
const LEG_REACH: f32 = 0.92;
const LEG_START: f32 = 0.04;
const LEG_SHARPNESS: f32 = 0.45;

/// The ply twist: how deep its grooves are, and how many run along and across a leg
const TWIST: f32 = 0.12;
const TWIST_ALONG: f32 = 3.0;
const TWIST_ACROSS: f32 = 2.5;

/// A stitch's tone: the lowest share of its height and how far its random tone adds to it
const STITCH_TONE_BASE: f32 = 0.85;
const STITCH_TONE_SPREAD: f32 = 0.3;

/// The brightness: the middle tone, how far the stitches' height moves it, the height that maps to the middle, and how much of that full fuzz takes away
const TONE: f32 = 0.33;
const CONTRAST: f32 = 0.7;
const MIDDLE_HEIGHT: f32 = 0.55;
const FUZZ_FLATTENS: f32 = 0.35;

/// The fibres: how bright they are, the soft fluff under them, and how bright a fibre along a leg is next to a free hair
const FIBRE_BRIGHTNESS: f32 = 0.4;
const FLUFF: f32 = 0.06;
const LEG_FIBRE: f32 = 0.8;

/// How thin the fibres are (the share of a noise's crossing that stays dark: a leg fibre, a free hair), where a hair starts to show and how fast it fades in
const LEG_FIBRE_THINNESS: f32 = 0.8;
const HAIR_THINNESS: f32 = 0.9;
const HAIR_SHOWS_FROM: f32 = 0.45;
const HAIR_FADE: f32 = 6.0;

/// Noise lattice cells per stitch column: leg fibres across and along a leg, free hairs, where hairs show, the fluff
const LEG_FIBRE_CELLS: [u32; 2] = [2, 5];
const HAIR_CELLS: u32 = 3;
const HAIR_MASK_CELLS: u32 = 4;
const FLUFF_CELLS: u32 = 3;

/// How far Wander 1 bends the stitch lattice, in lattice units: sideways, and up or down
const WANDER_ACROSS: f32 = 2.0;
const WANDER_DOWN: f32 = 0.6;

/// The weight of the second, twice as fine sway across against the first
const WANDER_FINER_WEIGHT: f32 = 0.5;

/// The bends' noise cell size, in lattice units across and down: columns sway over about five columns and eight stitch rows
const WANDER_CELL: [u32; 2] = [5, 16];

/// How much Wander 1 varies each stitch's leg thickness and tone
const WANDER_THICKNESS: f32 = 0.35;
const WANDER_TONE: f32 = 0.25;

/// A leg's thickness: the share of a row it fills is one over this
const LEG_THICKNESS: f32 = 2.0;

/// Seed offsets of the bends: the sideways sway, its finer octave, the up and down sway
const WANDER_SALTS: [u32; 3] = [401, 409, 419];

/// Seed offsets: the leg fibres, the free hairs, where hairs show, the fluff
const LEG_FIBRE_SALT: u32 = 101;
const HAIR_SALT: u32 = 131;
const HAIR_MASK_SALT: u32 = 211;
const FLUFF_SALT: u32 = 7;

/// Knit stitches at `point` (in stitch columns), repeating every `period` columns: legs diving `slant` rows across a half column, fibres as strong as `fuzz` (0 smooth jersey, 1 wool), columns swaying as far as `wander` (0 straight)
pub(crate) fn knit(point: Vec2, fuzz: f32, slant: f32, wander: f32, seed: u32, period: Option<u32>) -> f32 {
    let stitches = point + bend(point, wander, seed, period);
    let (column, x) = lattice_cell(stitches.x);
    let left = 0.5 - x > 0.0;

    // 0 at the column's edge, 1 where its two legs meet in the middle
    let inward = (if left { x } else { 1.0 - x }) * 2.0;

    // The right half's legs sit half a row below the left half's, so the two interlock
    let rows = stitches.y * ROWS_PER_COLUMN - inward * slant + if left { 0.0 } else { 0.5 };
    let (leg, into) = lattice_cell(rows);
    let off_middle = into - 0.5;

    let half_column = column.wrapping_mul(2).wrapping_add(i32::from(!left));
    let [tone, thickness, tone_jitter] = lattice_feature([half_column, leg], seed, [times(period, 2), times(period, ROWS_PER_COLUMN as u32)], 0);
    let thickness = LEG_THICKNESS * (1.0 + wander * WANDER_THICKNESS * (thickness - 0.5));
    let across = LEG_EDGE + LEG_RISE * (1.0 - (off_middle * thickness).powi(2)).clamp(0.0, 1.0).sqrt();
    let along = ((inward * LEG_REACH + LEG_START).clamp(0.0, 1.0) * PI).sin().powf(LEG_SHARPNESS);
    let ply = 1.0 - TWIST * (0.5 + 0.5 * (2.0 * PI * (inward * TWIST_ALONG + off_middle * TWIST_ACROSS)).cos());
    let height = across * along * ply * (STITCH_TONE_BASE + STITCH_TONE_SPREAD * tone) * (1.0 + wander * WANDER_TONE * (tone_jitter - 0.5));

    let field = |position: [f32; 2], cells: [u32; 2], salt: u32| {
        noise::tiled_gradient_by_axis(position, [times(period, cells[0]), times(period, cells[1])], seed.wrapping_add(salt))
    };
    let leg_fibres = field(
        [stitches.x * LEG_FIBRE_CELLS[0] as f32, rows * LEG_FIBRE_CELLS[1] as f32],
        [LEG_FIBRE_CELLS[0], LEG_FIBRE_CELLS[1] * ROWS_PER_COLUMN as u32],
        LEG_FIBRE_SALT,
    );
    let streak = ridge(leg_fibres, LEG_FIBRE_THINNESS) * across;
    let hairs = field((point * HAIR_CELLS as f32).into(), [HAIR_CELLS; 2], HAIR_SALT);
    let hair = ridge(hairs, HAIR_THINNESS);
    let shows = field((point * HAIR_MASK_CELLS as f32).into(), [HAIR_MASK_CELLS; 2], HAIR_MASK_SALT);
    let fibre = (LEG_FIBRE * streak).max(hair * ((shows - HAIR_SHOWS_FROM) * HAIR_FADE).clamp(0.0, 1.0));
    let fluff = field((point * FLUFF_CELLS as f32).into(), [FLUFF_CELLS; 2], FLUFF_SALT);

    let value = TONE + CONTRAST * (height - MIDDLE_HEIGHT) * (1.0 - FUZZ_FLATTENS * fuzz) + fuzz * (FIBRE_BRIGHTNESS * fibre + FLUFF * (fluff - 0.5));
    value.clamp(0.0, 1.0)
}

/// How far the stitch lattice is bent at `point`: smooth noise that repeats with `period`, two octaves sideways and one up and down, 0 when `wander` is 0
fn bend(point: Vec2, wander: f32, seed: u32, period: Option<u32>) -> Vec2 {
    if wander == 0.0 {
        return Vec2::ZERO;
    }

    // Whole noise cells per repeat (the nearest count, halves rounded up, in whole numbers so the GPU counts the same), so the bend repeats with the stitches
    let cells = |size: u32| period.map(|period| (period.saturating_mul(2).saturating_add(size) / (2 * size)).max(1));
    let across_cells = cells(WANDER_CELL[0]);
    let down_cells = cells(WANDER_CELL[1]);
    let frequency = |cells: Option<u32>, size: u32| match (cells, period) {
        (Some(cells), Some(period)) => cells as f32 / period as f32,
        _ => 1.0 / size as f32,
    };
    let at = point * Vec2::new(frequency(across_cells, WANDER_CELL[0]), frequency(down_cells, WANDER_CELL[1]));
    let sway = |octave: u32, salt: u32| {
        noise::tiled_gradient_by_axis((at * octave as f32).into(), [times(across_cells, octave), times(down_cells, octave)], seed.wrapping_add(salt)) - 0.5
    };
    Vec2::new(
        wander * WANDER_ACROSS * (sway(1, WANDER_SALTS[0]) + WANDER_FINER_WEIGHT * sway(2, WANDER_SALTS[1])),
        wander * WANDER_DOWN * sway(1, WANDER_SALTS[2]),
    )
}

/// A thin bright line where noise `value` (0..1) crosses its middle: 0 until `thinness` of the way to the crossing, 1 on it
fn ridge(value: f32, thinness: f32) -> f32 {
    let closeness = 1.0 - (value * 2.0 - 1.0).abs();
    ((closeness - thinness) / (1.0 - thinness)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knit_tiles_with_its_repeat() {
        for period in [8, 64] {
            for index in 0..400 {
                let point = Vec2::new((index as f32 * 0.137).fract(), (index as f32 * 0.071).fract()) * period as f32;
                let next = point + Vec2::new(period as f32, -(period as f32));
                let value = |p: Vec2| knit(p, 0.8, 1.1, 0.5, 5, Some(period));

                assert!((value(point) - value(next)).abs() < 2e-3, "at {point} period {period}");
            }
        }
    }

    #[test]
    fn fuzz_adds_fine_fibres() {
        // Fibres change faster than the stitches: neighbouring samples a twentieth of a column apart differ more with fuzz
        const STEP: f32 = 0.05;
        let roughness = |fuzz: f32| -> f32 {
            (0..2000)
                .map(|index| {
                    let point = Vec2::new((index as f32 * 0.6180).fract(), (index as f32 * 0.4142).fract()) * 64.0;
                    (knit(point + Vec2::X * STEP, fuzz, 1.1, 0.5, 3, Some(64)) - knit(point, fuzz, 1.1, 0.5, 3, Some(64))).abs()
                })
                .sum()
        };

        assert!(roughness(1.0) > roughness(0.0) * 1.2, "{} {}", roughness(1.0), roughness(0.0));
    }

    #[test]
    fn stitches_repeat_one_column_across_and_half_a_column_down() {
        // Without fibres or wander, a stitch looks like its neighbours one column across and one row down more than half a stitch away
        let difference = |shift: Vec2| -> f32 {
            (0..3000)
                .map(|index| {
                    let point = Vec2::new((index as f32 * 0.6180).fract(), (index as f32 * 0.4142).fract()) * 64.0;
                    (knit(point + shift, 0.0, 1.1, 0.0, 3, Some(64)) - knit(point, 0.0, 1.1, 0.0, 3, Some(64))).abs()
                })
                .sum()
        };

        assert!(difference(Vec2::X) < difference(Vec2::X * 0.5) * 0.7);
        assert!(difference(Vec2::Y * 0.5) < difference(Vec2::Y * 0.25) * 0.7);
    }

    #[test]
    fn wander_sways_the_columns() {
        // Straight columns line up with themselves eight columns further down; swaying ones drift off by then
        let difference = |wander: f32| -> f32 {
            (0..3000)
                .map(|index| {
                    let point = Vec2::new((index as f32 * 0.6180).fract(), (index as f32 * 0.4142).fract()) * 64.0;
                    (knit(point + Vec2::Y * 8.0, 0.0, 1.1, wander, 3, Some(64)) - knit(point, 0.0, 1.1, wander, 3, Some(64))).abs()
                })
                .sum()
        };

        assert!(difference(0.5) > difference(0.0) * 1.5, "{} {}", difference(0.5), difference(0.0));
    }
}
