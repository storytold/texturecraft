use serde::{Deserialize, Serialize};

/// Standard deviation of a Gaussian jitter, as a fraction of the full jitter amount: three of them reach it
const GAUSSIAN_DEVIATION: f32 = 1.0 / 3.0;

/// How a jitter spreads its random values between minus and plus its amount.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JitterDistribution {
    /// Bell curve around zero: most stamps stay near the stroke, a few reach the full amount
    Gaussian,
    /// Every value from minus to plus the amount is equally likely
    #[default]
    Uniform,
}

impl JitterDistribution {
    /// A value from -1 to 1 made of two random numbers `first` and `second` from 0 to 1.
    /// Uniform uses `first` alone; Gaussian is a Box-Muller sample, clamped to the full amount.
    pub fn sample(self, first: f32, second: f32) -> f32 {
        match self {
            Self::Uniform => first * 2.0 - 1.0,
            Self::Gaussian => {
                let radius = (-2.0 * first.max(f32::MIN_POSITIVE).ln()).sqrt();
                let turn = second * std::f32::consts::TAU;

                (radius * turn.cos() * GAUSSIAN_DEVIATION).clamp(-1.0, 1.0)
            }
        }
    }
}
