use serde::{Deserialize, Serialize};

/// The way Gradient's ramp brightens
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RampDirection {
    /// Dark at the bottom, light at the top
    #[default]
    Up,
    /// Dark at the left, light at the right
    Right,
    /// Dark at the top, light at the bottom
    Down,
    /// Dark at the right, light at the left
    Left,
}

impl RampDirection {
    pub const ALL: [RampDirection; 4] = [RampDirection::Up, RampDirection::Right, RampDirection::Down, RampDirection::Left];

    pub fn label(self) -> &'static str {
        match self {
            RampDirection::Up => "Up",
            RampDirection::Right => "Right",
            RampDirection::Down => "Down",
            RampDirection::Left => "Left",
        }
    }
}
