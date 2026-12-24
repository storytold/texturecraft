//! Live image resources derived from baked mesh maps in [`crate::Document::baked`]

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::{Arc, Weak};

use texturecraft_compose::ImageRes;
use texturecraft_core::{BakedMap, Project, TileGrid};

use crate::baked_map_transitions::BakedMapTransitions;
use crate::session::Document;
use crate::tiled_replacement::TiledReplacement;
use crate::{EngineError, Result, Session};

/// A baked mesh map currently exposed in [`Session::images`] under its resource name
#[derive(Clone, Debug)]
pub(crate) struct BakedImageEntry {
    pub texture_set: usize,
    pub map: BakedMap,
    pub width: u32,
    pub height: u32,
    pub bytes: usize,
    /// UV tile layout the decoded per-tile slices were built for (empty for single-tile sets)
    pub uv_tiles: Vec<u32>,
    /// Weak pointer to the baked buffer so unchanged maps keep their [`ImageRes`]
    pub source: Weak<Vec<f32>>,
    /// Weak pointer to the decoded [`ImageRes`] so stale baked entries do not evict user imports
    pub image: Weak<ImageRes>,
}

/// Whether `(texture_set, map)` already comes from an imported image resource file
fn is_imported_mesh_map(project: &Project, texture_set: usize, map: BakedMap) -> bool {
    project.resource_sources.values().any(|source| source.mesh_map.is_some_and(|slot| slot.texture_set == texture_set && slot.map == map))
}

/// Disambiguate a baked map name without slicing inside multi-byte UTF-8 characters
fn unique_baked_name(base: String, taken: impl Fn(&str) -> bool) -> String {
    if !taken(&base) {
        return base;
    }

    let mut index = 2;
    loop {
        let candidate = format!("{index}_{base}");
        if !taken(&candidate) {
            return candidate;
        }

        index += 1;
    }
}

/// The resource names assigned to every baked mesh map in `doc` that is not backed by an imported file
pub(crate) fn baked_map_names(doc: &Document) -> Vec<(String, usize, BakedMap)> {
    let mut names = Vec::new();
    let mut used = HashSet::new();

    for (texture_set, set) in doc.project.texture_sets.iter().enumerate() {
        let Some(baked) = doc.baked.get(&texture_set) else { continue };
        if baked.resolution == 0 {
            continue;
        }

        for (&map, data) in &baked.maps {
            if baked.height(map) == 0 || data.is_empty() || is_imported_mesh_map(&doc.project, texture_set, map) {
                continue;
            }

            let base = format!("{}_{}", set.name, map.id());
            let name = unique_baked_name(base, |candidate| {
                doc.resources.contains_key(candidate) || used.contains(candidate) || crate::fill_alpha::library_alpha_of(candidate).is_some()
            });
            used.insert(name.clone());
            names.push((name, texture_set, map));
        }
    }

    names
}

/// Imported image resources currently linked to mesh map `(texture_set, map)`, by UDIM tile, when the slot has pixels
fn imported_mesh_map_resources(doc: &Document, texture_set: usize, map: BakedMap) -> Option<BTreeMap<u32, String>> {
    let baked = doc.baked.get(&texture_set)?;
    if baked.resolution == 0 || baked.height(map) == 0 || baked.maps.get(&map).is_none_or(|data| data.is_empty()) {
        return None;
    }

    let tiles: BTreeMap<u32, String> = doc
        .project
        .resource_sources
        .iter()
        .filter_map(|(name, source)| {
            let slot = source.mesh_map?;
            (slot.texture_set == texture_set && slot.map == map && doc.resources.contains_key(name)).then(|| (slot.tile, name.clone()))
        })
        .collect();
    (!tiles.is_empty()).then_some(tiles)
}

/// How generated baked-map identities changed between `previous` and `current`
pub(crate) fn baked_map_transitions(previous: &Document, current: &Document) -> BakedMapTransitions {
    let previous_names = baked_map_names(previous);
    if previous_names.is_empty() {
        return BakedMapTransitions::default();
    }

    let current_by_slot: BTreeMap<(usize, BakedMap), String> =
        baked_map_names(current).into_iter().map(|(name, texture_set, map)| ((texture_set, map), name)).collect();

    let mut transitions = BakedMapTransitions::default();
    for (old_name, texture_set, map) in previous_names {
        if let Some(new_name) = current_by_slot.get(&(texture_set, map)) {
            if new_name != &old_name {
                transitions.renames.insert(old_name, new_name.clone());
            }
        } else if let Some(imported) = imported_mesh_map_resources(current, texture_set, map) {
            if imported.len() == 1 {
                if let Some(new_name) = imported.into_values().next()
                    && new_name != old_name
                {
                    transitions.renames.insert(old_name, new_name);
                }
            } else {
                transitions.tiled_replacements.insert(old_name, TiledReplacement { texture_set, map, tiles: imported });
            }
        } else {
            transitions.removed.insert(old_name);
        }
    }

    // Deleted imported resources whose names a surviving baked map took over must not silently bind to that baked map
    for taken_name in transitions.renames.values() {
        if let Some(previous_bytes) = previous.resources.get(taken_name)
            && !current.resources.contains_key(taken_name)
            && !current.resources.values().any(|current_bytes| Arc::ptr_eq(current_bytes, previous_bytes))
        {
            transitions.removed.insert(taken_name.clone());
        }
    }

    transitions
}

/// Choose the unique, sanitized resource name used to preserve a whole-atlas baked map during a tiled replacement
fn preserved_atlas_name(old_name: &str, current_baked: &HashSet<String>, remaining: &HashSet<String>, is_taken: impl Fn(&str) -> bool) -> String {
    let sanitized = texturecraft_formats::sanitize_resource_name(old_name);
    crate::resource_cmds::unique_resource_name(sanitized, |candidate| {
        is_taken(candidate)
            || current_baked.contains(candidate)
            || (candidate != old_name && remaining.contains(candidate))
            || crate::fill_alpha::library_alpha_of(candidate).is_some()
    })
}

/// Slice a uniform multi-tile bake atlas into one [`ImageRes`] per UDIM tile in `uv_tiles`
fn slice_baked_tiles(width: u32, height: u32, rgba: &[[f32; 4]], grid: TileGrid, uv_tiles: &[u32]) -> Option<BTreeMap<u32, Arc<ImageRes>>> {
    if grid.cols <= 1 && grid.rows <= 1 {
        return Some(BTreeMap::new());
    }

    if !width.is_multiple_of(grid.cols) || !height.is_multiple_of(grid.rows) {
        return Some(BTreeMap::new());
    }

    let tile_width = width / grid.cols;
    let tile_height = height / grid.rows;
    let tile_texels = usize::try_from(tile_width).ok()?.checked_mul(usize::try_from(tile_height).ok()?)?;
    if tile_texels == 0 {
        return Some(BTreeMap::new());
    }

    let atlas_width = usize::try_from(width).ok()?;
    let block_width = usize::try_from(tile_width).ok()?;
    let block_height = usize::try_from(tile_height).ok()?;
    let mut tiles = BTreeMap::new();
    for &udim in uv_tiles {
        let Some((block_column, block_row)) = grid.block(udim) else { continue };
        let origin_x = usize::try_from(block_column).ok()?.checked_mul(block_width)?;
        let origin_y = usize::try_from(block_row).ok()?.checked_mul(block_height)?;
        let mut tile_rgba = Vec::new();
        tile_rgba.try_reserve_exact(tile_texels).ok()?;
        for row in 0..block_height {
            let start = (origin_y + row).checked_mul(atlas_width)?.checked_add(origin_x)?;
            let end = start.checked_add(block_width)?;
            tile_rgba.extend_from_slice(rgba.get(start..end)?);
        }
        tiles.insert(udim, Arc::new(ImageRes::new(tile_width, tile_height, tile_rgba, true)));
    }

    Some(tiles)
}

/// Expand a baked 1- or 3-component float map into a decoded [`ImageRes`], attaching per-tile UDIM slices when `tile_layout` covers multiple tiles
fn baked_map_to_image(width: u32, height: u32, components: usize, data: &[f32], tile_layout: Option<(TileGrid, &[u32])>) -> Option<Arc<ImageRes>> {
    let texel_count = usize::try_from(width).ok()?.checked_mul(usize::try_from(height).ok()?)?;
    if texel_count == 0 || data.len() < texel_count.checked_mul(components)? {
        return None;
    }

    let mut rgba = Vec::new();
    rgba.try_reserve_exact(texel_count).ok()?;
    if components == 3 {
        for texel in data[..texel_count * 3].as_chunks::<3>().0 {
            rgba.push([texel[0], texel[1], texel[2], 1.0]);
        }
    } else {
        for &value in &data[..texel_count] {
            rgba.push([value, value, value, 1.0]);
        }
    }

    let tiles = match tile_layout {
        Some((grid, uv_tiles)) => slice_baked_tiles(width, height, &rgba, grid, uv_tiles)?,
        None => BTreeMap::new(),
    };

    // Stored data maps display as-is in previews, 2D/3D image views and BaseColor fills, and stay out of HDR environments
    Some(Arc::new(ImageRes::new(width, height, rgba, true).with_tiles(tiles)))
}

fn same_baked_buffer(previous: &BakedImageEntry, width: u32, height: u32, uv_tiles: &[u32], data: &Arc<Vec<f32>>) -> bool {
    previous.width == width
        && previous.height == height
        && previous.uv_tiles == uv_tiles
        && previous.source.upgrade().is_some_and(|existing| Arc::ptr_eq(&existing, data))
}

impl Session {
    /// Decoded project image resource names in display order (imported images and baked mesh maps)
    pub fn image_resource_names(&self) -> Vec<String> {
        let names: BTreeSet<&str> =
            self.doc.resources.keys().chain(self.baked_images.keys()).filter(|name| self.images.contains_key(name.as_str())).map(String::as_str).collect();
        names.into_iter().map(str::to_owned).collect()
    }

    /// Whether `name` is a live resource derived from a baked mesh map
    pub fn is_baked_map_resource(&self, name: &str) -> bool {
        self.baked_images.contains_key(name)
    }

    /// The live resource name of texture set `texture_set`'s baked `map`, if exposed as a resource
    pub fn baked_map_resource_name(&self, texture_set: usize, map: BakedMap) -> Option<&str> {
        self.baked_images.iter().find_map(|(name, entry)| (entry.texture_set == texture_set && entry.map == map).then_some(name.as_str()))
    }

    /// Encode baked mesh map resource `name` as a 16-bit PNG, or `None` when `name` is not a baked map resource
    pub(crate) fn baked_map_png(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let Some(entry) = self.baked_images.get(name) else { return Ok(None) };
        let Some(baked) = self.doc.baked.get(&entry.texture_set) else { return Ok(None) };
        let Some(data) = baked.maps.get(&entry.map) else { return Ok(None) };
        let png = texturecraft_formats::mcmat::mesh_map_png(baked.resolution, entry.map.components(), data)
            .map_err(|error| EngineError::Other(format!("cannot encode {name}: {error}")))?;
        Ok(Some(png))
    }

    /// Keep [`Session::images`] and [`Session::baked_images`] synchronized with [`Document::baked`].
    /// Returns `(removed_or_replaced, added_names, changed_names)` for cache invalidation.
    pub(crate) fn sync_baked_images(&mut self) -> (bool, Vec<String>, HashSet<String>) {
        let desired = baked_map_names(&self.doc);
        let mut next_entries = BTreeMap::new();
        let mut next_images = Vec::new();
        let mut removed_or_replaced = false;
        let mut added = Vec::new();
        let mut changed = HashSet::new();

        for (name, texture_set, map) in desired {
            let Some(baked) = self.doc.baked.get(&texture_set) else { continue };
            let Some(data) = baked.maps.get(&map) else { continue };
            let height = baked.height(map);
            let set = self.doc.project.texture_sets.get(texture_set);
            let uv_tiles = set.map(|set| set.uv_tiles.as_slice()).unwrap_or_default();
            let tile_layout = set.and_then(|set| set.tile_grid().map(|grid| (grid, set.uv_tiles.as_slice())));

            if let Some(previous) = self.baked_images.get(&name)
                && same_baked_buffer(previous, baked.resolution, height, uv_tiles, data)
                && previous.image.upgrade().is_some_and(|existing| self.images.get(&name).is_some_and(|current| Arc::ptr_eq(current, &existing)))
            {
                next_entries.insert(name, BakedImageEntry { texture_set, map, ..previous.clone() });
                continue;
            }

            // Reuse the decoded buffer when a texture set rename or collision change moved the same baked map under a new name
            let moved_image = self
                .baked_images
                .values()
                .find_map(|previous| same_baked_buffer(previous, baked.resolution, height, uv_tiles, data).then(|| previous.image.upgrade()).flatten());
            let image = match moved_image {
                Some(existing) => Some(existing),
                None => baked_map_to_image(baked.resolution, height, map.components(), data, tile_layout),
            };
            let Some(image) = image else {
                self.log.warn(crate::log::LIBRARY_SOURCE, format!("baked map resource {name}: out of memory"));
                continue;
            };

            if self.baked_images.contains_key(&name) {
                removed_or_replaced = true;
            } else {
                added.push(name.clone());
            }
            changed.insert(name.clone());

            next_entries.insert(
                name.clone(),
                BakedImageEntry {
                    texture_set,
                    map,
                    width: baked.resolution,
                    height,
                    bytes: data.len().saturating_mul(std::mem::size_of::<f32>()),
                    uv_tiles: uv_tiles.to_vec(),
                    source: Arc::downgrade(data),
                    image: Arc::downgrade(&image),
                },
            );
            next_images.push((name, image));
        }

        // Drop stale baked entries without removing decoded user resources already stored under `old_name`
        for (old_name, old_entry) in &self.baked_images {
            if !next_entries.contains_key(old_name) {
                removed_or_replaced = true;
                changed.insert(old_name.clone());
                let still_baked_image =
                    old_entry.image.upgrade().is_some_and(|baked_image| self.images.get(old_name).is_some_and(|current| Arc::ptr_eq(current, &baked_image)));
                if !self.doc.resources.contains_key(old_name) || still_baked_image {
                    self.images.remove(old_name);
                }
            }
        }

        for (name, image) in next_images {
            self.images.insert(name, image);
        }

        self.baked_images = next_entries;
        (removed_or_replaced, added, changed)
    }

    /// Image names currently held by live tool or viewport selections
    fn live_selected_images(&self) -> impl Iterator<Item = &str> {
        self.tool
            .stencil
            .as_ref()
            .map(|stencil| stencil.image.as_str())
            .into_iter()
            .chain(self.tool.brush.alpha_image.as_deref())
            .chain(self.tool.mask_image.as_deref())
            .chain((self.view == crate::ViewMode::Image).then_some(self.view_image.as_deref()).flatten())
    }

    /// Retarget every project reference whose baked-map resource identity was replaced, removed or renamed between `previous` and `self.doc`
    pub(crate) fn retarget_baked_map_references(&mut self, previous: &Document) {
        let mut transitions = baked_map_transitions(previous, &self.doc);

        // Upgrade owning-set UV-tiled references to ImageTiles; preserve a whole-atlas resource for any other consumer or live selection that still reads the atlas
        if !transitions.tiled_replacements.is_empty() {
            crate::resource_cmds::replace_with_tiled_references(&mut self.doc.project, &transitions.tiled_replacements);

            let remaining: HashSet<String> =
                crate::resource_cmds::project_images(&self.doc.project).into_iter().chain(self.live_selected_images().map(str::to_owned)).collect();
            let current_baked: HashSet<String> = baked_map_names(&self.doc).into_iter().map(|(name, _, _)| name).collect();
            for (old_name, replacement) in &transitions.tiled_replacements {
                if !remaining.contains(old_name) {
                    transitions.removed.insert(old_name.clone());
                    continue;
                }

                let preserved = self.doc.baked.get(&replacement.texture_set).and_then(|baked| {
                    let data = baked.maps.get(&replacement.map)?;
                    let height = baked.height(replacement.map);
                    let limit = texturecraft_formats::MAX_IMAGE_SIZE;
                    if baked.resolution == 0 || height == 0 || baked.resolution > limit || height > limit {
                        return None;
                    }

                    texturecraft_formats::mcmat::mesh_map_png(baked.resolution, replacement.map.components(), data).ok()
                });
                if let Some(png) = preserved {
                    let saved_name = preserved_atlas_name(old_name, &current_baked, &remaining, |candidate| self.doc.resources.contains_key(candidate));
                    self.doc.resources.insert(saved_name.clone(), Arc::new(png));
                    self.doc.preserved_atlases.insert((replacement.texture_set, replacement.map), saved_name.clone());
                    if saved_name != *old_name {
                        transitions.renames.insert(old_name.clone(), saved_name);
                    }
                } else {
                    transitions.removed.insert(old_name.clone());
                }
            }
        }

        let mut preserved_atlases = std::mem::take(&mut self.doc.preserved_atlases);
        preserved_atlases.retain(|&(texture_set, map), saved_name| {
            self.doc.resources.contains_key(saved_name) && imported_mesh_map_resources(&self.doc, texture_set, map).is_some_and(|tiles| tiles.len() > 1)
        });
        self.doc.preserved_atlases = preserved_atlases;

        if !transitions.removed.is_empty() {
            crate::resource_cmds::clear_references(&mut self.doc.project, |name| transitions.removed.contains(name));
        }

        if !transitions.renames.is_empty() {
            crate::resource_cmds::rename_references_with(&mut self.doc.project, |name| transitions.renames.get(name).map(String::as_str));
        }
    }

    /// Point tool image selections at renamed baked maps and renamed imported resources, and clear removed ones, in one non-cascading pass
    pub(crate) fn follow_renamed_baked_resources(&mut self, other: &Document) {
        if self.tool.stencil.is_none() && self.tool.brush.alpha_image.is_none() && self.tool.mask_image.is_none() && self.view_image.is_none() {
            return;
        }

        let mut transitions = baked_map_transitions(other, &self.doc);
        for (old_name, replacement) in &transitions.tiled_replacements {
            if let Some(saved_name) = self
                .doc
                .preserved_atlases
                .get(&(replacement.texture_set, replacement.map))
                .filter(|saved_name| self.doc.resources.contains_key(saved_name.as_str()))
            {
                if saved_name != old_name {
                    transitions.renames.insert(old_name.clone(), saved_name.clone());
                }
            } else {
                transitions.removed.insert(old_name.clone());
            }
        }

        // Undoing a mesh map import moves tool selections back from the removed imported or preserved resource to the restored generated map
        for (new_name, texture_set, map) in baked_map_names(&self.doc) {
            if let Some(imported) = imported_mesh_map_resources(other, texture_set, map) {
                if imported.len() > 1 {
                    if let Some(saved_name) =
                        other.preserved_atlases.get(&(texture_set, map)).filter(|saved_name| !self.doc.resources.contains_key(saved_name.as_str()))
                        && saved_name != &new_name
                    {
                        transitions.renames.entry(saved_name.clone()).or_insert(new_name);
                    }
                } else if let Some(old_imported) = imported.into_values().next()
                    && !self.doc.resources.contains_key(&old_imported)
                {
                    transitions.renames.entry(old_imported).or_insert(new_name);
                }
            }
        }

        // `None`: keep as is, `Some(Some(next))`: rename, `Some(None)`: clear
        let resolve = |name: &str| -> Option<Option<String>> {
            // Baked map names and imported resource names are disjoint in `other`
            if let Some(new_name) = transitions.renames.get(name) {
                return Some(Some(new_name.clone()));
            }

            if !self.doc.resources.contains_key(name)
                && let Some(bytes) = other.resources.get(name)
                && let Some((here, _)) = self.doc.resources.iter().find(|(_, here)| Arc::ptr_eq(here, bytes))
            {
                return Some(Some(here.clone()));
            }

            if transitions.removed.contains(name) {
                return Some(None);
            }

            None
        };

        let next_stencil = self.tool.stencil.as_ref().and_then(|stencil| resolve(&stencil.image));
        let next_alpha = self.tool.brush.alpha_image.as_deref().and_then(resolve);
        let next_mask = self.tool.mask_image.as_deref().and_then(resolve);
        let next_view = self.view_image.as_deref().and_then(resolve);

        match next_stencil {
            Some(Some(next)) => {
                if let Some(stencil) = &mut self.tool.stencil {
                    stencil.image = next;
                }
            }
            Some(None) => {
                if let Some(cleared) = self.tool.stencil.take() {
                    self.tool.stencil_look = cleared.look();
                }
            }
            None => {}
        }

        if let Some(next) = next_alpha {
            self.tool.brush.alpha_image = next;
        }
        if let Some(next) = next_mask {
            self.tool.mask_image = next;
        }

        match next_view {
            Some(Some(next)) => self.view_image = Some(next),
            Some(None) => {
                self.view_image = None;
                if self.view == crate::ViewMode::Image {
                    self.view = crate::ViewMode::Material;
                }
            }
            None => {}
        }
    }
}
