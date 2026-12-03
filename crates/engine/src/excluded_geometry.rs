//! Hide/ignore excluded geometry: while on, the mesh parts the selected layer's geometry mask
//! excludes are not drawn in the 3D view, and strokes and picking go through them to the parts
//! behind.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use texturecraft_geom::Mesh;

use crate::commands::{CommandSpec, always, bad, boolp};
use crate::{Result, Session, cmd};

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "viewport.hideExcludedGeometry",
        "Hide/ignore excluded geometry",
        [],
        Some("Alt+H"),
        "{on?} (default: switch) → {on}; while on, the mesh parts the selected layer's geometry mask excludes are hidden in the 3D view, and strokes and picking go through them",
        always,
        set
    )]
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    let on = match p.get("on") {
        None | Some(Value::Null) => !s.hide_excluded_geometry,
        Some(_) => boolp(p, "on").ok_or_else(|| bad("viewport.hideExcludedGeometry", "`on` must be true or false"))?,
    };
    s.hide_excluded_geometry = on;
    Ok(json!({ "on": on }))
}

/// The part (index into `mesh.submeshes`) holding triangle `triangle`, the first one as [`Mesh::material_of`] finds it
pub(crate) fn part_of(mesh: &Mesh, triangle: usize) -> Option<usize> {
    let first = triangle.saturating_mul(3) as u32;
    mesh.submeshes.iter().position(|part| part.start <= first && first < part.start.saturating_add(part.count))
}

impl Session {
    /// The mesh parts (indices into `mesh.submeshes`) Hide/ignore excluded geometry leaves out:
    /// the parts of the active texture set that the selected layer's own geometry mask excludes.
    /// None while it is off, or when the layer shows on every part.
    pub fn hidden_parts(&self) -> BTreeSet<usize> {
        if !self.hide_excluded_geometry {
            return BTreeSet::new();
        }

        let shown = self.selected_layer().and_then(|layer| self.doc.project.layers.get(&layer)).and_then(|layer| layer.geometry_mask.as_ref());
        let material = self.doc.project.texture_sets.get(self.ts()).map(|set| set.material);
        let (Some(shown), Some(material)) = (shown, material) else { return BTreeSet::new() };
        self.mesh.submeshes.iter().enumerate().filter(|(_, part)| part.material == material && !shown.contains(&part.name)).map(|(index, _)| index).collect()
    }
}
