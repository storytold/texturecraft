//! The asset deleted last comes back: `resource.restore` for a project image, `library.restore` for a saved brush

use serde_json::{Value, json};
use texturecraft_engine::{Session, execute};

/// A sample project with a fill layer whose base colour reads image `name`
fn session_with_image(name: &str) -> Session {
    let mut session = texturecraft_engine::sample_session(128, 16).unwrap();
    let bytes = texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[0.5; 4]).unwrap();
    let imported = session.import_resource_bytes(name, bytes).unwrap();
    assert_eq!(imported, name);
    let layer = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": "baseColor", "image": name})).unwrap();
    session
}

fn other_png() -> Vec<u8> {
    texturecraft_engine::formats::mcmat::mesh_map_png(4, 1, &[0.25; 16]).unwrap()
}

/// A session whose saved brushes live in a fresh folder
fn session_with_brush_folder(tag: &str) -> (Session, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("tc-asset-trash-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut session = texturecraft_engine::sample_session(128, 16).unwrap();
    session.load_brush_presets(dir.clone());
    (session, dir)
}

fn brush_size(session: &Session, name: &str) -> Option<f32> {
    session.brush_presets.list.iter().find(|preset| preset.name == name).map(|preset| preset.brush.size)
}

#[test]
fn restore_brings_back_image_and_its_fills() {
    let mut session = session_with_image("wood.png");
    execute(&mut session, "resource.remove", &json!({"name": "wood.png"})).unwrap();
    assert!(!session.images.contains_key("wood.png"));

    execute(&mut session, "resource.restore", &json!({})).unwrap();

    assert!(session.images.contains_key("wood.png"), "the fill that names the image draws it again");
    assert!(session.asset_trash.is_none(), "a restored asset leaves the trash");
}

#[test]
fn restored_image_survives_save_load() {
    let mut session = session_with_image("wood.png");
    let bytes = session.doc.resources["wood.png"].clone();
    execute(&mut session, "resource.remove", &json!({"name": "wood.png"})).unwrap();
    execute(&mut session, "resource.restore", &json!({})).unwrap();

    let reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();

    assert_eq!(reopened.doc.resources.get("wood.png"), Some(&bytes));
}

#[test]
fn name_taken_refuses_and_keeps() {
    let mut session = session_with_image("wood.png");
    execute(&mut session, "resource.remove", &json!({"name": "wood.png"})).unwrap();
    session.import_resource_bytes("wood.png", other_png()).unwrap();

    assert!(execute(&mut session, "resource.restore", &json!({})).is_err(), "the newer image is not replaced");
    assert!(session.asset_trash.is_some(), "the deleted image can still come back");

    execute(&mut session, "resource.rename", &json!({"name": "wood.png", "to": "newer.png"})).unwrap();
    execute(&mut session, "resource.restore", &json!({})).unwrap();
    assert!(session.doc.resources.contains_key("wood.png") && session.doc.resources.contains_key("newer.png"));
}

#[test]
fn ctrl_z_then_restore_is_already_back() {
    let mut session = session_with_image("wood.png");
    execute(&mut session, "resource.remove", &json!({"name": "wood.png"})).unwrap();
    execute(&mut session, "edit.undo", &json!({})).unwrap();
    let depth = session.history_labels().len();

    let restored = execute(&mut session, "resource.restore", &json!({})).unwrap();

    assert_eq!(restored["alreadyBack"], true);
    assert_eq!(session.history_labels().len(), depth, "no second step for an image that is back");
    assert!(session.asset_trash.is_none());
}

#[test]
fn trash_emptied_on_project_replace() {
    let mut session = session_with_image("wood.png");
    execute(&mut session, "resource.remove", &json!({"name": "wood.png"})).unwrap();

    session.switch_to(texturecraft_engine::sample_session(128, 16).unwrap());

    assert!(session.asset_trash.is_none(), "another project's image is not kept");
    assert!(execute(&mut session, "resource.restore", &json!({})).is_err());
}

#[test]
fn forget_frees() {
    let mut session = session_with_image("wood.png");
    execute(&mut session, "resource.remove", &json!({"name": "wood.png"})).unwrap();

    execute(&mut session, "asset.forget", &json!({})).unwrap();

    assert!(session.asset_trash.is_none());
}

#[test]
fn deleted_brush_comes_back_with_its_file() {
    let (mut session, dir) = session_with_brush_folder("delete");
    execute(&mut session, "brush.preset.store", &json!({"name": "Zebra stroke"})).unwrap();
    execute(&mut session, "brush.preset.delete", &json!({"name": "Zebra stroke"})).unwrap();

    let restored = execute(&mut session, "library.restore", &json!({})).unwrap();
    let mut reloaded = texturecraft_engine::sample_session(128, 16).unwrap();
    reloaded.load_brush_presets(dir.clone());
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(restored["name"], "Zebra stroke");
    assert!(brush_size(&reloaded, "Zebra stroke").is_some(), "the file is written again, so the brush is there after a restart");
}

#[test]
fn restore_after_replace_gives_old_brush() {
    let (mut session, dir) = session_with_brush_folder("replace");
    let old_size = session.tool.brush.size;
    execute(&mut session, "brush.preset.store", &json!({"name": "Zebra stroke"})).unwrap();
    session.tool.brush.size = old_size * 2.0;
    execute(&mut session, "brush.preset.store", &json!({"name": "Zebra stroke", "overwrite": true})).unwrap();

    let restored = execute(&mut session, "library.restore", &json!({})).unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(restored["name"], "Zebra stroke");
    assert_eq!(brush_size(&session, "Zebra stroke"), Some(old_size), "the brush that was replaced comes back in its place");
    assert_eq!(session.brush_presets.list.len(), 1, "undoing a replace adds no brush");
}

#[test]
fn brush_name_taken_restores_free_name() {
    let (mut session, dir) = session_with_brush_folder("taken");
    execute(&mut session, "brush.preset.store", &json!({"name": "Zebra stroke"})).unwrap();
    execute(&mut session, "brush.preset.delete", &json!({"name": "Zebra stroke"})).unwrap();
    execute(&mut session, "brush.preset.store", &json!({"name": "Zebra stroke"})).unwrap();

    let restored = execute(&mut session, "library.restore", &json!({})).unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(restored["name"], "Zebra stroke 2");
    assert_eq!(session.brush_presets.list.iter().filter(|preset| preset.name.starts_with("Zebra stroke")).count(), 2);
}

#[test]
fn a_replaced_brush_never_overwrites_a_later_brush_of_its_name() {
    let (mut session, dir) = session_with_brush_folder("replace-rename");
    let old_size = session.tool.brush.size;
    execute(&mut session, "brush.preset.store", &json!({"name": "Zebra stroke"})).unwrap();
    session.tool.brush.size = old_size * 2.0;
    execute(&mut session, "brush.preset.store", &json!({"name": "Zebra stroke", "overwrite": true})).unwrap();
    execute(&mut session, "brush.preset.rename", &json!({"name": "Zebra stroke", "to": "Wide stroke"})).unwrap();
    session.tool.brush.size = old_size * 3.0;
    execute(&mut session, "brush.preset.store", &json!({"name": "Zebra stroke"})).unwrap();

    execute(&mut session, "library.restore", &json!({})).unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(brush_size(&session, "Zebra stroke"), Some(old_size * 3.0), "the later brush keeps its settings");
    assert!(session.brush_presets.list.iter().any(|preset| preset.brush.size == old_size), "the replaced brush comes back beside it");
}
