use serde::{Deserialize, Serialize};

/// Display-linear adjustments after tone mapping and before the sRGB transform
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorCorrection {
    pub enabled: bool,
    pub contrast: f32,
    pub brightness: f32,
    pub saturation: f32,
    pub temperature: f32,
    pub tint: f32,
    pub gamma: f32,
}

impl Default for ColorCorrection {
    fn default() -> Self {
        Self { enabled: false, contrast: 1.0, brightness: 0.0, saturation: 1.0, temperature: 0.0, tint: 0.0, gamma: 1.0 }
    }
}

impl ColorCorrection {
    pub fn bounded(self) -> Self {
        Self {
            enabled: self.enabled,
            contrast: self.contrast.clamp(0.0, 2.0),
            brightness: self.brightness.clamp(-1.0, 1.0),
            saturation: self.saturation.clamp(0.0, 2.0),
            temperature: self.temperature.clamp(-1.0, 1.0),
            tint: self.tint.clamp(-1.0, 1.0),
            gamma: self.gamma.clamp(0.1, 4.0),
        }
    }
}
