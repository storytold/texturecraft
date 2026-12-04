/// One tile: its base cell, its edges (in cells) and whether it is longer than a cell either way
#[derive(Clone, Copy)]
pub(super) struct Tile {
    pub(super) cell: [i32; 2],
    pub(super) left: f32,
    pub(super) right: f32,
    pub(super) top: f32,
    pub(super) bottom: f32,
    pub(super) long: bool,
}
