//! The fixed settings of one cell-network crack look

/// One crack look's fixed settings
#[derive(Clone, Copy)]
pub(super) struct CrackNetwork {
    /// Added to the user's seed so each look draws its own pattern
    pub(super) seed: u32,
    /// Cells per stamp unit at Cell size 1
    pub(super) frequency: f32,
    /// Low wobble of the borders at Breakup 1, in stamp units
    pub(super) warp: f32,
    /// Fine jag of the crack walls at Breakup 1, in stamp units
    pub(super) jag: f32,
    /// Half width of a crack at Thickness 1, in stamp units
    pub(super) width: f32,
    /// How far crack widths vary from border to border, as a share of `width`
    pub(super) width_spread: f32,
    /// Tone of the faintest and of the strongest crack
    pub(super) tone: [f32; 2],
    /// Share of borders left out, leaving dead ends
    pub(super) dropped: f32,
    /// Radius where borders start thinning, and where they end
    pub(super) reach: [f32; 2],
    /// Fills each fragment as a flat tilted facet instead of leaving only its grooves
    pub(super) facets: bool,
    /// Exponent of the groove profile: lower is a harder, brighter core
    pub(super) profile: f32,
}
