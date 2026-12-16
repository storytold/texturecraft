//! A prefix with a `/` ("metal/rust") files an imported image in that folder of the Assets panel

use serde_json::json;
use texturecraft_engine::{Session, execute};

fn png() -> Vec<u8> {
    texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[0.5; 4]).unwrap()
}

/// A sample session and a picture file to import from
fn session_and_file(tag: &str) -> (Session, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!("tc-resource-folders-{tag}-{}.png", std::process::id()));
    std::fs::write(&path, png()).unwrap();
    (texturecraft_engine::sample_session(128, 16).unwrap(), path)
}

fn import(session: &mut Session, path: &std::path::Path, prefix: &str) -> String {
    let result = execute(session, "resource.import", &json!({"path": path.to_str().unwrap(), "prefix": prefix})).unwrap();
    result["name"].as_str().unwrap().to_owned()
}

#[test]
fn slash_prefix_files_image_in_folder_and_keeps_its_name() {
    let (mut session, path) = session_and_file("slash");
    let file_name = path.file_name().unwrap().to_str().unwrap().to_owned();

    let name = import(&mut session, &path, " metal / rust/");
    let reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    std::fs::remove_file(&path).unwrap();

    assert_eq!(name, file_name, "the folder is not part of the name");
    assert_eq!(reopened.doc.project.resource_folders.get(&name).map(String::as_str), Some("metal/rust"));
}

#[test]
fn plain_prefix_still_goes_in_front_of_the_name() {
    let (mut session, path) = session_and_file("plain");

    let name = import(&mut session, &path, "rust_");
    std::fs::remove_file(&path).unwrap();

    assert!(name.starts_with("rust_"));
    assert!(session.doc.project.resource_folders.is_empty());
}

#[test]
fn folder_follows_rename_and_comes_back_with_restore() {
    let (mut session, path) = session_and_file("rename");
    let name = import(&mut session, &path, "metal/rust");
    std::fs::remove_file(&path).unwrap();

    execute(&mut session, "resource.rename", &json!({"name": name, "to": "plate.png"})).unwrap();
    assert_eq!(session.doc.project.resource_folders.get("plate.png").map(String::as_str), Some("metal/rust"));

    execute(&mut session, "resource.remove", &json!({"name": "plate.png"})).unwrap();
    assert!(session.doc.project.resource_folders.is_empty(), "a removed image leaves no folder behind");

    execute(&mut session, "resource.restore", &json!({})).unwrap();
    assert_eq!(session.doc.project.resource_folders.get("plate.png").map(String::as_str), Some("metal/rust"));
}

#[test]
fn removing_unused_images_forgets_their_folders() {
    let (mut session, path) = session_and_file("unused");
    import(&mut session, &path, "metal/rust");
    std::fs::remove_file(&path).unwrap();

    execute(&mut session, "file.removeUnused", &json!({})).unwrap();

    assert!(session.doc.project.resource_folders.is_empty());
}

#[test]
fn project_without_folders_saves_without_the_field() {
    let mut session = texturecraft_engine::sample_session(128, 16).unwrap();
    session.import_resource_bytes("wood.png", png()).unwrap();

    let saved = serde_json::to_string(&session.doc.project).unwrap();

    assert!(!saved.contains("resource_folders") && !saved.contains("resourceFolders"));
}
