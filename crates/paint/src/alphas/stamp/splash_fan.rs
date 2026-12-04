//! Legs a splash look fans out round one direction

/// Legs fanned round one direction, each ending in a bead
#[derive(Clone, Copy)]
pub(super) struct SplashFan {
    /// How many legs
    pub(super) legs: u32,
    /// The direction the legs fan round, in radians
    pub(super) angle: f32,
    /// How far the legs fan to either side of `angle`, in radians
    pub(super) spread: f32,
    /// Shortest and longest leg beyond the body, in stamp units
    pub(super) length: [f32; 2],
    /// Half width of a leg at its root at Thickness 1, in stamp units
    pub(super) width: f32,
    /// Radius of the bead at a leg's end at Thickness 1, in stamp units
    pub(super) bead: f32,
}
