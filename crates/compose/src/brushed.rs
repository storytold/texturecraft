//! Brushed: rows with hard edges across the brushing, each a smooth streak along it through random tones at evenly spaced knots, the knots shifted by each row's own random share of a knot

use texturecraft_geom::glam::Vec2;

use crate::pattern_look::{lattice_cell, lattice_feature};

/// The most knots along a repeat (the shortest streak is [`texturecraft_core::PatternLook::SHORTEST_STREAK`] of it)
const MOST_KNOTS: f32 = 1.0 / texturecraft_core::PatternLook::SHORTEST_STREAK;

/// Salt of each row's shift along the brushing
const SHIFT_SALT: u32 = 0x3A;

/// The settings of Brushed's look (see [`texturecraft_core::PatternLook::Brushed`])
pub(crate) struct Brushed {
    pub length: f32,
    pub rows: u32,
    pub vertical: bool,
}

impl Brushed {
    /// Brushed at `point` (in repeats), meeting itself every `period` repeats when given
    pub(crate) fn value(&self, point: Vec2, seed: u32, period: Option<u32>) -> f32 {
        let point = if self.vertical { Vec2::new(point.y, point.x) } else { point };
        let rows = self.rows.max(1);

        // Whole knots per repeat along the brushing, one streak length apart, rounded half up as the WGSL does
        let knots = (1.0 / self.length.max(f32::MIN_POSITIVE) + 0.5).floor().clamp(1.0, MOST_KNOTS) as u32;
        let periods = [period.map(|repeats| repeats.saturating_mul(rows)), period.map(|repeats| repeats.saturating_mul(knots))];

        // Rows centred on whole steps across, so the repeat's edge runs through the middle of a row
        let (row, _) = lattice_cell(point.y * rows as f32 + 0.5);
        let [shift, _, _] = lattice_feature([row, 0], seed ^ SHIFT_SALT, periods, 0);
        let (knot, along) = lattice_cell(point.x * knots as f32 + shift);
        let [from, _, _] = lattice_feature([row, knot], seed, periods, 0);
        let [to, _, _] = lattice_feature([row, knot.wrapping_add(1)], seed, periods, 0);
        from + (to - from) * along * along * (3.0 - 2.0 * along)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mean tone change over a small step along the brushing divided by the same step across it
    fn streakiness(length: f32) -> f32 {
        let brushed = Brushed { length, rows: 64, vertical: false };
        let (side, step) = (48, 0.25 / 64.0);
        let (mut along, mut across) = (0.0, 0.0);
        for index in 0..side * side {
            let point = Vec2::new((index % side) as f32 + 0.37, (index / side) as f32 + 0.61) / side as f32;
            let here = brushed.value(point, 3, Some(1));
            along += (brushed.value(point + Vec2::new(step, 0.0), 3, Some(1)) - here).abs();
            across += (brushed.value(point + Vec2::new(0.0, step), 3, Some(1)) - here).abs();
        }
        across / along
    }

    #[test]
    fn streaks_run_along_the_brushing_longer_at_a_longer_length() {
        assert!(streakiness(1.0) > 4.0, "long streaks: {}", streakiness(1.0));
        assert!(streakiness(1.0) > 2.0 * streakiness(0.05), "{} vs {}", streakiness(1.0), streakiness(0.05));
    }

    #[test]
    fn each_row_holds_one_tone_across_it_and_rows_reach_dark_and_light() {
        let brushed = Brushed { length: 0.25, rows: 64, vertical: false };
        let (side, mut dark, mut light) = (64, 0, 0);
        for index in 0..side * side {
            let (column, row) = ((index % side) as f32, (index / side) as f32);
            let x = (column + 0.37) / side as f32;

            // Two points inside the same row (rows are centred on whole steps), a third of a row apart
            let here = brushed.value(Vec2::new(x, (row + 0.6) / 64.0), 5, Some(1));
            let beside = brushed.value(Vec2::new(x, (row + 0.6 + 1.0 / 3.0) / 64.0), 5, Some(1));
            assert_eq!(here, beside, "row {row} column {column}");
            dark += usize::from(here < 0.25);
            light += usize::from(here > 0.75);
        }
        let tenth = side * side / 10;
        assert!(dark > tenth && light > tenth, "dark {dark} light {light} of {}", side * side);
    }
}
