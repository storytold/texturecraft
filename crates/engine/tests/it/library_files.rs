//! The user's saved smart materials and smart masks as files: add, rename, delete with restore, export

use serde_json::json;
use texturecraft_engine::{Session, execute};

/// A session and a fresh library folder holding `files` (name, bytes)
fn library(tag: &str, files: &[(&str, &[u8])]) -> (Session, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("tc-library-files-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.join(name), bytes).unwrap();
    }

    // No project is open: the user's library is there without one
    (Session::closed().unwrap(), dir)
}

fn path_param(path: &std::path::Path) -> String {
    path.display().to_string()
}

#[test]
fn delete_then_restore_gives_the_file_back() {
    let (mut session, dir) = library("restore", &[("Rust.tcmat", b"rust bytes")]);
    let file = dir.join("Rust.tcmat");
    execute(&mut session, "library.delete", &json!({"path": path_param(&file)})).unwrap();
    assert!(!file.exists());
    assert_eq!(session.asset_trash.as_ref().map(|trashed| trashed.name()), Some("Rust"), "the strip names the deleted file");

    let restored = execute(&mut session, "library.restore", &json!({})).unwrap();
    assert_eq!(restored["name"], "Rust");
    assert_eq!(std::fs::read(&file).unwrap(), b"rust bytes");
    assert!(session.asset_trash.is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn restore_beside_a_file_that_took_the_name() {
    let (mut session, dir) = library("taken", &[("Edge.tcmask", b"old")]);
    let file = dir.join("Edge.tcmask");
    execute(&mut session, "library.delete", &json!({"path": path_param(&file)})).unwrap();
    std::fs::write(&file, b"new").unwrap();

    let restored = execute(&mut session, "library.restore", &json!({})).unwrap();
    assert_ne!(restored["name"], "Edge", "the newer file keeps its name");
    assert_eq!(std::fs::read(&file).unwrap(), b"new");
    assert_eq!(std::fs::read(restored["path"].as_str().unwrap()).unwrap(), b"old");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rename_refuses_a_taken_name_and_keeps_both() {
    let (mut session, dir) = library("rename", &[("A.tcmat", b"a"), ("B.tcmat", b"b")]);
    let a = dir.join("A.tcmat");
    assert!(execute(&mut session, "library.rename", &json!({"path": path_param(&a), "to": "B"})).is_err());
    assert_eq!(std::fs::read(dir.join("B.tcmat")).unwrap(), b"b");

    let renamed = execute(&mut session, "library.rename", &json!({"path": path_param(&a), "to": "C"})).unwrap();
    assert!(!a.exists());
    assert_eq!(std::fs::read(renamed["path"].as_str().unwrap()).unwrap(), b"a");
    assert!(execute(&mut session, "library.rename", &json!({"path": renamed["path"], "to": "../out"})).is_err(), "a name never leaves the folder");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_saved_asset_files_are_touched() {
    let (mut session, dir) = library("kinds", &[("notes.txt", b"keep")]);
    let notes = path_param(&dir.join("notes.txt"));
    assert!(execute(&mut session, "library.delete", &json!({"path": notes})).is_err());
    assert!(execute(&mut session, "library.rename", &json!({"path": notes, "to": "x"})).is_err());
    assert!(dir.join("notes.txt").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn add_and_export_copy_without_overwriting() {
    let (mut session, dir) = library("add", &[("Moss.tcmat", b"moss")]);
    let library_dir = dir.join("library");
    let source = path_param(&dir.join("Moss.tcmat"));
    let first = execute(&mut session, "library.add", &json!({"path": source, "dir": path_param(&library_dir)})).unwrap();
    let second = execute(&mut session, "library.add", &json!({"path": source, "dir": path_param(&library_dir)})).unwrap();
    assert_ne!(first["path"], second["path"], "a second import gets a free name");
    assert_eq!(std::fs::read(second["path"].as_str().unwrap()).unwrap(), b"moss");

    let to = dir.join("copy.tcmat");
    execute(&mut session, "library.export", &json!({"path": first["path"], "to": path_param(&to)})).unwrap();
    assert_eq!(std::fs::read(&to).unwrap(), b"moss");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rename_by_letter_case_never_replaces_another_file() {
    let (mut session, dir) = library("case", &[("Rust.tcmat", b"upper"), ("rust.tcmat", b"lower")]);
    let upper = dir.join("Rust.tcmat");
    let lower = dir.join("rust.tcmat");

    // Both exist only where names are case sensitive; elsewhere the second write landed in the first file
    if std::fs::read(&upper).unwrap() == b"upper" && std::fs::read(&lower).unwrap() == b"lower" {
        assert!(execute(&mut session, "library.rename", &json!({"path": path_param(&upper), "to": "rust"})).is_err());
        assert_eq!(std::fs::read(&lower).unwrap(), b"lower", "the other file keeps its bytes");
    }

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rename_by_letter_case_alone_renames_the_file() {
    let (mut session, dir) = library("case-only", &[("Rust.tcmat", b"rust")]);
    let renamed = execute(&mut session, "library.rename", &json!({"path": path_param(&dir.join("Rust.tcmat")), "to": "RUST"})).unwrap();
    assert_eq!(std::fs::read(renamed["path"].as_str().unwrap()).unwrap(), b"rust");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn export_onto_the_saved_file_itself_is_refused_and_keeps_it() {
    let (mut session, dir) = library("export-self", &[("Rust.tcmat", b"rust bytes")]);
    let file = dir.join("Rust.tcmat");
    assert!(execute(&mut session, "library.export", &json!({"path": path_param(&file), "to": path_param(&file)})).is_err());
    assert_eq!(std::fs::read(&file).unwrap(), b"rust bytes");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn adding_a_missing_file_creates_no_library_folder() {
    let (mut session, dir) = library("add-missing", &[]);
    let new_folder = dir.join("new library");

    let added = execute(&mut session, "library.add", &json!({"path": path_param(&dir.join("gone.tcmat")), "dir": path_param(&new_folder)}));

    assert!(added.is_err());
    assert!(!new_folder.exists(), "nothing is left behind");
    let _ = std::fs::remove_dir_all(&dir);
}
