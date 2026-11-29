//! Mesh map slots of the Texture Set Settings: use an image resource as a mesh map (baked in
//! another app, or edited by hand) instead of baking it, or clear a slot; and a layer from the
//! baked Color Map.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};
use texturecraft_compose::{ImageRes, ImageStore};
use texturecraft_core::{BakedMap, Channel, Fill, Layer, LayerKind, MAX_RESOLUTION, Project, Sampling, Source, UDIM_RANGE};
use texturecraft_texel::to_u16;

use crate::commands::{CommandSpec, always, bad, strp};
use crate::set_cmds::ts_param;
use crate::{Result, Session, cmd};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "textureSet.meshMap.set",
            "Use image as mesh map",
            [],
            None,
            "{ts?, map: mesh map id (normal, ambientOcclusion, curvature, id, height…), image: resource name} → {map, resolution} — resampled to the size of the set's other mesh maps (or its bake size); a normal or bent normal map is read in the project's normal format. A UV-tiled set takes one image per tile, named alike with the tile number (`image: \"ao.1001.png\"` finds ao.1002.png…)",
            always,
            set
        ),
        cmd!("textureSet.meshMap.clear", "Clear mesh map", [], None, "{ts?, map}", always, clear),
        cmd!(
            "layer.add.colorMap",
            "Add layer from color map",
            [],
            None,
            "{} → {layer, image, opaque} — a fill layer on Base color from the active texture set's baked Color Map, its alpha the Opacity map: transparent where the bake reached no high poly (`opaque: true` when Opacity is not baked). The image stays in the project as a 16-bit RGBA PNG resource (`resource.export` writes it out)",
            has_color_map,
            add_color_map_layer
        ),
    ]
}

/// Whether the active texture set has a baked Color Map a layer can be made from
fn has_color_map(session: &Session) -> std::result::Result<(), String> {
    let texture_set = session.ts();
    let set = session.doc.project.texture_set(texture_set).map_err(|error| error.to_string())?;
    if set.tile_grid().is_some() {
        return Err("a UV-tiled texture set's Color Map cannot become a layer yet".into());
    }
    if !session.doc.baked.get(&texture_set).is_some_and(|baked| baked.maps.contains_key(&BakedMap::ColorMap)) {
        return Err("bake the Color Map first".into());
    }
    Ok(())
}

fn add_color_map_layer(session: &mut Session, _: &Value) -> Result<Value> {
    const CMD: &str = "layer.add.colorMap";
    has_color_map(session).map_err(|reason| bad(CMD, reason))?;

    let texture_set = session.ts();
    let baked = session.doc.baked.get(&texture_set).ok_or_else(|| bad(CMD, "bake the Color Map first"))?;
    let color = baked.maps.get(&BakedMap::ColorMap).cloned().ok_or_else(|| bad(CMD, "bake the Color Map first"))?;
    let opacity = baked.maps.get(&BakedMap::Opacity).cloned();
    let (width, height) = (baked.resolution, baked.height(BakedMap::ColorMap));
    let texels = width as usize * height as usize;
    if texels == 0 || color.len() < texels * 3 || opacity.as_ref().is_some_and(|opacity| opacity.len() < texels) {
        return Err(bad(CMD, "the baked Color Map is incomplete: bake it again"));
    }

    // The map is stored sRGB, as the image holds it; Opacity is the alpha
    let alpha = |texel: usize| opacity.as_ref().and_then(|opacity| opacity.get(texel)).copied().unwrap_or(1.0);
    let mut rgba = Vec::new();
    rgba.try_reserve_exact(texels * 4).map_err(|error| bad(CMD, error.to_string()))?;
    for (texel, [red, green, blue]) in color.as_chunks::<3>().0.iter().take(texels).enumerate() {
        rgba.extend([*red, *green, *blue, alpha(texel)].map(|value| to_u16(value.clamp(0.0, 1.0))));
    }
    let (png, image) = texturecraft_formats::rgba16_resource(width, height, &rgba).map_err(|error| bad(CMD, error.to_string()))?;

    let file_name = format!("{} color map.png", session.doc.project.texture_set(texture_set)?.name);
    let layer_name = session.doc.project.next_layer_name(texture_set, "Color Map");
    let (layer, name) = session.edit("Add color map layer", |session| {
        let name = session.add_image_resource_bytes(&file_name, png)?;
        let mut fill = Fill { sampling: Sampling { alpha_coverage: true, ..Sampling::default() }, ..Fill::default() };
        fill.sources.insert(Channel::BaseColor, Source::image(name.clone()));
        let id = session.doc.project.alloc_id();
        let layer = crate::layer_cmds::insert_selected(session, Layer::new(id, layer_name, LayerKind::Fill(fill), &[Channel::BaseColor]))?;
        Ok((layer, name))
    })?;

    // Cache the decoded image only after the undoable document edit succeeds
    session.images.insert(name.clone(), crate::resource_cmds::decoded(image));
    Ok(json!({ "layer": layer.0, "image": name, "opaque": opacity.is_none() }))
}

fn map_param(p: &Value, cmd: &str) -> Result<BakedMap> {
    let id = strp(p, "map").ok_or_else(|| bad(cmd, "`map` is required"))?;
    BakedMap::parse(id).ok_or_else(|| bad(cmd, format!("unknown mesh map `{id}`")))
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "textureSet.meshMap.set";
    let ts = ts_param(s, p, CMD)?;
    let map = map_param(p, CMD)?;
    let name = strp(p, "image").ok_or_else(|| bad(CMD, "`image` (an image resource name) is required"))?;
    let image = s.images.get(name).cloned().ok_or_else(|| bad(CMD, format!("no image resource `{name}`")))?;
    let texture_set = s.doc.project.texture_set(ts)?;
    let images = match texture_set.tile_grid() {
        Some(_) => tile_images(&s.images, CMD, name, &texture_set.uv_tiles)?,
        None => BTreeMap::from([(FIRST_TILE, image)]),
    };

    let resolution = s.edit("Use image as mesh map", |s| {
        let resolution = use_images(s, CMD, ts, map, &images)?;
        detach_imported_sources(&mut s.doc.project, ts, |previous| previous == map);
        Ok(resolution)
    })?;

    Ok(json!({ "map": map.id(), "resolution": resolution }))
}

/// A bake, a manual assignment or a clear ends the import link but keeps the image resource
pub(crate) fn detach_imported_sources(project: &mut Project, texture_set: usize, replaced: impl Fn(BakedMap) -> bool) {
    for source in project.resource_sources.values_mut() {
        if source.mesh_map.is_some_and(|slot| slot.texture_set == texture_set && replaced(slot.map)) {
            source.mesh_map = None;
        }
    }
}

/// The tile number a set without UV tiles keys its one image by
pub(crate) const FIRST_TILE: u32 = *UDIM_RANGE.start();

/// Use `images` (by UV tile; one at [`FIRST_TILE`] without UV tiles) as mesh map `map` of set `texture_set` in the caller's edit; returns its width
pub(crate) fn use_images(session: &mut Session, command: &str, texture_set: usize, map: BakedMap, images: &BTreeMap<u32, Arc<ImageRes>>) -> Result<u32> {
    let (width, data) = crate::mesh_map_sampler::MeshMapSampler::new(session, command, texture_set, map, images)?.render();

    let entry = session.doc.baked.entry(texture_set).or_default();
    entry.resolution = width;
    entry.maps.insert(map, Arc::new(data));

    let set = session.doc.project.texture_set_mut(texture_set)?;
    set.baked.insert(map);

    // Imported pixels have no bake provenance
    set.bake_sources.remove(&map);

    Ok(width)
}

/// Dimensions shared by imported mesh maps, checked before allocating the resampled pixels
pub(crate) fn image_map_size(s: &Session, cmd: &str, ts: usize) -> Result<(u32, u32)> {
    let texture_set = s.doc.project.texture_set(ts)?;
    let grid = texture_set.tile_grid();

    // Every mesh map of a set shares one size: the other maps', or a bake's (a bake-size block per atlas tile)
    let (columns, rows) = grid.map_or((1, 1), |grid| (grid.cols, grid.rows));
    let (width, height) = match s.doc.baked.get(&ts).filter(|baked| !baked.maps.is_empty()) {
        Some(baked) => (baked.resolution, baked.maps.keys().next().map_or(baked.resolution, |other| baked.height(*other))),
        None => {
            let (width, height) = texture_set.bake.common.output_size();
            (width.saturating_mul(columns), height.saturating_mul(rows))
        }
    };
    let empty = width == 0 || height == 0;
    let too_many_texels = u64::from(width) * u64::from(height) > texturecraft_bake::MAX_TEXELS;
    let too_wide = grid.is_none() && width > MAX_RESOLUTION;
    if empty || too_many_texels || too_wide {
        return Err(bad(cmd, format!("mesh map size {width} × {height} is too large or empty")));
    }

    Ok((width, height))
}

/// The image of every UV tile of a set: `name` with its tile number (`ao.1001.png`) swapped for each tile's
fn tile_images(images: &ImageStore, cmd: &str, name: &str, tiles: &[u32]) -> Result<BTreeMap<u32, Arc<ImageRes>>> {
    let tile_at =
        udim_in(name).ok_or_else(|| bad(cmd, format!("`{name}` names no UV tile: a UV-tiled set takes one image per tile, named like ao.1001.png")))?;
    let (before_tile, after_tile) = (name.get(..tile_at).unwrap_or_default(), name.get(tile_at + 4..).unwrap_or_default());
    tiles
        .iter()
        .map(|&tile| {
            let tile_name = format!("{before_tile}{tile}{after_tile}");
            images.get(&tile_name).cloned().map(|image| (tile, image)).ok_or_else(|| bad(cmd, format!("no image `{tile_name}` for UV tile {tile}")))
        })
        .collect()
}

/// The UV tile number in a file name (`Body_ao.1002.png` → 1002)
pub(crate) fn tile_number(file_name: &str) -> Option<u32> {
    udim_in(file_name).and_then(|at| file_name.get(at..at + 4)).and_then(|digits| digits.parse().ok())
}

/// Where the last UDIM tile number (four digits alone, in [`UDIM_RANGE`]) in `name` starts.
fn udim_in(name: &str) -> Option<usize> {
    let b = name.as_bytes();
    let digit = |i: Option<usize>| i.and_then(|i| b.get(i)).is_some_and(u8::is_ascii_digit);
    (0..b.len().saturating_sub(3)).rev().find(|&i| {
        !digit(i.checked_sub(1)) && !digit(Some(i + 4)) && name.get(i..i + 4).and_then(|d| d.parse::<u32>().ok()).is_some_and(|t| UDIM_RANGE.contains(&t))
    })
}

fn clear(session: &mut Session, params: &Value) -> Result<Value> {
    const COMMAND: &str = "textureSet.meshMap.clear";
    let texture_set = ts_param(session, params, COMMAND)?;
    let map = map_param(params, COMMAND)?;
    if !session.doc.baked.get(&texture_set).is_some_and(|baked| baked.maps.contains_key(&map)) {
        return Err(bad(COMMAND, format!("texture set {texture_set} has no {} map", map.id())));
    }

    session.edit("Clear mesh map", |session| {
        if let Some(baked) = session.doc.baked.get_mut(&texture_set) {
            baked.maps.remove(&map);
        }

        let set = session.doc.project.texture_set_mut(texture_set)?;
        set.baked.remove(&map);
        set.bake_sources.remove(&map);
        detach_imported_sources(&mut session.doc.project, texture_set, |previous| previous == map);

        Ok(())
    })?;

    Ok(Value::Null)
}
