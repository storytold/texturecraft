use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use texturecraft_core::{Channel, Source};

use crate::session::ToolState;

/// The material a tool or material preset paints: the simple material it came from, the value per channel and each channel's picture or procedural
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MaterialPart {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    #[serde(default)]
    pub values: BTreeMap<Channel, [f32; 3]>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub channel_sources: BTreeMap<Channel, Source>,
}

impl MaterialPart {
    /// The material `tool` paints now
    pub fn of(tool: &ToolState) -> MaterialPart {
        MaterialPart { material: tool.material.clone(), values: tool.values.clone(), channel_sources: tool.channel_sources.clone() }
    }

    /// Make `tool` paint this material with its values in the brush's ranges, leaving out (and returning the names of) pictures `has_image` doesn't know; an unknown material id is dropped
    pub fn apply(&self, tool: &mut ToolState, has_image: impl Fn(&str) -> bool) -> Vec<String> {
        for (&channel, value) in &self.values {
            let finite = value.iter().all(|component| component.is_finite());
            let value = if finite { *value } else { channel.default_value() };
            tool.values.insert(channel, crate::tool_cmds::brush_value_in_range(channel, value));
        }

        let known = self.material.as_deref().filter(|id| crate::materials::brush_values(id).is_some());
        tool.material = known.map(|id| crate::materials::find(id).map_or_else(|| id.to_string(), |material| material.id.to_string()));

        let mut skipped = Vec::new();
        tool.channel_sources.clear();
        for (&channel, source) in &self.channel_sources {
            if !matches!(source, Source::Image { .. } | Source::Procedural { .. }) {
                continue;
            }

            let missing: Vec<String> = source.images().into_iter().filter(|name| !has_image(name)).map(str::to_owned).collect();
            if missing.is_empty() {
                tool.channel_sources.insert(channel, source.clone());
            } else {
                skipped.extend(missing);
            }
        }
        skipped
    }
}
