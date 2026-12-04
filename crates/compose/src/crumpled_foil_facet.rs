//! The nearest facet point of one of Crumpled foil's facet sizes

use texturecraft_geom::glam::Vec2;

use crate::pattern_look::{lattice_cell, wrapped_feature, wrapped_run};

/// The facet point nearest a point: its distance, the second nearest point's distance, its random value and the offset to it (cells)
pub(crate) struct CrumpledFoilFacet {
    pub(crate) first: f32,
    pub(crate) second: f32,
    pub(crate) random: f32,
    pub(crate) offset: Vec2,
}

impl CrumpledFoilFacet {
    /// The nearest of the jittered points of `cells` per repeat to `point` (in repeats)
    pub(crate) fn nearest(point: Vec2, cells: u32, seed: u32, period: Option<u32>) -> CrumpledFoilFacet {
        let lattice_period = period.map(|repeats| repeats.saturating_mul(cells));
        let (column, across_cell) = lattice_cell(point.x * cells as f32);
        let (row, down_cell) = lattice_cell(point.y * cells as f32);
        let (columns, rows) = (wrapped_run::<3>(column.wrapping_sub(1), lattice_period), wrapped_run::<3>(row.wrapping_sub(1), lattice_period));

        let (mut first, mut second) = (f32::MAX, f32::MAX);
        let (mut random, mut offset) = (0.0, Vec2::ZERO);
        for (down, wrapped_row) in rows.into_iter().enumerate() {
            for (across, wrapped_column) in columns.into_iter().enumerate() {
                let [x, y, id] = wrapped_feature([wrapped_column, wrapped_row], seed, 0);
                let to = Vec2::new((across as i32 - 1) as f32 + 0.5 + (x - 0.5) - across_cell, (down as i32 - 1) as f32 + 0.5 + (y - 0.5) - down_cell);
                let squared = to.x * to.x + to.y * to.y;
                if squared < first {
                    second = first;
                    (first, random, offset) = (squared, id, to);
                } else {
                    second = second.min(squared);
                }
            }
        }
        CrumpledFoilFacet { first: first.max(0.0).sqrt(), second: second.max(0.0).sqrt(), random, offset }
    }
}
