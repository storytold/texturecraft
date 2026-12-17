use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use texturecraft_core::Channel;
use texturecraft_paint::BrushSettings;

use super::{MaterialPart, PresetKind};
use crate::session::StencilLook;

/// A saved preset: the brush (size included) and painted channels; a tool adds stencil placement and material; a material sets only material and channels
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UserBrush {
    pub name: String,
    pub brush: BrushSettings,
    /// Channels painted when it was saved (None: leave the channels alone).
    #[serde(default)]
    pub channels: Option<BTreeSet<Channel>>,
    /// Brush files have no kind, so files saved before kinds existed read as brushes
    #[serde(default, skip_serializing_if = "PresetKind::is_brush")]
    pub kind: PresetKind,
    /// Tool presets: where the stencil sits (its image is a project resource and isn't saved)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stencil: Option<StencilLook>,
    /// Tool and material presets: the material painted
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<MaterialPart>,
    /// The file it was read from or last written to (None: not on disk yet). Deleting and
    /// renaming act on this file, which for an older bare `.tcbrush` is not the name's file.
    #[serde(skip)]
    pub file: Option<std::path::PathBuf>,
}
