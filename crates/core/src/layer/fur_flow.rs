use serde::{Deserialize, Serialize};

/// How Fur's strands run
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FurFlow {
    /// Down, each strand slanted its own way
    #[default]
    Straight,
    /// Down in broad waves
    Flowing,
    /// Fanning out from partings
    Parted,
}

impl FurFlow {
    pub const ALL: [FurFlow; 3] = [FurFlow::Straight, FurFlow::Flowing, FurFlow::Parted];

    pub fn label(self) -> &'static str {
        match self {
            FurFlow::Straight => "Straight",
            FurFlow::Flowing => "Flowing",
            FurFlow::Parted => "Parted",
        }
    }
}
