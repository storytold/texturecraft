/// The hold keys down while painting: resuming counts when a stroke starts, ignoring the stencil also while it paints
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StrokeHold {
    /// Continue from where the previous stroke ended
    pub resume: bool,

    /// Paint without the stencil shaping the stroke (the part painted while held)
    pub ignore_stencil: bool,
}
