use serde::{Deserialize, Serialize};

/// Projection of the visible environment in Rendering mode
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DomeType {
    #[default]
    #[serde(alias = "infinite")]
    Infinite,
    #[serde(alias = "sphere")]
    Sphere,
    #[serde(alias = "flat")]
    Flat,
}

impl DomeType {
    pub const ALL: [Self; 3] = [Self::Infinite, Self::Sphere, Self::Flat];
    pub const RADIUS: std::ops::RangeInclusive<f32> = 1.0..=100.0;
    pub const SCALE: std::ops::RangeInclusive<f32> = 0.1..=10.0;

    pub fn label(self) -> &'static str {
        match self {
            Self::Infinite => "Infinite sphere",
            Self::Sphere => "Finite sphere",
            Self::Flat => "Sphere with flat ground",
        }
    }
}
