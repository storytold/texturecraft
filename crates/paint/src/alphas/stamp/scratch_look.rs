//! The fixed settings of one scratch look

use super::scratch_layout::ScratchLayout;
use super::scratch_spread::ScratchSpread;

/// One scratch look's fixed settings
#[derive(Clone, Copy)]
pub(super) struct ScratchLook {
    pub(super) layout: ScratchLayout,
    /// Added to the user's seed so each look draws its own pattern
    pub(super) seed: u32,
    /// How far directions spread round the frame's axis, in radians
    pub(super) spread: f32,
    /// Range of a scratch's half length, in stamp units
    pub(super) half_length: ScratchSpread,
    /// Range of a scratch's widest half width at Thickness 1, in stamp units
    pub(super) half_width: ScratchSpread,
    /// Value of the shallowest and of the deepest scratch
    pub(super) depth: [f32; 2],
    /// Cross profile exponent: under 0.75 a soft rounded gouge, else a V hairline
    pub(super) profile: f32,
    /// The value fades towards the ends too
    pub(super) value_fade: f32,
}
