use serde::{Deserialize, Serialize};

/// Which axes of the stamp's own frame Position Jitter moves a stamp along.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JitterAxis {
    /// Across and along the stamp
    #[default]
    Both,
    /// Across the stamp only; the position along it stays on the stroke
    Single,
}
