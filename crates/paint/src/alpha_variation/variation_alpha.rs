use serde::{Deserialize, Deserializer, Serialize};

use crate::brush::BrushAlpha;

/// One listed alpha
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VariationAlpha {
    /// A built-in shape, by any name `tool.brush {alpha}` takes
    Shape(#[serde(deserialize_with = "shape_by_name")] BrushAlpha),
    /// A library alpha by id, at its default settings
    Library(String),
    /// An image resource by name
    Image(String),
}

fn shape_by_name<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BrushAlpha, D::Error> {
    let name = String::deserialize(deserializer)?;
    BrushAlpha::parse(&name).ok_or_else(|| serde::de::Error::custom(format!("unknown shape `{name}`")))
}
