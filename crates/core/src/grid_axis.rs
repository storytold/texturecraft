use serde::{Deserialize, Serialize};

/// Axis perpendicular to the grid through the world origin
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GridAxis {
    X,
    #[default]
    Y,
    Z,
}
