//! A save through the command marks where the history stands: the unsaved-changes details list only later steps

use serde_json::json;
use texturecraft_engine::{Session, execute};

use crate::filter_support::session;

fn turn(s: &mut Session, layer: u64, degrees: f32, merge: bool) {
    execute(s, "layer.fill.projection", &json!({"layer": layer, "rotation": degrees, "merge": merge})).unwrap();
}

#[test]
fn a_save_through_the_command_lists_only_later_steps_and_splits_a_drag() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("saved.tcraft");
    let mut s = session();
    let layer = execute(&mut s, "layer.add.fill", &json!({"color": [0.5, 0.5, 0.5]})).unwrap()["layer"].as_u64().unwrap();
    turn(&mut s, layer, 10.0, false);
    turn(&mut s, layer, 15.0, true);
    assert!(!s.steps_since_save().is_empty(), "the steps before any save are listed");

    execute(&mut s, "file.saveAs", &json!({"path": path.to_str().unwrap()})).unwrap();
    assert!(s.steps_since_save().is_empty(), "the save leaves nothing to list");

    // The same drag continuing after the save becomes a new step, so undo goes back to the saved document
    turn(&mut s, layer, 20.0, true);
    turn(&mut s, layer, 30.0, true);
    assert_eq!(s.steps_since_save().done.len(), 1, "one drag after the save is one step");

    execute(&mut s, "edit.undo", &json!({})).unwrap();
    assert!(s.steps_since_save().is_empty(), "undo returns to the saved document");
}
