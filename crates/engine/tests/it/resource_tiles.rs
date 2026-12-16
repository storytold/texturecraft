//! UV tile images import as one set in one undo step, and a fill reads each tile's own image

use serde_json::{Value, json};
use texturecraft_engine::{Session, execute};

/// A 4 × 4 picture of one colour, saved as `name` in a folder of this test's own
fn tile_file(test: &str, name: &str, red: u8) -> String {
    let folder = std::env::temp_dir().join(format!("tc-tiles-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let png = texturecraft_engine::formats::rgba8_png(4, 4, [red, 0, 0, 255].repeat(16)).unwrap();
    let path = folder.join(name);
    std::fs::write(&path, png).unwrap();
    path.to_str().unwrap().to_owned()
}

fn import_wood(session: &mut Session, test: &str) -> Value {
    let files: Vec<Value> = [("wood.1001.png", 40), ("wood.1002.png", 200)].iter().map(|(name, red)| json!({"path": tile_file(test, name, *red)})).collect();
    execute(session, "resource.importTiles", &json!({ "files": files })).unwrap()
}

#[test]
fn tile_files_import_as_one_set_in_one_undo_step() {
    let mut session = texturecraft_engine::sample_session(128, 16).unwrap();
    let (steps, images) = (session.history_labels().len(), session.doc.resources.len());
    let imported = import_wood(&mut session, "one");

    assert_eq!(imported["name"], "wood");
    let tiles = &session.doc.project.image_tile_sets["wood"];
    assert_eq!(tiles.keys().copied().collect::<Vec<_>>(), [1001, 1002]);
    assert!(tiles.values().all(|name| session.images.contains_key(name)), "each tile is a project image");
    assert!(tiles.values().all(|name| session.doc.project.resource_sources.contains_key(name)), "each tile remembers its file, so it can be read again");
    assert_eq!((session.history_labels().len(), session.undo_label()), (steps + 1, Some("Import UV tiles")));

    session.undo().unwrap();
    assert!(session.doc.project.image_tile_sets.is_empty() && session.doc.resources.len() == images, "one undo takes the set and its images back");
}

#[test]
fn a_fill_reads_the_set_tile_by_tile_and_the_set_survives_save_and_rename() {
    let mut session = texturecraft_engine::sample_session(128, 16).unwrap();
    import_wood(&mut session, "fill");
    let layer = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": "baseColor", "imageTiles": "wood"})).unwrap();

    let mut reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    let first = reopened.doc.project.image_tile_sets["wood"][&1001].clone();
    let renamed = execute(&mut reopened, "resource.rename", &json!({"name": first, "to": "oak"})).unwrap()["name"].as_str().unwrap().to_owned();

    assert_eq!(reopened.doc.project.image_tile_sets["wood"][&1001], renamed, "the set follows a renamed tile");
    let inspected = execute(&mut reopened, "project.inspect", &json!({})).unwrap().to_string();
    assert!(inspected.contains("imageTiles") && inspected.contains(&renamed), "the fill reads one image per tile: {inspected}");
    let refused = execute(&mut reopened, "layer.fill.set", &json!({"layer": layer, "channel": "baseColor", "imageTiles": {"1001": "gone.png"}}));
    assert!(refused.is_err(), "a tile naming no image is refused");
}

#[test]
fn a_restored_tile_returns_to_its_set() {
    let mut session = texturecraft_engine::sample_session(128, 16).unwrap();
    import_wood(&mut session, "restore");
    let second = session.doc.project.image_tile_sets["wood"][&1002].clone();

    execute(&mut session, "resource.remove", &json!({"name": second})).unwrap();
    execute(&mut session, "resource.restore", &json!({})).unwrap();

    assert_eq!(session.doc.project.image_tile_sets["wood"].get(&1002), Some(&second));
}

#[test]
fn a_set_with_a_damaged_tile_leaves_no_picture_behind() {
    let mut session = texturecraft_engine::sample_session(128, 16).unwrap();
    let (resources, pictures) = (session.doc.resources.len(), session.images.len());
    let good = texturecraft_engine::formats::rgba8_png(4, 4, [40, 0, 0, 255].repeat(16)).unwrap();
    let damaged = b"\x89PNG\r\n\x1a\nnot a picture".to_vec();

    let imported = session.import_tile_set_bytes(None, vec![("wood.1001.png".into(), good), ("wood.1002.png".into(), damaged)]);

    assert!(imported.is_err());
    assert_eq!((session.doc.resources.len(), session.images.len()), (resources, pictures), "no image of the refused set is left");
}

#[test]
fn a_tile_set_takes_a_normal_format() {
    let mut session = texturecraft_engine::sample_session(128, 16).unwrap();
    import_wood(&mut session, "normal");
    let layer = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();

    let set = execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": "normal", "imageTiles": "wood", "normalFormat": "directX"}));

    assert!(set.is_ok(), "{set:?}");
    let inspected = execute(&mut session, "project.inspect", &json!({})).unwrap().to_string();
    assert!(inspected.contains("imageTiles") && inspected.to_lowercase().contains("directx"), "{inspected}");
}

#[test]
fn grouping_refuses_names_that_are_not_text() {
    let mut session = texturecraft_engine::sample_session(128, 16).unwrap();

    let grouped = execute(&mut session, "resource.tiles.group", &json!({"names": [1, "wood.1001.png", "wood.1002.png"]}));

    assert!(grouped.is_err(), "indices would no longer match the caller's list: {grouped:?}");
}
