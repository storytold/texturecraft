//! The cell nearest a point among points scattered wider than their lattice cells, so cells come in many sizes, and its edges

use texturecraft_geom::glam::Vec2;

use crate::cell_edge::CellEdge;
use crate::pattern_look::{lattice_cell, wrapped_feature, wrapped_run};

/// How far a point spreads about its lattice cell's middle (in cells): up to 0.6 cells outside its own cell
const JITTER: f32 = 2.2;

/// The lattice cells searched either side of the point being drawn: a nearer point scattered in from outside them is rare (about one point in a million)
const REACH: i32 = 2;
const SPAN: usize = 2 * REACH as usize + 1;

/// The scattered cell nearest a point being drawn, with every point it was chosen from
pub(crate) struct ScatteredCell {
    /// From the point being drawn to the cell's point, in cells
    pub(crate) offset: Vec2,
    /// Its lattice position brought into the period, which names its random values
    pub(crate) cell: (i32, i32),
    /// Its own random value 0..1
    pub(crate) own: f32,
    /// Which of `points` it is
    index: usize,
    /// Every point searched: the offset to it and its cell
    points: [(Vec2, (i32, i32)); SPAN * SPAN],
}

impl ScatteredCell {
    /// The cell nearest `point` (in cells), meeting itself every `period` cells when given
    pub(crate) fn find(point: Vec2, seed: u32, period: Option<u32>) -> ScatteredCell {
        let (column, across_cell) = lattice_cell(point.x);
        let (row, down_cell) = lattice_cell(point.y);
        let (columns, rows) = (wrapped_run::<SPAN>(column.wrapping_sub(REACH), period), wrapped_run::<SPAN>(row.wrapping_sub(REACH), period));
        let mut nearest = ScatteredCell { offset: Vec2::ZERO, cell: (columns[0], rows[0]), own: 0.0, index: 0, points: [(Vec2::ZERO, (0, 0)); SPAN * SPAN] };
        let mut nearest_squared = f32::MAX;
        for (down, row) in rows.into_iter().enumerate() {
            for (across, column) in columns.into_iter().enumerate() {
                let [x, y, own] = wrapped_feature([column, row], seed, 0);
                let offset = Vec2::new(
                    (across as i32 - REACH) as f32 + 0.5 + JITTER * (x - 0.5) - across_cell,
                    (down as i32 - REACH) as f32 + 0.5 + JITTER * (y - 0.5) - down_cell,
                );
                let index = down * SPAN + across;
                nearest.points[index] = (offset, (column, row));
                let squared = offset.x * offset.x + offset.y * offset.y;
                if squared < nearest_squared {
                    nearest_squared = squared;
                    (nearest.offset, nearest.cell, nearest.own, nearest.index) = (offset, (column, row), own, index);
                }
            }
        }
        nearest
    }

    /// The nearest edge of this cell to the point being drawn, where its point and another's are equally near
    pub(crate) fn edge(&self) -> CellEdge {
        let mut nearest = CellEdge { distance: f32::MAX, cells: [self.cell; 2] };
        for (index, (offset, cell)) in self.points.iter().enumerate() {
            if index == self.index {
                continue;
            }

            if let Some(direction) = (*offset - self.offset).try_normalize() {
                let distance = (0.5 * (self.offset + *offset)).dot(direction);
                if distance < nearest.distance {
                    nearest = CellEdge { distance, cells: [self.cell, *cell] };
                }
            }
        }
        nearest
    }
}
