//! One spike or leg of a splash

/// One spike or leg running out from a splash's body, tapering from its root
pub(super) struct SplashSpike {
    pub(super) angle: f32,
    pub(super) from: [f32; 2],
    pub(super) to: [f32; 2],
    /// Half width at the root
    pub(super) width: f32,
    /// Radius of the bead at its end, 0 for none
    pub(super) bead: f32,
    pub(super) bounds: [f32; 4],
}
