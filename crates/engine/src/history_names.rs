//! History names that say which setting a step changed, such as "Fill projection: Rotation"
//!
//! A step is named after the stored values that changed, since panels send whole objects
//! One changed setting gives "<General>: <Setting>"; several, an added or removed part, or nothing named keep the general name

use serde::Serialize;
use serde_json::Value;

use crate::{EngineError, Result, Session};

pub(crate) const FILL_PROJECTION: &str = "Fill projection";
pub(crate) const LAYER_BLENDING: &str = "Layer blending";
pub(crate) const EDIT_EFFECT: &str = "Edit effect";
pub(crate) const EDIT_DECAL: &str = "Edit decal";
pub(crate) const TEXTURE_SET_SETTINGS: &str = "Texture set settings";

/// A history label naming one setting of a general change: the UI translates both parts
pub const SETTING_TEMPLATE: &str = "{general}: {setting}";

/// The general names that are followed by a setting
pub const SETTING_GENERALS: &[&str] = &[FILL_PROJECTION, LAYER_BLENDING, EDIT_EFFECT, EDIT_DECAL, TEXTURE_SET_SETTINGS];

/// A view's key under which every key is already the setting's English name (filter sliders)
pub(crate) const NAMED: &str = "named";

/// The stored kind of a filter effect, whose sliders are named under [`NAMED`] instead
const FILTER: &str = "Filter";

/// Stored fields and their English names: "parent.field" is looked up before "field", and an empty name is not named
const SETTINGS: &[(&str, &str)] = &[
    ("sampling.scale", ""),
    ("scale", "Scale"),
    ("rotation", "Rotation"),
    ("offset", "Offset"),
    ("tiling", "Tiling"),
    ("sharpness", "Sharpness"),
    ("axis", "Axis"),
    ("depth", "Depth"),
    ("size", "Size"),
    ("filtering", "Filtering"),
    ("wrap", "Wrap"),
    ("symmetry", "Symmetry"),
    ("mode", "Mode"),
    ("blend", "Mode"),
    ("opacity", "Opacity"),
    ("visible", "Visibility"),
    ("normal_format", "Normal format"),
    ("description", "Description"),
    ("height_strength", "Height to normal strength"),
    ("normal_mixing", "Normal mixing"),
    ("ao_mixing", "Ambient occlusion mixing"),
    ("height_to_normal", "Height to normal method"),
    ("uv_padding", "UV padding"),
];

/// The English setting names the history can show (translation keys)
pub fn setting_names() -> impl Iterator<Item = &'static str> {
    SETTINGS.iter().map(|(_, name)| *name).filter(|name| !name.is_empty())
}

/// `label` split into its general name and setting when it names one
pub fn setting_label_parts(label: &str) -> Option<(&'static str, &str)> {
    let (general, setting) = label.split_once(": ")?;
    let general = SETTING_GENERALS.iter().find(|known| **known == general)?;
    Some((general, setting))
}

/// `value` as JSON, for a view of the settings an edit may change
pub(crate) fn view_of(value: &impl Serialize) -> Result<Value> {
    serde_json::to_value(value).map_err(|error| EngineError::Other(format!("history name: {error}")))
}

/// [`Session::edit`] named after the one setting `view` (read before and after) shows changed; a merged edit after the same general keeps that step's name, so one drag is one step
pub(crate) fn edit_setting(
    session: &mut Session,
    general: &'static str,
    mut view: impl FnMut(&mut Session) -> Result<Value>,
    change: impl FnOnce(&mut Session) -> Result<()>,
) -> Result<()> {
    let merge = session.merge_edits;
    session.edit_named(merge, |session| {
        let before = view(session)?;
        change(session)?;
        let after = view(session)?;

        let run = session.last_step_label().filter(|last| merge && names_same_general(last, general));
        let label = match (run, changed_setting(&before, &after)) {
            (Some(run), _) => run.to_string(),
            (None, Some(setting)) => format!("{general}: {setting}"),
            (None, None) => general.to_string(),
        };
        Ok(((), Some(label)))
    })
}

/// Whether `label` is `general` or names one of its settings
fn names_same_general(label: &str, general: &str) -> bool {
    label == general || setting_label_parts(label).is_some_and(|(found, _)| found == general)
}

/// The one named setting that changed between two views: unnamed fields beside it are left out, and an added or removed part leaves the change unnamed
fn changed_setting(before: &Value, after: &Value) -> Option<&'static str> {
    if before == after {
        return None;
    }

    let (mut names, mut structural) = (Vec::new(), false);
    compare(before, after, &mut Vec::new(), &mut names, &mut structural);
    match names.as_slice() {
        [name] if !structural => Some(name),
        _ => None,
    }
}

fn compare<'a>(before: &'a Value, after: &'a Value, path: &mut Vec<&'a str>, names: &mut Vec<&'static str>, structural: &mut bool) {
    match (before, after) {
        (Value::Object(old), Value::Object(new)) => {
            if old.len() != new.len() || old.keys().any(|key| !new.contains_key(key)) {
                *structural = true;
                return;
            }

            for (key, old_value) in old {
                if let Some(new_value) = new.get(key) {
                    path.push(key);
                    compare(old_value, new_value, path, names, structural);
                    path.pop();
                }
            }
        }
        _ if before == after => {}
        _ => {
            if let Some(name) = setting_name(path)
                && !names.contains(&name)
            {
                names.push(name);
            }
        }
    }
}

/// The English name of the field at `path`
fn setting_name(path: &[&str]) -> Option<&'static str> {
    let (field, parents) = path.split_last()?;
    if parents.last() == Some(&NAMED) {
        return crate::filter_lib::scalar_param_labels().find(|label| label == field);
    }

    // A filter's stored fields would repeat its sliders under other names
    if parents.contains(&FILTER) {
        return None;
    }

    let parent_field = parents.last().map(|parent| format!("{parent}.{field}"));
    let entry = SETTINGS.iter().find(|(key, _)| Some(*key) == parent_field.as_deref()).or_else(|| SETTINGS.iter().find(|(key, _)| key == field))?;
    Some(entry.1).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn one_changed_field_is_named_and_several_keep_the_general_name() {
        let before = json!({"projection": {"Uv": {"scale": [1.0, 1.0], "rotation": 0.0}}, "sampling": {"scale": "Fit"}});
        let turned = json!({"projection": {"Uv": {"scale": [1.0, 1.0], "rotation": 0.5}}, "sampling": {"scale": "Fit"}});
        let both = json!({"projection": {"Uv": {"scale": [2.0, 1.0], "rotation": 0.5}}, "sampling": {"scale": "Fit"}});
        let mode = json!({"projection": {"Uv": {"scale": [1.0, 1.0], "rotation": 0.0}}, "sampling": {"scale": "Stretch"}});
        let other_kind = json!({"projection": {"Triplanar": {"scale": 1.0}}, "sampling": {"scale": "Fit"}});

        assert_eq!(changed_setting(&before, &before), None);
        assert_eq!(changed_setting(&before, &turned), Some("Rotation"));
        assert_eq!(changed_setting(&before, &both), None);
        assert_eq!(changed_setting(&before, &mode), None);
        assert_eq!(changed_setting(&before, &other_kind), None);
    }

    #[test]
    fn a_filter_slider_is_named_once_though_its_stored_field_has_another_name() {
        let effect = |tiling: f64| json!({"effect": {"kind": {"Filter": {"Warp": {"scale": tiling}}}}, NAMED: {"Source Tiling": tiling}});

        assert_eq!(changed_setting(&effect(4.0), &effect(8.0)), Some("Source Tiling"));
    }

    #[test]
    fn named_labels_split_back_into_their_parts() {
        assert_eq!(setting_label_parts("Fill projection: Rotation"), Some((FILL_PROJECTION, "Rotation")));
        assert_eq!(setting_label_parts("Rename layer: x"), None);
    }
}
