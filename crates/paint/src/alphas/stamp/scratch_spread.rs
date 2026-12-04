//! A range a scratch look spreads a hashed value over

/// A range a hashed 0..1 value spreads over, the value raised to `gamma` first
#[derive(Clone, Copy)]
pub(super) struct ScratchSpread {
    pub(super) low: f32,
    pub(super) high: f32,
    /// Above 1 most values sit near `low`
    pub(super) gamma: f32,
}

impl ScratchSpread {
    pub(super) fn at(self, h: f32) -> f32 {
        self.low + (self.high - self.low) * h.powf(self.gamma)
    }
}
