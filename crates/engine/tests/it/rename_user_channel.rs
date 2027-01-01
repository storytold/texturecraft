//! `textureSet.renameChannel`: custom display names for user channels (`User0`..`User31`).

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};
use texturecraft_engine::core::Channel;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

fn channel_name_in_inspect(session: &mut Session, ts: usize, channel_id: &str) -> String {
    let inspect = execute(session, "textureSet.inspect", &json!({"ts": ts})).unwrap();
    inspect["channels"].as_array().unwrap().iter().find(|entry| entry["channel"] == channel_id).unwrap()["name"].as_str().unwrap().to_owned()
}

#[test]
fn renaming_a_user_channel_updates_inspect_and_undoes() {
    let mut session = Session::new_project("t", primitives::material_ball().unwrap(), "builtin:material_ball", None, 128).unwrap();
    for ts in [0, 1] {
        execute(&mut session, "textureSet.channel.add", &json!({"ts": ts, "channel": "user0"})).unwrap();
        assert_eq!(channel_name_in_inspect(&mut session, ts, "user0"), "User0");
    }

    execute(&mut session, "textureSet.renameChannel", &json!({"ts": 1, "channel": "user0", "name": "  Wear Mask  "})).unwrap();
    assert_eq!(channel_name_in_inspect(&mut session, 1, "user0"), "Wear Mask");
    assert_eq!(session.doc.project.texture_sets[1].channel_name(Channel::User0), "Wear Mask");
    assert_eq!(channel_name_in_inspect(&mut session, 0, "user0"), "User0", "the other set that has the channel keeps its name");
    assert_eq!(session.doc.project.texture_sets[0].channel_name(Channel::User0), "User0");

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(channel_name_in_inspect(&mut session, 1, "user0"), "User0");

    execute(&mut session, "edit.redo", &Value::Null).unwrap();
    assert_eq!(channel_name_in_inspect(&mut session, 1, "user0"), "Wear Mask");

    // Empty name restores the default label in one undo step
    execute(&mut session, "textureSet.renameChannel", &json!({"ts": 1, "channel": "user0", "name": "   "})).unwrap();
    assert_eq!(channel_name_in_inspect(&mut session, 1, "user0"), "User0");
    assert!(session.doc.project.texture_sets[1].channel_names.is_empty());

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(channel_name_in_inspect(&mut session, 1, "user0"), "Wear Mask");

    // `reset: true` also restores the default label
    execute(&mut session, "textureSet.renameChannel", &json!({"ts": 1, "channel": "user0", "reset": true})).unwrap();
    assert_eq!(channel_name_in_inspect(&mut session, 1, "user0"), "User0");
}

#[test]
fn renamed_user_channel_survives_save_and_reopen_and_old_projects_load() {
    let mut session = Session::new_project("t", primitives::material_ball().unwrap(), "builtin:material_ball", None, 128).unwrap();

    // Unchanged projects omit `channel_names` in project.json
    let clean_bytes = session.to_project_bytes().unwrap();
    let mut clean_zip = zip::ZipArchive::new(Cursor::new(&clean_bytes)).unwrap();
    let mut clean_json = String::new();
    clean_zip.by_name("project.json").unwrap().read_to_string(&mut clean_json).unwrap();
    assert!(!clean_json.contains("channel_names"), "unchanged projects must not serialize channel_names");

    execute(&mut session, "textureSet.channel.add", &json!({"ts": 0, "channel": "user2"})).unwrap();
    execute(&mut session, "textureSet.renameChannel", &json!({"ts": 0, "channel": "user2", "name": "Rust / Dirt"})).unwrap();

    let saved = session.to_project_bytes().unwrap();
    let mut reopened = Session::from_project_bytes(&saved).unwrap();
    assert_eq!(channel_name_in_inspect(&mut reopened, 0, "user2"), "Rust / Dirt");

    // Strip `channel_names` from project.json to simulate an older .tcraft file
    let mut old_zip_bytes = Vec::new();
    {
        let mut reader = zip::ZipArchive::new(Cursor::new(&saved)).unwrap();
        let mut writer = zip::ZipWriter::new(Cursor::new(&mut old_zip_bytes));
        for index in 0..reader.len() {
            let mut entry = reader.by_index(index).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            if name == "project.json" {
                let mut project: Value = serde_json::from_slice(&data).unwrap();
                for set in project["texture_sets"].as_array_mut().unwrap() {
                    set.as_object_mut().unwrap().remove("channel_names");
                }
                data = serde_json::to_vec_pretty(&project).unwrap();
            }
            writer.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }

    let mut old_loaded = Session::from_project_bytes(&old_zip_bytes).unwrap();
    assert_eq!(channel_name_in_inspect(&mut old_loaded, 0, "user2"), "User2");
}

#[test]
fn invalid_renames_fail_and_removing_a_channel_drops_its_name() {
    let mut session = Session::new_project("t", primitives::material_ball().unwrap(), "builtin:material_ball", None, 128).unwrap();
    execute(&mut session, "textureSet.channels", &json!({"ts": 0, "add": ["user0", "user1"]})).unwrap();
    let before = session.doc.project.texture_sets[0].clone();
    let steps = session.history_labels().len();

    let refused = [
        json!({"ts": 0, "channel": "baseColor", "name": "Albedo"}),
        json!({"ts": 0, "channel": "user5", "name": "Missing"}),
        json!({"ts": 0, "channel": "user0"}),
        json!({"ts": 0, "channel": "user0", "name": 42}),
        json!({"ts": 0, "channel": "user0", "name": "a".repeat(129)}),
        json!({"ts": 99, "channel": "user0", "name": "BadSet"}),
    ];
    for params in &refused {
        assert!(execute(&mut session, "textureSet.renameChannel", params).is_err(), "{params}");
    }
    assert_eq!(session.doc.project.texture_sets[0], before);
    assert_eq!(session.history_labels().len(), steps);

    // 128 characters is accepted
    let at_limit = "界".repeat(128);
    execute(&mut session, "textureSet.renameChannel", &json!({"ts": 0, "channel": "user0", "name": at_limit})).unwrap();
    assert_eq!(session.doc.project.texture_sets[0].channel_name(Channel::User0), at_limit);

    // Removing through either channel-removal command drops the custom name
    execute(&mut session, "textureSet.renameChannel", &json!({"ts": 0, "channel": "user1", "name": "Glow Mask"})).unwrap();
    execute(&mut session, "textureSet.channel.remove", &json!({"ts": 0, "channel": "user0"})).unwrap();
    execute(&mut session, "textureSet.channels", &json!({"ts": 0, "remove": ["user1"]})).unwrap();
    assert!(session.doc.project.texture_sets[0].channel_names.is_empty());

    execute(&mut session, "textureSet.channels", &json!({"ts": 0, "add": ["user0", "user1"]})).unwrap();
    assert_eq!(channel_name_in_inspect(&mut session, 0, "user0"), "User0");
    assert_eq!(channel_name_in_inspect(&mut session, 0, "user1"), "User1");
}

#[test]
fn resetting_an_already_default_name_keeps_the_redo_history() {
    let mut session = Session::new_project("t", primitives::material_ball().unwrap(), "builtin:material_ball", None, 128).unwrap();
    execute(&mut session, "textureSet.channel.add", &json!({"ts": 1, "channel": "user0"})).unwrap();
    execute(&mut session, "textureSet.renameChannel", &json!({"ts": 1, "channel": "user0", "name": "Wear Mask"})).unwrap();
    execute(&mut session, "edit.undo", &Value::Null).unwrap();

    // Nothing changes, so nothing is recorded and the rename can still be redone
    execute(&mut session, "textureSet.renameChannel", &json!({"ts": 1, "channel": "user0", "reset": true})).unwrap();
    execute(&mut session, "textureSet.renameChannel", &json!({"ts": 1, "channel": "user0", "name": "User0"})).unwrap();
    assert_eq!(channel_name_in_inspect(&mut session, 1, "user0"), "User0");
    execute(&mut session, "edit.redo", &Value::Null).unwrap();
    assert_eq!(channel_name_in_inspect(&mut session, 1, "user0"), "Wear Mask");
}
