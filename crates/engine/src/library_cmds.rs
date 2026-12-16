//! The user's saved smart materials and smart masks as files: add one to a library folder, rename,
//! delete (kept for `library.restore`) and export a copy

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::asset_trash::TrashedAsset;
use crate::commands::{CommandSpec, always, bad, strp};
use crate::material_lib::SMART_MATERIAL_EXT;
use crate::smart_masks::SMART_MASK_EXT;
use crate::{Result, Session, cmd};

/// The saved asset files these commands handle: smart materials, MaterialCraft materials, smart masks
const SAVED_EXTS: [&str; 3] = [SMART_MATERIAL_EXT, texturecraft_formats::mcmat::MCMAT_EXT, SMART_MASK_EXT];
/// Longest name a saved file gets, in characters
const MAX_NAME: usize = 120;
/// Characters a file name can't hold on some system
const NOT_IN_NAMES: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "library.add",
            "Add saved asset to library",
            [],
            None,
            "{path, dir} — copies the smart material or smart mask file `path` into folder `dir` (a number is added when its name is taken); returns {path, name}",
            always,
            add
        ),
        cmd!(
            "library.rename",
            "Rename saved asset",
            [],
            None,
            "{path, to} — renames the saved smart material or smart mask file `path` to `to` (the name, without folder or extension); refused when that name is taken; returns {path, name}",
            always,
            rename
        ),
        cmd!(
            "library.delete",
            "Delete saved asset",
            [],
            None,
            "{path} — deletes the saved smart material or smart mask file `path`; `library.restore` writes it back",
            always,
            delete
        ),
        cmd!(
            "library.export",
            "Export saved asset",
            [],
            None,
            "{path, to} — writes a copy of the saved smart material or smart mask file `path` to file `to`",
            always,
            export
        ),
    ]
}

/// `dir/<stem>.<extension>`, or `dir/<stem> 2.<extension>`, `dir/<stem> 3.<extension>`... when that name is taken
pub fn free_path(dir: &Path, stem: &str, extension: &str) -> PathBuf {
    let mut path = dir.join(format!("{stem}.{extension}"));
    let mut number = 2;
    while path.exists() {
        path = dir.join(format!("{stem} {number}.{extension}"));
        number += 1;
    }

    path
}

/// Saved files live on disk, which the browser can't reach by path
fn on_disk(command: &str) -> Result<()> {
    if cfg!(target_arch = "wasm32") {
        return Err(bad(command, "file paths are not available in the browser"));
    }

    Ok(())
}

/// A saved file's name: its file name without the extension
fn name_of(path: &Path) -> String {
    path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The `key` param as a saved asset file: a smart material, MaterialCraft material or smart mask
fn saved_file(params: &Value, key: &str, command: &str) -> Result<PathBuf> {
    let path = PathBuf::from(strp(params, key).ok_or_else(|| bad(command, format!("`{key}` (a file path) is required")))?);
    let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or_default();
    if !SAVED_EXTS.iter().any(|saved| extension.eq_ignore_ascii_case(saved)) {
        return Err(bad(command, format!("`{}` is not a saved smart material or smart mask (.{})", path.display(), SAVED_EXTS.join(", ."))));
    }

    Ok(path)
}

/// Why `name` can't name a saved file, if it can't
fn name_problem(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("the name is empty".into());
    }

    if name.chars().count() > MAX_NAME {
        return Some(format!("the name is longer than {MAX_NAME} characters"));
    }

    if name.starts_with('.') || name.chars().any(|character| character.is_control() || NOT_IN_NAMES.contains(&character)) {
        return Some(format!("a name can't start with a dot or hold any of {}", NOT_IN_NAMES.iter().collect::<String>()));
    }

    None
}

fn add(_: &mut Session, params: &Value) -> Result<Value> {
    const CMD: &str = "library.add";
    on_disk(CMD)?;
    let source = saved_file(params, "path", CMD)?;
    let dir = PathBuf::from(strp(params, "dir").ok_or_else(|| bad(CMD, "`dir` (the library folder) is required"))?);
    let extension = source.extension().and_then(|extension| extension.to_str()).unwrap_or_default().to_ascii_lowercase();
    if !source.is_file() {
        return Err(bad(CMD, format!("no file `{}`", source.display())));
    }

    std::fs::create_dir_all(&dir).map_err(|error| bad(CMD, format!("cannot create `{}`: {error}", dir.display())))?;
    let target = free_path(&dir, &name_of(&source), &extension);
    std::fs::copy(&source, &target).map_err(|error| bad(CMD, format!("cannot copy `{}`: {error}", source.display())))?;

    Ok(json!({ "path": target.display().to_string(), "name": name_of(&target) }))
}

fn rename(_: &mut Session, params: &Value) -> Result<Value> {
    const CMD: &str = "library.rename";
    on_disk(CMD)?;
    let path = saved_file(params, "path", CMD)?;
    let name = strp(params, "to").map(str::trim).ok_or_else(|| bad(CMD, "`to` (the new name) is required"))?;
    if let Some(problem) = name_problem(name) {
        return Err(bad(CMD, problem));
    }

    if !path.is_file() {
        return Err(bad(CMD, format!("`{}` is not there", path.display())));
    }

    let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or_default();
    let target = path.with_file_name(format!("{name}.{extension}"));
    if target == path {
        return Ok(json!({ "path": path.display().to_string(), "name": name }));
    }

    // A name that differs only in letter case reaches the same file on Windows and macOS, so only an entry spelled exactly so is another file
    let case_change = name_of(&path).to_lowercase() == name.to_lowercase();
    if target.exists() && (!case_change || listed_exactly(&target)) {
        return Err(bad(CMD, format!("a saved asset named \"{name}\" exists already")));
    }

    std::fs::rename(&path, &target).map_err(|error| bad(CMD, format!("cannot rename `{}`: {error}", path.display())))?;
    Ok(json!({ "path": target.display().to_string(), "name": name }))
}

fn delete(s: &mut Session, params: &Value) -> Result<Value> {
    const CMD: &str = "library.delete";
    on_disk(CMD)?;
    let path = saved_file(params, "path", CMD)?;
    let bytes = std::fs::read(&path).map_err(|error| bad(CMD, format!("cannot read `{}`: {error}", path.display())))?;
    std::fs::remove_file(&path).map_err(|error| bad(CMD, format!("cannot delete `{}`: {error}", path.display())))?;
    let name = name_of(&path);
    s.asset_trash = Some(TrashedAsset::LibraryFile { path, bytes: Arc::new(bytes) });

    Ok(json!({ "name": name }))
}

fn export(_: &mut Session, params: &Value) -> Result<Value> {
    const CMD: &str = "library.export";
    on_disk(CMD)?;
    let path = saved_file(params, "path", CMD)?;
    let to = strp(params, "to").ok_or_else(|| bad(CMD, "`to` (the file to write) is required"))?;
    if same_place(&path, Path::new(to)) {
        return Err(bad(CMD, "the export would overwrite the saved asset itself; choose another file"));
    }

    std::fs::copy(&path, to).map_err(|error| bad(CMD, format!("cannot copy `{}` to `{to}`: {error}", path.display())))?;
    Ok(json!({ "path": to }))
}

/// Whether the folder of `path` holds an entry with exactly its file name, letter case included
fn listed_exactly(path: &Path) -> bool {
    let (Some(dir), Some(file_name)) = (path.parent(), path.file_name()) else {
        return false;
    };

    // A bare file name lives in the working folder
    let dir = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
    std::fs::read_dir(dir).is_ok_and(|entries| entries.flatten().any(|entry| entry.file_name() == file_name))
}

/// Whether both paths lead to one existing file
fn same_place(first: &Path, second: &Path) -> bool {
    match (std::fs::canonicalize(first), std::fs::canonicalize(second)) {
        (Ok(first), Ok(second)) => first == second,
        _ => false,
    }
}

/// Writes the deleted library file back at `path`, or beside it under a free name when that one is taken now; returns where
pub(crate) fn restore(path: &Path, bytes: &[u8]) -> std::result::Result<PathBuf, String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or_default();
    let target = free_path(dir, &name_of(path), extension);
    std::fs::create_dir_all(dir).map_err(|error| format!("cannot create `{}`: {error}", dir.display()))?;
    std::fs::write(&target, bytes).map_err(|error| format!("cannot write `{}`: {error}", target.display()))?;
    Ok(target)
}
