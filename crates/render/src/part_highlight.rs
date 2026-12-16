/// Edges of the most recently highlighted mesh part
pub(crate) struct PartHighlight {
    pub(crate) index: usize,
    pub(crate) lines: wgpu::Buffer,
    /// First index, count and material in the highlighted part's line list
    pub(crate) draw: [(u32, u32, usize); 1],
}
