//! UV tile images: files named `name.1001.png` or `name_1001.png` that cover one tile each import as one set, which a fill reads tile by tile

use std::collections::BTreeMap;

use serde_json::{Value, json};
use texturecraft_core::UDIM_RANGE;

use crate::commands::{CommandSpec, always, bad};
use crate::{EngineError, Result, Session, cmd};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "resource.tiles.group",
            "Find UV tile sets",
            [],
            None,
            "{names: [file name]} → {sets: [{name, tiles: {\"1001\": index into names}}], single: [index]} — names like `wood.1001.png` or `wood_1001.png` that differ only by their tile number group into one set when one of them is tile 1001; a year or size in a name alone stays a single image",
            always,
            group
        ),
        cmd!(
            "resource.importTiles",
            "Import UV tiles",
            [],
            None,
            "{files: [{path}], name?} — imports one image per UV tile as one set, in one undo step; the tile number comes from each file's name → {name, tiles: {\"1001\": resource name}}; give a fill the tiles with layer.fill.set {imageTiles}",
            always,
            import_tiles
        ),
    ]
}

/// A set of UV tile files: its name and the position of each tile's file in the names it was found in
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileSet {
    pub name: String,
    pub tiles: BTreeMap<u32, usize>,
}

/// The name before the tile number and the tile number of a file named `stem.1001.ext` or `stem_1001.ext`
pub fn tile_of(file_name: &str) -> Option<(&str, u32)> {
    let base = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    let (before_extension, _) = base.rsplit_once('.')?;
    let split = before_extension.len().checked_sub(4)?;
    let (stem, digits) = (before_extension.get(..split)?, before_extension.get(split..)?);
    let stem = stem.strip_suffix(['.', '_'])?;
    let tile: u32 = digits.parse().ok().filter(|_| digits.bytes().all(|byte| byte.is_ascii_digit()))?;
    (!stem.is_empty() && UDIM_RANGE.contains(&tile)).then_some((stem, tile))
}

/// The UV tile sets among `names`, in the order their first file comes; names that differ only by the tile number (any case) are a set when one is tile 1001
pub fn tile_sets(names: &[&str]) -> Vec<TileSet> {
    let mut sets: Vec<(String, TileSet)> = Vec::new();
    for (index, name) in names.iter().enumerate() {
        let Some((stem, tile)) = tile_of(name) else { continue };

        let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
        let key = format!("{}.{}", stem.to_lowercase(), extension.to_lowercase());
        match sets.iter_mut().find(|(found, _)| *found == key) {
            Some((_, set)) => {
                set.tiles.entry(tile).or_insert(index);
            }
            None => sets.push((key, TileSet { name: stem.to_owned(), tiles: BTreeMap::from([(tile, index)]) })),
        }
    }
    sets.into_iter().map(|(_, set)| set).filter(|set| set.tiles.len() > 1 && set.tiles.contains_key(UDIM_RANGE.start())).collect()
}

impl Session {
    /// Import `files` (file name, bytes), one per UV tile, as one set named `name` or the files' shared name, in one undo step
    pub fn import_tile_set_bytes(&mut self, name: Option<&str>, files: Vec<(String, Vec<u8>)>) -> Result<(String, BTreeMap<u32, String>)> {
        self.import_tile_set_from(name, files, Vec::new())
    }

    /// [`Session::import_tile_set_bytes`] that records each tile's file, `sources` in the order of `files`, so it can be read again
    fn import_tile_set_from(
        &mut self,
        name: Option<&str>,
        files: Vec<(String, Vec<u8>)>,
        sources: Vec<texturecraft_core::ResourceSource>,
    ) -> Result<(String, BTreeMap<u32, String>)> {
        let names: Vec<&str> = files.iter().map(|(file, _)| file.as_str()).collect();
        let mut tiles = BTreeMap::new();
        for (index, file) in names.iter().enumerate() {
            let (_, tile) = tile_of(file).ok_or_else(|| {
                EngineError::Other(format!("{file}: no UV tile number ({} to {}) at the end of its name", UDIM_RANGE.start(), UDIM_RANGE.end()))
            })?;
            if tiles.insert(tile, index).is_some() {
                return Err(EngineError::Other(format!("tile {tile} is given twice")));
            }
        }

        let shared = names.first().and_then(|file| tile_of(file)).map(|(stem, _)| stem.to_owned()).unwrap_or_default();
        let wanted = name.map(str::trim).filter(|name| !name.is_empty()).map_or(shared, str::to_owned);

        let mut files: Vec<Option<(String, Vec<u8>)>> = files.into_iter().map(Some).collect();
        let imported = self.edit("Import UV tiles", |session| {
            let mut imported = BTreeMap::new();
            for (tile, index) in &tiles {
                let Some((file, bytes)) = files.get_mut(*index).and_then(Option::take) else { continue };
                let resource = session.add_image_resource(&file, bytes)?;
                if let Some(source) = sources.get(*index) {
                    session.doc.project.resource_sources.insert(resource.clone(), source.clone());
                }
                imported.insert(*tile, resource);
            }

            let name = free_set_name(&session.doc.project.image_tile_sets, &wanted);
            session.doc.project.image_tile_sets.insert(name.clone(), imported.clone());
            Ok((name, imported))
        });

        // A tile that failed undid the edit, but not the decoded pictures of the tiles before it
        if imported.is_err() {
            self.sync_images();
        }

        imported
    }
}

/// `wanted`, or `wanted 2`, `wanted 3`… when a set already has the name
fn free_set_name(sets: &BTreeMap<String, BTreeMap<u32, String>>, wanted: &str) -> String {
    let wanted = if wanted.is_empty() { "Tiles" } else { wanted };
    (1..).map(|count| if count == 1 { wanted.to_owned() } else { format!("{wanted} {count}") }).find(|name| !sets.contains_key(name)).unwrap_or_default()
}

fn group(_: &mut Session, params: &Value) -> Result<Value> {
    let names: Option<Vec<&str>> = params["names"].as_array().and_then(|names| names.iter().map(Value::as_str).collect());
    let names = names.ok_or_else(|| bad("resource.tiles.group", "`names` is a list of file names"))?;
    let sets = tile_sets(&names);
    let single: Vec<usize> = (0..names.len()).filter(|index| !sets.iter().any(|set| set.tiles.values().any(|tile| tile == index))).collect();
    let sets: Vec<Value> = sets.iter().map(|set| json!({"name": set.name, "tiles": tile_keys(&set.tiles)})).collect();
    Ok(json!({ "sets": sets, "single": single }))
}

/// A tile map with the tile numbers as JSON keys
fn tile_keys<T: serde::Serialize>(tiles: &BTreeMap<u32, T>) -> Value {
    Value::Object(tiles.iter().map(|(tile, value)| (tile.to_string(), json!(value))).collect())
}

#[cfg(not(target_arch = "wasm32"))]
fn import_tiles(session: &mut Session, params: &Value) -> Result<Value> {
    let command = "resource.importTiles";
    let paths: Vec<&str> = params["files"].as_array().into_iter().flatten().filter_map(|file| file["path"].as_str()).collect();
    if paths.len() < 2 {
        return Err(bad(command, "`files` lists two or more {path}"));
    }

    let mut budget = texturecraft_formats::configured_ram_budget();
    let mut files = Vec::with_capacity(paths.len());
    let sources = paths.iter().map(|path| crate::resource_update_cmds::file_source(path)).collect();
    for path in paths {
        let bytes = crate::resource_cmds::read_image_file(command, path, budget)?;
        crate::resource_cmds::check_decode_budget(path, &bytes, budget, 0)?;
        let (_, peak) = texturecraft_formats::image_pixel_bytes(&bytes, 0).map_err(|error| bad(command, format!("{path}: {error}")))?;
        // Every tile stays decoded: the set must fit the budget as a whole
        budget = budget.saturating_sub(peak);
        files.push((path.to_owned(), bytes));
    }

    let (name, tiles) = session.import_tile_set_from(crate::commands::strp(params, "name"), files, sources).map_err(|error| bad(command, error.to_string()))?;
    session.sync_images();
    Ok(json!({ "name": name, "tiles": tile_keys(&tiles) }))
}

#[cfg(target_arch = "wasm32")]
fn import_tiles(_: &mut Session, _: &Value) -> Result<Value> {
    Err(bad("resource.importTiles", "file paths are not available in the browser"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sets(names: &[&str]) -> Vec<(String, Vec<u32>)> {
        tile_sets(names).into_iter().map(|set| (set.name, set.tiles.into_keys().collect())).collect()
    }

    #[test]
    fn plain_names_group_by_tile_and_years_or_sizes_stay_single() {
        let names =
            ["wood.1001.png", "wood.1002.png", "Rust_1001.PNG", "rust_1003.png", "photo_1998.png", "photo_1999.png", "brick_1024.png", "brick_2048.png"];
        assert_eq!(sets(&names), [("wood".to_owned(), vec![1001, 1002]), ("Rust".to_owned(), vec![1001, 1003])]);
        assert_eq!(sets(&["wood.1001.png"]), [], "one tile alone stays single");
        assert_eq!(sets(&["wood.1001.png", "wood.1002.jpg"]), [], "a different file type is another image");
        assert_eq!(tile_of("dir/a.b_1001.exr"), Some(("a.b", 1001)));
        assert_eq!(tile_of("wood1001.png"), None, "the number needs its own separator");
    }
}
