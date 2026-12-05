use serde::{Deserialize, Serialize};

/// Which ways Position Jitter moves a stamp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JitterAxis {
    /// Across and along the stamp
    #[default]
    Both,
    /// Across the stroke's direction only, whatever the stamp's angle; the position along the stroke stays
    Single,
}
