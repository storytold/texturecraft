/// One layer of rectangles: its shape cells' size against Shape size, and how many of its cells drop a rectangle, out of 256
pub(super) struct RectangleLayer {
    pub(super) size: f32,
    pub(super) drawn: u32,
}
