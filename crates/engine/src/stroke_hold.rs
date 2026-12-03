/// The hold keys down when a stroke starts
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StrokeHold {
    /// Continue from where the previous stroke ended
    pub resume: bool,

    /// Paint without the stencil shaping the stroke
    pub ignore_stencil: bool,
}
