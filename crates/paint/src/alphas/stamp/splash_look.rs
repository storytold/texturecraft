//! The fixed settings of one splash look

use super::super::AlphaOption;
use super::splash_fan::SplashFan;

/// One splash look's fixed settings
#[derive(Clone, Copy)]
pub(super) struct SplashLook {
    /// Added to the user's seed so each look draws its own pattern
    pub(super) seed: u32,
    pub(super) drops: AlphaOption,
    /// Where the body sits before a small seeded nudge
    pub(super) centre: [f32; 2],
    /// Body radius at Thickness 1, in stamp units; 0 for no body
    pub(super) body: f32,
    /// How lumpy the body's outline is at Breakup 1, as a share of its radius
    pub(super) lobes: f32,
    /// Body stretched upward
    pub(super) stretch: f32,
    /// Low wobble of the whole splash
    pub(super) warp: f32,
    /// Spikes in the crown round the body
    pub(super) spikes: u32,
    /// Shortest and longest spike beyond the body, as a share of its radius
    pub(super) spike_length: [f32; 2],
    /// A spike's least root half width and the most added to it, as a share of the body radius
    pub(super) spike_width: [f32; 2],
    /// Share of spikes ending in a bead
    pub(super) beads: f32,
    pub(super) fan: Option<SplashFan>,
    /// Share of drops drawn out into streaks, and how long
    pub(super) streaks: f32,
    pub(super) streak_length: [f32; 2],
    /// How far out drops are thrown, as a share of the room left
    pub(super) throw: f32,
    /// Flicked: drops along a band this tall instead of round a body
    pub(super) band: Option<f32>,
    /// Fine mist dots round the body
    pub(super) mist: f32,
}
