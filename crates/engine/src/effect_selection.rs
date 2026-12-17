//! Selection belongs to one content or mask stack. The active row still drives Properties.

use serde_json::{Value, json};
use texturecraft_core::{Effect, LayerId, Project};

use crate::commands::bad;
use crate::layer_selection::ids_json;
use crate::mask_cmds::effect_id;
use crate::{Result, Session, StackTarget};

#[derive(Clone, Debug)]
pub(crate) struct EffectSelection {
    active: LayerId,
    anchor: LayerId,
    ids: Vec<LayerId>,
}

fn stack(project: &Project, id: LayerId) -> Option<(&[Effect], StackTarget)> {
    let (owner, _) = project.effect(id)?;
    let layer = project.layers.get(&owner)?;
    if layer.content_effects.iter().any(|e| e.id == id) {
        Some((&layer.content_effects, StackTarget::Content))
    } else {
        Some((&layer.mask.as_ref()?.effects, StackTarget::Mask))
    }
}

impl Session {
    fn effect_group(&self) -> Option<&EffectSelection> {
        self.selected_effect_group.as_ref().filter(|group| self.target == StackTarget::Effect(group.active))
    }

    pub fn is_effect_selected(&self, id: LayerId) -> bool {
        self.target == StackTarget::Effect(id) || self.effect_group().is_some_and(|group| group.ids.contains(&id))
    }

    /// The selected effects in the order they are applied, bottom first.
    pub fn selected_effects(&self) -> Vec<LayerId> {
        let StackTarget::Effect(active) = self.target else { return Vec::new() };
        let Some((effects, _)) = stack(&self.doc.project, active) else { return Vec::new() };
        effects.iter().filter(|e| self.is_effect_selected(e.id)).map(|e| e.id).collect()
    }

    pub(crate) fn pick_effects(&mut self, active: LayerId, anchor: LayerId, ids: Vec<LayerId>) {
        self.target = StackTarget::Effect(active);
        self.selected_effect_group = (ids.len() > 1).then_some(EffectSelection { active, anchor, ids });
    }
}

/// Naming an effect explicitly keeps scripts and actions on unselected rows local to that row.
pub(crate) fn batch(s: &Session, params: &Value, cmd: &str) -> Result<Vec<LayerId>> {
    let id = effect_id(s, params, cmd)?;
    if s.doc.project.effect(id).is_none() {
        return Err(bad(cmd, format!("no effect {}", id.0)));
    }
    if params.get("effect").is_some_and(|value| !value.is_null()) || s.effect_group().is_none() {
        return Ok(vec![id]);
    }
    Ok(s.selected_effects())
}

pub(crate) fn extend(s: &mut Session, ts: usize, layer: LayerId, id: LayerId, range: bool) -> Result<Value> {
    let (effects, parent) = stack(&s.doc.project, id).ok_or_else(|| bad("layer.select", "no effect on that row"))?;
    let previous = match s.target {
        StackTarget::Effect(active) if s.selected_layer() == Some(layer) && effects.iter().any(|e| e.id == active) => Some(active),
        _ => None,
    };
    let mut ids = Vec::new();
    let mut anchor = id;
    let mut active = id;
    if let Some(old) = previous {
        let start = s.effect_group().map(|group| group.anchor).filter(|anchor| effects.iter().any(|e| e.id == *anchor)).unwrap_or(old);
        if range {
            let from = effects.iter().position(|e| e.id == start);
            let to = effects.iter().position(|e| e.id == id);
            if let (Some(a), Some(b)) = (from, to) {
                anchor = start;
                ids.extend(effects[a.min(b)..=a.max(b)].iter().map(|e| e.id));
            } else {
                ids.push(id);
            }
        } else {
            let remove = s.is_effect_selected(id);
            ids.extend(effects.iter().filter(|e| s.is_effect_selected(e.id) != (e.id == id)).map(|e| e.id));
            if remove {
                active = if ids.contains(&old) { old } else { ids.last().copied().unwrap_or(id) };
                anchor = if ids.contains(&start) { start } else { active };
            }
        }
    } else {
        ids.push(id);
    }
    s.active_set = ts;
    s.select_one(ts, layer);
    let response = json!({"layer":layer.0, "textureSet":ts, "layers":[layer.0], "effects":ids_json(&ids)});
    if ids.is_empty() {
        s.target = parent;
    } else {
        s.pick_effects(active, anchor, ids);
    }
    s.revision = s.revision.wrapping_add(1);
    Ok(response)
}
