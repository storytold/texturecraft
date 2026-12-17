use serde::{Deserialize, Serialize};

/// What a saved preset holds and what applying it changes
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PresetKind {
    /// The brush (size included) and the painted channels; files saved before kinds existed are brushes
    #[default]
    Brush,
    /// The brush, the painted channels, the stencil's placement and the material
    Tool,
    /// The material and the painted channels only: the brush stays as it is
    Material,
}

impl PresetKind {
    pub const ALL: [PresetKind; 3] = [PresetKind::Tool, PresetKind::Brush, PresetKind::Material];

    pub fn id(self) -> &'static str {
        match self {
            PresetKind::Brush => "brush",
            PresetKind::Tool => "tool",
            PresetKind::Material => "material",
        }
    }

    pub fn from_id(id: &str) -> Option<PresetKind> {
        PresetKind::ALL.into_iter().find(|kind| kind.id() == id)
    }

    pub fn is_brush(&self) -> bool {
        *self == PresetKind::Brush
    }
}
