use std::ops::RangeInclusive;

use serde::Serialize;
use serde_json::{Map, Value, json};
use texturecraft_engine::Session;

use crate::property_sheet::PropertySheet;

use super::controls;

/// Explicit edits in a range, including choices that already match the active texture set
pub(super) struct BakeSettingEdits {
    others: Vec<Value>,
    patch: Map<String, Value>,
}

impl BakeSettingEdits {
    pub(super) fn new(session: &Session, range: Option<&RangeInclusive<usize>>) -> Self {
        let others = range
            .into_iter()
            .flat_map(|range| range.clone())
            .filter(|&index| index != session.ts())
            .filter_map(|index| session.doc.project.texture_sets.get(index))
            .map(|texture_set| json!(texture_set.bake))
            .collect();
        Self { others, patch: Map::new() }
    }

    pub(super) fn fields(&mut self, prefix: String) -> BakeFields<'_> {
        BakeFields { edits: self, prefix }
    }

    pub(super) fn has_edits(&self) -> bool {
        !self.patch.is_empty()
    }

    pub(super) fn apply(self, patch: &mut Value) {
        if let Some(fields) = patch.as_object_mut() {
            merge_fields(fields, self.patch);
        }
    }
}

/// A named group of controls whose JSON fields correspond to the registered bake settings patch
pub(super) struct BakeFields<'a> {
    edits: &'a mut BakeSettingEdits,
    prefix: String,
}

impl BakeFields<'_> {
    pub(super) fn edits_range(&self) -> bool {
        !self.edits.others.is_empty()
    }

    fn path<'a>(&'a self, field: &'a str) -> impl Iterator<Item = &'a str> {
        self.prefix.split('.').filter(|part| !part.is_empty()).chain(field.split('.'))
    }

    pub(super) fn is_mixed(&self, field: &str, value: impl Serialize) -> bool {
        if self.edits.others.is_empty() {
            return false;
        }

        let value = json!(value);
        let path = self.path(field).fold(String::new(), |mut path, name| {
            path.push('/');
            path.push_str(name);
            path
        });
        self.edits.others.iter().any(|other| other.pointer(&path) != Some(&value))
    }

    /// Explicitly applying the same value still needs a patch when another selected set differs
    pub(super) fn set(&mut self, field: &str, value: impl Serialize) {
        if self.edits.others.is_empty() {
            return;
        }

        let parts: Vec<_> = self.path(field).map(str::to_owned).collect();
        let Some((leaf, parents)) = parts.split_last() else { return };
        let mut group = &mut self.edits.patch;
        for parent in parents {
            let Some(nested) = group.entry(parent.clone()).or_insert_with(|| json!({})).as_object_mut() else { return };
            group = nested;
        }
        group.insert(leaf.clone(), json!(value));
    }

    pub(super) fn check(&mut self, sheet: &mut PropertySheet<'_>, field: &str, label: &str, value: &mut bool) -> bool {
        if self.edits.others.is_empty() {
            return sheet.check(label, value);
        }

        let uniform = !self.is_mixed(field, *value);
        let response = sheet.check_mixed(label, uniform.then_some(*value));
        if !uniform {
            response.ctx.accesskit_node_builder(response.id, |node| node.set_toggled(egui::accesskit::Toggled::Mixed));
        }
        if response.clicked() {
            *value = !uniform || !*value;
            self.set(field, *value);
            return true;
        }
        false
    }

    pub(super) fn choice<T: Copy + PartialEq + Serialize>(
        &mut self,
        sheet: &mut PropertySheet<'_>,
        field: &str,
        label: &str,
        value: &mut T,
        options: &[(T, &str)],
    ) {
        if controls::choice(sheet, label, value, options, self.is_mixed(field, *value)) {
            self.set(field, *value);
        }
    }

    pub(super) fn integer(&mut self, sheet: &mut PropertySheet<'_>, field: &str, label: &str, value: &mut u32, range: RangeInclusive<u32>) {
        if controls::integer(sheet, label, value, range, self.is_mixed(field, *value)) {
            self.set(field, *value);
        }
    }

    pub(super) fn number(&mut self, sheet: &mut PropertySheet<'_>, field: &str, label: &str, value: &mut f32, range: RangeInclusive<f32>, decimals: usize) {
        if controls::number(sheet, label, value, range, decimals, self.is_mixed(field, *value)) {
            self.set(field, *value);
        }
    }

    pub(super) fn text_input(&mut self, sheet: &mut PropertySheet<'_>, field: &str, label: &str, value: &mut String) {
        if sheet.text_field_above(label, value) {
            self.set(field, value);
        }
    }
}

fn merge_fields(base: &mut Map<String, Value>, patch: Map<String, Value>) {
    for (name, value) in patch {
        match (base.get_mut(&name), value) {
            (Some(Value::Object(base)), Value::Object(patch)) => merge_fields(base, patch),
            (_, value) => {
                base.insert(name, value);
            }
        }
    }
}
