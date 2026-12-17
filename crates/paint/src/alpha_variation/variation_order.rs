use serde::{Deserialize, Serialize};

/// The order the listed alphas are taken in
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VariationOrder {
    /// The brush's own alpha only
    #[default]
    Single,
    RandomPerStroke,
    RandomPerStamp,
    InOrderPerStroke,
    InOrderPerStamp,
}

impl VariationOrder {
    pub const ALL: [VariationOrder; 5] = [
        VariationOrder::Single,
        VariationOrder::RandomPerStroke,
        VariationOrder::RandomPerStamp,
        VariationOrder::InOrderPerStroke,
        VariationOrder::InOrderPerStamp,
    ];

    /// Whether the seed changes what the order picks
    pub fn is_random(self) -> bool {
        matches!(self, VariationOrder::RandomPerStroke | VariationOrder::RandomPerStamp)
    }
}
