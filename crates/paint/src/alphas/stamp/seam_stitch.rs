//! One stitch over a seam

/// Points along each stitch's curve
pub(super) const CURVE_POINTS: usize = 7;

/// One overcast stitch: a bowed thread between two needle holes
pub(super) struct SeamStitch {
    pub(super) curve: [[f32; 2]; CURVE_POINTS],
    pub(super) holes: [[f32; 2]; 2],
    /// Length of the thread between its holes
    pub(super) length: f32,
    /// Half width of the thread
    pub(super) width: f32,
    pub(super) tone: f32,
    /// Length of one full ply twist
    pub(super) twist: f32,
    pub(super) phase: f32,
    pub(super) bounds: [f32; 4],
}
