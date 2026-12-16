//! Response of brush size to pen pressure

use serde::{Deserialize, Serialize};

/// How pen pressure interpolates between minimum and full brush size
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PressureCurve {
    #[default]
    Linear,
    SoftStart,
    SoftEnds,
}

impl PressureCurve {
    pub(crate) fn sample(self, pressure: f32) -> f32 {
        let p = pressure.clamp(0.0, 1.0);
        match self {
            Self::Linear => p,
            Self::SoftStart => p * p,
            Self::SoftEnds => p * p * (3.0 - 2.0 * p),
        }
    }
}
