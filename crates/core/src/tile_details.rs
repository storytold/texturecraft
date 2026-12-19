//! Optional labels for individual UV tiles

use serde::{Deserialize, Serialize};

/// User text attached to a UDIM in a texture set
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileDetails {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

impl TileDetails {
    pub const NAME_LIMIT: usize = 128;
    pub const DESCRIPTION_LIMIT: usize = 4096;

    pub fn valid(&self) -> bool {
        self.name.chars().count() <= Self::NAME_LIMIT && self.description.chars().count() <= Self::DESCRIPTION_LIMIT
    }
}
