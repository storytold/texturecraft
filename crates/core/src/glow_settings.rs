use serde::{Deserialize, Serialize};

/// Glow intensity stays in DisplaySettings::bloom for old projects
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GlowSettings {
    pub enabled: bool,
    pub threshold: f32,
    /// Fraction lost at each upsampling step, zero preserves the original additive pyramid
    pub falloff: f32,
}

impl Default for GlowSettings {
    fn default() -> Self {
        Self { enabled: true, threshold: 1.0, falloff: 0.0 }
    }
}

impl GlowSettings {
    pub fn bounded(self) -> Self {
        Self { enabled: self.enabled, threshold: self.threshold.clamp(0.0, 16.0), falloff: self.falloff.clamp(0.0, 1.0) }
    }
}
