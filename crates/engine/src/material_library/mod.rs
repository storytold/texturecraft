//! `file.scanTextureLibrary` and `file.makeSmartMaterials`: a folder of PBR texture sets becomes one named smart material
//! file per set, for a library folder.
//!
//! [`scan`] groups the images by folder and file name and picks one size of each material. [`make`] writes one `.tcmat`: a
//! folder layer named after the material, with its maps in one fill layer and, above them, the editable wear its name asks for
//! ([`MaterialKind`]). The open project is never read or changed, so a caller can run both on a worker thread.
//!
//! The library is untrusted: links are not followed, the depth and number of files are bounded, and each image is read within
//! the "Max RAM for file work" budget. A file already in the output folder is kept unless the caller asks to replace it.

use std::hash::{Hash as _, Hasher as _};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use texturecraft_core::{BlendMode, Channel, ChannelBlend, Layer, LayerKind};
use texturecraft_formats::pbr_maps::MapKind;

use crate::commands::{CommandSpec, always, bad, boolp, strp};
use crate::material_lib::SMART_MATERIAL_EXT;
use crate::pbr_cmds::{FileList, PbrOptions, read_regular};
use crate::{EngineError, Result, Session, cmd};

mod found_material;
mod library_scan;
mod material_kind;
mod outcome;

pub use found_material::FoundMaterial;
pub use library_scan::{LibraryScan, scan};
pub use material_kind::MaterialKind;
pub use outcome::Outcome;

/// The largest map size used by default, in pixels: a 4K material is about four times the file
pub const DEFAULT_MAX_SIZE_PX: u32 = 2048;
/// The texture set the materials are built on; their layers are images and patterns, which have no resolution of their own
const BUILD_RESOLUTION_PX: u32 = 128;
/// The part of a material's name its images carry; a resource name has a limit
const MAX_IMAGE_STEM_CHARS: usize = 60;
/// The name of the fill layer that holds a material's maps
const TEXTURES_LAYER: &str = "Textures";

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "file.scanTextureLibrary",
            "Scan texture library",
            [],
            None,
            "{path: a folder of PBR texture sets, maxSize?: largest map size in pixels (default 2048)} → {materials: [{name, kind, size, maps, bytes}], skipped: [{name, reason}]}: what file.makeSmartMaterials would make; decodes and changes nothing",
            always,
            scan_cmd
        ),
        cmd!(
            "file.makeSmartMaterials",
            "Make smart materials from textures...",
            ["File"],
            None,
            "{path: a folder of PBR texture sets, out: folder for the .tcmat files, maxSize?: largest map size in pixels (default 2048), replace?: bool (default false: a file already there is kept)} → {made: [name], kept: [name], skipped: [{name, reason}], failed: [{name, reason}]}: one smart material per texture set, named and layered from its folder and file names; the open project does not change",
            always,
            make_cmd
        ),
    ]
}

fn folder_param<'a>(cmd: &str, p: &'a Value, key: &str) -> Result<&'a Path> {
    let folder = strp(p, key).filter(|folder| !folder.trim().is_empty());
    folder.map(Path::new).ok_or_else(|| bad(cmd, format!("`{key}` (a folder) is required")))
}

fn scan_params(cmd: &str, p: &Value) -> Result<LibraryScan> {
    let max_size = match p.get("maxSize").filter(|value| !value.is_null()) {
        None => DEFAULT_MAX_SIZE_PX,
        Some(value) => {
            value.as_u64().and_then(|size| u32::try_from(size).ok()).filter(|size| *size > 0).ok_or_else(|| bad(cmd, "`maxSize` must be a size in pixels"))?
        }
    };
    let path = folder_param(cmd, p, "path")?;
    scan(path, max_size).map_err(|error| bad(cmd, format!("cannot scan {}: {error}", path.display())))
}

fn reasons<'a>(rows: impl IntoIterator<Item = (&'a String, &'a String)>) -> Vec<Value> {
    rows.into_iter().map(|(name, reason)| json!({ "name": name, "reason": reason })).collect()
}

fn scan_cmd(_: &mut Session, p: &Value) -> Result<Value> {
    let scan = scan_params("file.scanTextureLibrary", p)?;
    let materials: Vec<Value> = scan
        .materials
        .iter()
        .map(|material| {
            let maps: serde_json::Map<String, Value> =
                material.maps.iter().map(|(map, file)| (map.id().to_owned(), json!(file.path.display().to_string()))).collect();
            json!({ "name": material.name, "kind": material.kind.id(), "size": material.size, "maps": maps, "bytes": material.bytes() })
        })
        .collect();
    Ok(json!({ "materials": materials, "skipped": reasons(scan.skipped.iter().map(|(name, reason)| (name, reason))) }))
}

fn make_cmd(_: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "file.makeSmartMaterials";
    let out = folder_param(cmd, p, "out")?;
    let replace = boolp(p, "replace").unwrap_or(false);
    let scan = scan_params(cmd, p)?;

    let (mut made, mut kept, mut failed) = (Vec::new(), Vec::new(), Vec::new());
    for material in &scan.materials {
        match make(material, out, replace) {
            Outcome::Made(_) => made.push(&material.name),
            Outcome::Kept(_) => kept.push(&material.name),
            Outcome::Failed(reason) => failed.push((&material.name, reason)),
        }
    }

    Ok(json!({
        "made": made,
        "kept": kept,
        "skipped": reasons(scan.skipped.iter().map(|(name, reason)| (name, reason))),
        "failed": reasons(failed.iter().map(|(name, reason)| (*name, reason))),
    }))
}

/// The file `material` is written to in folder `out`
pub fn material_file(material: &FoundMaterial, out: &Path) -> PathBuf {
    out.join(format!("{}.{SMART_MATERIAL_EXT}", file_stem(&material.name)))
}

/// Writes `material` into folder `out`, created when missing. A file already there is kept unless `replace`.
pub fn make(material: &FoundMaterial, out: &Path, replace: bool) -> Outcome {
    let file = material_file(material, out);
    if !replace && file.exists() {
        return Outcome::Kept(file);
    }

    // Reading and decoding the maps leave the cores kept for the UI free
    let written = texturecraft_formats::file_work::run_file_work(|| material_bytes(material)).map_err(|error| error.to_string()).and_then(|bytes| {
        std::fs::create_dir_all(out).map_err(|error| format!("cannot create {}: {error}", out.display()))?;
        crate::material_lib::write_file(&file, &bytes).map_err(|error| format!("cannot write {}: {error}", file.display()))
    });
    match written {
        Ok(()) => Outcome::Made(file),
        Err(reason) => Outcome::Failed(reason),
    }
}

/// `material` as a smart material file
fn material_bytes(material: &FoundMaterial) -> Result<Vec<u8>> {
    let mesh = texturecraft_geom::primitives::builtin("plane").ok_or_else(|| EngineError::Other("the build mesh is missing".into()))?;
    let mut session = Session::new_project(&material.name, mesh, "builtin:plane", None, BUILD_RESOLUTION_PX)?;
    let texture_set = session.ts();
    let wanted = material.channels();
    for channel in &wanted {
        if !session.doc.project.texture_set(texture_set)?.channel_list().contains(channel) {
            crate::set_cmds::add_channel(&mut session, texture_set, *channel)?;
        }
    }

    let names: Vec<(String, &Path)> = material.maps.iter().map(|(map, file)| (image_name(&material.name, *map, &file.path), file.path.as_path())).collect();
    let list: FileList = names.iter().zip(material.maps.values()).map(|((name, _), file)| (name.clone(), file.bytes)).collect();
    let load = |name: &str, max_bytes: u64| {
        let path = names.iter().find(|(image, _)| image == name).map(|(_, path)| *path).ok_or_else(|| "no such file".to_owned())?;
        read_regular(path, max_bytes).map_err(|error| format!("{}: {error}", path.display()))
    };
    let choose = material.maps.keys().copied().zip(names.iter().map(|(name, _)| name.clone())).collect();
    let options = PbrOptions { name: Some(TEXTURES_LAYER.to_owned()), normal_format: Some(material.normal_format), choose, ..PbrOptions::default() };
    let reply = session.import_pbr(&list, &load, &options)?;

    // An import goes on without a damaged map; a library material must not
    let imported: Vec<&str> = reply["channels"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if wanted.iter().any(|channel| !imported.contains(&channel.id())) {
        let warnings: Vec<&str> = reply["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        // The user knows the library's files, not the names given here
        let reason = names.iter().fold(warnings.join("; "), |reason, (image, path)| reason.replace(image.as_str(), &path.display().to_string()));
        return Err(EngineError::Other(reason));
    }

    let textures = session.selected_layer().ok_or_else(|| EngineError::Other("the textures made no layer".into()))?;
    let folder = session.edit("Make smart material", |s| {
        let channels = s.doc.project.texture_set(texture_set)?.channel_list();
        let folder_id = s.doc.project.alloc_id();
        let mut folder = Layer::new(folder_id, &material.name, LayerKind::folder(), &channels);
        for blend in folder.channels.values_mut() {
            *blend = ChannelBlend { mode: BlendMode::Passthrough, opacity: 1.0 };
        }
        s.doc.project.insert_layer(texture_set, folder, Some(textures), false)?;
        s.doc.project.move_above(textures, Some(folder_id), true)?;
        // The import numbers its layer
        s.doc.project.layer_mut(textures)?.name = TEXTURES_LAYER.to_owned();
        for layer in material.kind.wear(&mut s.doc.project, &channels)? {
            s.doc.project.insert_layer(texture_set, layer, Some(folder_id), true)?;
        }
        Ok(folder_id)
    })?;
    session.smart_material_bytes(folder, &material.name)
}

/// The file name of a material without its extension. The app lists a saved material by its file, so the name's spaces and brackets
/// stay where the rest of it is safe on every system.
fn file_stem(name: &str) -> String {
    let safe = texturecraft_formats::export::sanitize_file_stem(name);
    if safe == name.replace([' ', '(', ')', ','], "_") { name.to_owned() } else { safe }
}

/// The resource name of a material's `map`, read from `path`. A project tells images apart by name alone, so the name differs for
/// materials of one name from two libraries.
fn image_name(material: &str, map: MapKind, path: &Path) -> String {
    // Written in digits: letters could read as another map's word
    let mut source = std::hash::DefaultHasher::new();
    path.hash(&mut source);
    let material: String = material.chars().take(MAX_IMAGE_STEM_CHARS).collect();
    let extension = path.extension().map(|extension| extension.to_string_lossy().to_lowercase()).unwrap_or_default();
    texturecraft_formats::sanitize_resource_name(&format!("{material}_{:010}_{}.{extension}", source.finish() as u32, map.id()))
}

/// The channels a map fills
fn channels_of(map: MapKind) -> &'static [Channel] {
    match map {
        MapKind::BaseColor => &[Channel::BaseColor],
        MapKind::Roughness | MapKind::Glossiness => &[Channel::Roughness],
        MapKind::Metallic => &[Channel::Metallic],
        MapKind::Normal => &[Channel::Normal],
        MapKind::Height => &[Channel::Height],
        MapKind::AmbientOcclusion => &[Channel::AmbientOcclusion],
        MapKind::Emissive => &[Channel::Emissive],
        MapKind::Opacity => &[Channel::Opacity],
        MapKind::PackedOrm => &[Channel::AmbientOcclusion, Channel::Roughness, Channel::Metallic],
        MapKind::Unused => &[],
    }
}
