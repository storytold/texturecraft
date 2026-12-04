use serde::{Deserialize, Serialize};

/// What sets the size of Halftone dots' dots
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HalftoneTone {
    /// Small at the top of each repeat, large at the bottom
    #[default]
    Ramp,
    /// Large at the top and bottom of each repeat, small in the middle
    Mirrored,
    /// Cloudy patches of large and small dots
    Cloudy,
}

impl HalftoneTone {
    pub const ALL: [HalftoneTone; 3] = [HalftoneTone::Ramp, HalftoneTone::Mirrored, HalftoneTone::Cloudy];

    pub fn label(self) -> &'static str {
        match self {
            HalftoneTone::Ramp => "Ramp",
            HalftoneTone::Mirrored => "Mirrored",
            HalftoneTone::Cloudy => "Cloudy",
        }
    }
}
