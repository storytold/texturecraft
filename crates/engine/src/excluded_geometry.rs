//! Hide/ignore excluded geometry: while on, the mesh parts the geometry mask of the selected layer
//! or of a folder holding it excludes are not drawn in the 3D view while painting (the Render and
//! Bake modes draw every part), and strokes and picking go through them to the parts behind.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use texturecraft_core::project::MAX_DEPTH;
use texturecraft_geom::Mesh;

use crate::commands::{CommandSpec, always, bad, boolp};
use crate::{Result, Session, cmd};

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "viewport.hideExcludedGeometry",
        "Hide/ignore excluded geometry",
        [],
        Some("Alt+H"),
        "{on?} (default: switch) → {on}; while on, the mesh parts the geometry mask of the selected layer or of a folder holding it excludes are hidden in the 3D view while painting, and strokes and picking go through them",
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

/// A mesh part as a stored stroke or path names it: its material and its name, which stay the same part when a reimport reorders the parts
pub(crate) type PartKey = (usize, String);

/// Whether `part` is one of the parts named in `hidden`
pub(crate) fn part_is_hidden(hidden: &BTreeSet<PartKey>, part: &texturecraft_geom::SubMesh) -> bool {
    hidden.iter().any(|(material, name)| *material == part.material && *name == part.name)
}

/// The part (index into `mesh.submeshes`) holding triangle `triangle`, the first one as [`Mesh::material_of`] finds it
pub(crate) fn part_of(mesh: &Mesh, triangle: usize) -> Option<usize> {
    let first = triangle.saturating_mul(3) as u32;
    mesh.submeshes.iter().position(|part| part.start <= first && first < part.start.saturating_add(part.count))
}

impl Session {
    /// The mesh parts (indices into `mesh.submeshes`) Hide/ignore excluded geometry leaves out:
    /// the parts of the active texture set that the selected layer's geometry mask or the mask of
    /// a folder holding it excludes (a part shows only where every one of them shows it, as the
    /// layer stack composites it). Empty while it is off, or when no mask restricts the layer.
    pub fn hidden_parts(&self) -> BTreeSet<usize> {
        if !self.hide_excluded_geometry {
            return BTreeSet::new();
        }

        let project = &self.doc.project;
        let mut masks = Vec::new();
        let mut at = self.selected_layer();
        for _ in 0..=MAX_DEPTH {
            let Some(layer) = at else { break };
            masks.extend(project.layers.get(&layer).and_then(|layer| layer.geometry_mask.as_ref()));
            at = project.locate(layer).and_then(|(_, folder, _)| folder);
        }
        let Some(material) = project.texture_sets.get(self.ts()).map(|set| set.material) else { return BTreeSet::new() };
        self.mesh
            .submeshes
            .iter()
            .enumerate()
            .filter(|(_, part)| part.material == material && masks.iter().any(|shown| !shown.contains(&part.name)))
            .map(|(index, _)| index)
            .collect()
    }

    /// [`Session::hidden_parts`] as what a stored stroke or path keeps: each part's material and name, which stay the same part when a reimport reorders the parts
    pub(crate) fn hidden_part_keys(&self) -> BTreeSet<PartKey> {
        self.hidden_parts().into_iter().filter_map(|part| self.mesh.submeshes.get(part)).map(|part| (part.material, part.name.clone())).collect()
    }

    /// Which triangles the 3D view shows while painting: not those of hidden texture sets or of
    /// [`Session::hidden_parts`]. None when it shows every triangle.
    pub fn shown_triangles(&self) -> Option<impl Fn(u32) -> bool + '_> {
        self.shown_triangles_with(true)
    }

    /// [`Session::shown_triangles`], with `hide_parts` false for a view that draws the parts of [`Session::hidden_parts`] too (the Render and Bake modes)
    pub(crate) fn shown_triangles_with(&self, hide_parts: bool) -> Option<impl Fn(u32) -> bool + '_> {
        let sets = &self.doc.project.texture_sets;
        let hidden_parts = if hide_parts { self.hidden_parts() } else { BTreeSet::new() };
        if sets.iter().all(|set| set.visible) && hidden_parts.is_empty() {
            return None;
        }

        Some(move |triangle: u32| {
            let material = self.mesh.material_of(triangle as usize).unwrap_or(0);
            sets.iter().rfind(|set| set.material == material).is_none_or(|set| set.visible)
                && part_of(&self.mesh, triangle as usize).is_none_or(|part| !hidden_parts.contains(&part))
        })
    }
}

#[cfg(test)]
mod tests {
    use texturecraft_geom::SubMesh;

    use super::*;

    /// Two parts of one name in different materials are two parts: hiding one leaves the other
    #[test]
    fn a_hidden_part_is_named_by_material_and_name() {
        let part = |material| SubMesh { name: "Body".into(), material, start: 0, count: 3 };
        let hidden = BTreeSet::from([(0, "Body".to_string())]);

        assert!(part_is_hidden(&hidden, &part(0)));
        assert!(!part_is_hidden(&hidden, &part(1)));
    }
}
