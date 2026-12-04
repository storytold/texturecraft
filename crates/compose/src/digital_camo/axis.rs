/// The shape cells of one layer along one axis: `blocks` per repeat when the pattern repeats, `cells` the shape cells laid in that repeat
#[derive(Clone, Copy)]
pub(super) enum Axis {
    Repeating { blocks: i64, cells: i64 },
    Endless { size: i64 },
}

impl Axis {
    /// The shape cell holding block `block`
    pub(super) fn cell(self, block: i64) -> i64 {
        match self {
            Axis::Repeating { blocks, cells } => (block * cells).div_euclid(blocks),
            Axis::Endless { size } => block.div_euclid(size),
        }
    }

    /// The first block of shape cell `cell`
    pub(super) fn start(self, cell: i64) -> i64 {
        match self {
            Axis::Repeating { blocks, cells } => (cell * blocks + cells - 1).div_euclid(cells),
            Axis::Endless { size } => cell * size,
        }
    }

    /// Shape cell `cell` brought into one repeat, as the hash reads it
    pub(super) fn wrap(self, cell: i64) -> i64 {
        match self {
            Axis::Repeating { cells, .. } => cell.rem_euclid(cells),
            Axis::Endless { .. } => cell,
        }
    }
}
