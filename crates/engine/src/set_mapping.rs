//! Match texture sets to mesh materials without moving the layer stacks or their pixels.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use texturecraft_core::{Project, TextureSet};
use texturecraft_geom::Mesh;

use crate::commands::bad;
use crate::session::{check_size, detect_uv_tiles};
use crate::{EngineError, Result, Session, SessionLog};

const COMMAND: &str = "textureSet.reassign";

fn material_name(mesh: &Mesh, material: usize) -> &str {
    mesh.materials.get(material).map_or("Default", String::as_str)
}

/// A repeated name has no unique index
fn names(mesh: &Mesh) -> BTreeMap<&str, Option<usize>> {
    let mut names = BTreeMap::new();
    for material in 0..mesh.materials.len().max(1) {
        let name = material_name(mesh, material);
        names.entry(name).and_modify(|index| *index = None).or_insert(Some(material));
    }
    names
}

fn assign(set: &mut TextureSet, index: usize, mesh: &Mesh, material: Option<usize>) {
    if let Some(material) = material {
        set.material = material;
        set.unused_material = None;
        set.set_aside = false;
    } else {
        if set.unused_material.is_none() {
            set.unused_material = Some(material_name(mesh, set.material).to_owned());
            set.set_aside = true;
        }
        set.material = mesh.materials.len().max(1) + index;
    }
}

pub(crate) fn match_materials(project: &mut Project, old: &Mesh, new: &Mesh, log: &mut SessionLog) -> Result<Vec<String>> {
    let old_names = names(old);
    let new_names = names(new);
    let count = new.materials.len().max(1);
    let mut taken = vec![false; count];
    let mut matches = vec![None; project.texture_sets.len()];

    // Reserve unique matches before a positional fallback can take their place
    for (index, set) in project.texture_sets.iter().enumerate() {
        let name = material_name(old, set.material);
        if set.unused_material.is_none()
            && !name.trim().is_empty()
            && matches!(old_names.get(name), Some(Some(_)))
            && let Some(&Some(material)) = new_names.get(name)
            && !taken[material]
        {
            matches[index] = Some(material);
            taken[material] = true;
        }
    }

    for (index, set) in project.texture_sets.iter().enumerate() {
        // A material that disappeared on an earlier import may have returned
        if let Some(name) = set.unused_material.as_deref()
            && !set.set_aside
            && !name.trim().is_empty()
            && let Some(&Some(material)) = new_names.get(name)
            && !taken[material]
        {
            matches[index] = Some(material);
            taken[material] = true;
        }
    }

    for (index, set) in project.texture_sets.iter().enumerate() {
        if set.unused_material.is_some() || matches[index].is_some() || set.material >= count || taken[set.material] {
            continue;
        }

        let from = material_name(old, set.material);
        let to = material_name(new, set.material);
        if from.trim().is_empty() || to.trim().is_empty() || old_names.get(from) == Some(&None) || new_names.get(to) == Some(&None) {
            matches[index] = Some(set.material);
            taken[set.material] = true;
        }
    }

    let mut unassigned = Vec::new();
    for (index, set) in project.texture_sets.iter_mut().enumerate() {
        if matches[index].is_none() && set.unused_material.is_none() {
            unassigned.push(set.name.clone());
            set.unused_material = Some(material_name(old, set.material).to_owned());
        }
        assign(set, index, new, matches[index]);
    }

    if !unassigned.is_empty() {
        log.warn(
            "Importer",
            format!(
                "Texture sets without a matching material: {}. Older versions cannot open projects with unused texture sets. Save a separate copy.",
                unassigned.join(", ")
            ),
        );
    }

    let resolution = project.texture_set(0)?.resolution;
    for (material, used) in taken.into_iter().enumerate() {
        if !used {
            let mut set = TextureSet::new(material_name(new, material), material, resolution);
            set.uv_tiles = detect_uv_tiles(new, material, None, log).map_err(EngineError::Other)?;
            check_size(&set)?;
            project.texture_sets.push(set);
        }
    }
    Ok(unassigned)
}

/// Validate the whole mapping before touching any layers. Every material needs exactly one set.
pub(crate) fn reassign(session: &mut Session, params: &Value) -> Result<Value> {
    session.refuse_while_baking()?;
    if session.stroke_active() {
        return Err(bad(COMMAND, "finish painting before reassigning texture sets"));
    }

    let count = session.mesh.materials.len().max(1);
    let mut assignments = vec![None; session.set_count()];
    let sets = params["sets"].as_array().filter(|sets| sets.len() == count).ok_or_else(|| bad(COMMAND, "provide one set per material"))?;
    let parse = |value: &Value| {
        value.as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| *n < session.set_count()).ok_or_else(|| bad(COMMAND, "invalid texture set index"))
    };
    for (material, value) in sets.iter().enumerate() {
        if assignments[parse(value)?].replace(material).is_some() {
            return Err(bad(COMMAND, "a texture set cannot be assigned twice"));
        }
    }
    let mut deleted = BTreeSet::new();
    if let Some(delete) = params.get("delete") {
        for value in delete.as_array().ok_or_else(|| bad(COMMAND, "delete must be a list of unused texture sets"))? {
            let index = parse(value)?;
            if assignments[index].is_some() || !deleted.insert(index) {
                return Err(bad(COMMAND, "only unused texture sets can be deleted, once each"));
            }
        }
    }

    if !deleted.is_empty() || params.get("expectedLayout").is_some() {
        let expected = params["expectedLayout"].as_str().ok_or_else(|| bad(COMMAND, "provide expectedLayout from textureSet.list before deleting sets"))?;
        if expected != session.assignment_layout() {
            return Err(bad(COMMAND, "the project changed, read textureSet.list and review the assignment again"));
        }
    }

    if deleted.is_empty()
        && session.doc.project.texture_sets.iter().enumerate().all(|(index, set)| assignments[index] == set.unused_material.is_none().then_some(set.material))
    {
        return Ok(crate::inspect::texture_sets(session));
    }

    // The next drag preview can restore the entire document from before the fill.
    if session.polygon_fill_drag.is_some() {
        return Err(bad(COMMAND, "finish the polygon fill before reassigning texture sets"));
    }

    session.finish_path()?;
    session.edit("Reassign texture sets", |session| {
        if !deleted.is_empty() {
            let before = session.doc.clone();
            for &index in &deleted {
                for layer in &before.project.texture_set(index)?.stack {
                    session.doc.project.remove_layer(*layer)?;
                }
            }
            crate::instance_cmds::detach_orphans(session, &before)?;
        }

        let doc = &mut session.doc;
        let mut old_to_new = BTreeMap::new();
        for (index, mut set) in std::mem::take(&mut doc.project.texture_sets).into_iter().enumerate() {
            if !deleted.contains(&index) {
                let new_index = doc.project.texture_sets.len();
                old_to_new.insert(index, new_index);
                assign(&mut set, new_index, &session.mesh, assignments[index]);
                doc.project.texture_sets.push(set);
            }
        }

        if !deleted.is_empty() {
            doc.set_origins = old_to_new.keys().filter_map(|&index| doc.set_origins.get(index).copied()).collect();
            for source in doc.project.resource_sources.values_mut() {
                if let Some(mut slot) = source.mesh_map {
                    source.mesh_map = old_to_new.get(&slot.texture_set).map(|&index| {
                        slot.texture_set = index;
                        slot
                    });
                }
            }
            doc.baked = std::mem::take(&mut doc.baked).into_iter().filter_map(|(i, maps)| Some((*old_to_new.get(&i)?, maps))).collect();
            doc.bake_paint =
                std::mem::take(&mut doc.bake_paint).into_iter().filter_map(|((i, kind), paint)| Some(((*old_to_new.get(&i)?, kind), paint))).collect();
            doc.painted_regions = std::mem::take(&mut doc.painted_regions).into_iter().filter_map(|(i, region)| Some((*old_to_new.get(&i)?, region))).collect();
        }
        Ok(())
    })?;
    Ok(crate::inspect::texture_sets(session))
}

impl Session {
    /// A process-local token for the inspected assignment, including edits to the stacks at risk
    pub fn assignment_layout(&self) -> String {
        use std::collections::hash_map::RandomState;
        use std::hash::BuildHasher;
        use std::sync::OnceLock;

        static KEYS: OnceLock<RandomState> = OnceLock::new();
        let token = KEYS.get_or_init(RandomState::new).hash_one((self.mesh_id, self.save_revision));
        format!("{token:016x}")
    }

    /// Applying a deletion, undoing it or redoing it shifts the indexes of the surviving stacks
    pub(crate) fn follow_assignments(&mut self, before: &crate::session::Document) {
        let sets = &self.doc.project.texture_sets;
        if sets.len() != before.project.texture_sets.len() {
            let destination = |index: usize| self.doc.set_origins.binary_search(before.set_origins.get(index)?).ok();
            if let Some(active) = destination(self.active_set) {
                self.active_set = active;
            } else {
                self.active_set = 0;
                self.target = crate::StackTarget::Content;
            }
            self.selected = std::mem::take(&mut self.selected)
                .into_iter()
                .filter_map(|(i, layer)| {
                    let set = destination(i)?;
                    if self.doc.project.layers.contains_key(&layer) {
                        return Some((set, layer));
                    }

                    // An instance and its detached copy exchange places on undo and redo
                    let (_, parent, position) = before.project.locate(layer)?;
                    let rows = match parent {
                        Some(group) => self.doc.project.layers.get(&group)?.children(),
                        None => &sets.get(set)?.stack,
                    };
                    Some((set, *rows.get(position)?))
                })
                .collect();
            self.quick_mask.masks = std::mem::take(&mut self.quick_mask.masks).into_iter().filter_map(|(i, mask)| Some((destination(i)?, mask))).collect();
            self.quick_mask.revision = self.quick_mask.revision.wrapping_add(1);
            self.multi.clear();
            self.solo = self.solo.filter(|solo| self.doc.project.layers.contains_key(&solo.layer));
        }

        if sets.get(self.active_set).is_none_or(|set| set.unused_material.is_some()) {
            self.active_set = sets.iter().position(|set| set.unused_material.is_none()).unwrap_or_default();
            self.target = crate::StackTarget::Content;
        }
        self.tool.clone_source = None;
    }
}
