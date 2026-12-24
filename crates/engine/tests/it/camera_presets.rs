use serde_json::json;
use texturecraft_engine::{Session, execute, geom::primitives};

fn session() -> Session {
    Session::new_project("Cameras", primitives::sphere(1.0, 16, 8), "builtin:sphere", None, 128).unwrap()
}

#[test]
fn restore_uses_the_chosen_camera_even_after_moving_to_another_pose() {
    let mut s = session();
    for (name, yaw) in [("A", 10), ("B", 80)] {
        execute(&mut s, "camera.set", &json!({"yaw": yaw})).unwrap();
        execute(&mut s, "camera.add", &json!({"name": name})).unwrap();
    }
    execute(&mut s, "camera.select", &json!({"name": "A"})).unwrap();
    let chosen = s.camera;
    execute(&mut s, "camera.set", &json!({"yaw": 80})).unwrap();
    let list = execute(&mut s, "camera.list", &json!({})).unwrap();
    assert_eq!(list["current"], 1);
    assert_eq!(list["selected"], 0);
    assert_eq!(list["changed"], true);
    execute(&mut s, "camera.rename", &json!({"index": 0, "to": "New"})).unwrap();
    execute(&mut s, "camera.restore", &json!({})).unwrap();
    assert_eq!(s.camera, chosen);
    execute(&mut s, "camera.remove", &json!({"index": 0})).unwrap();
    assert!(execute(&mut s, "camera.list", &json!({})).unwrap()["selected"].is_null());
}

#[test]
fn live_and_display_fov_changes_leave_the_selected_presets_working_lens_alone() {
    let mut s = session();
    let default = s.doc.project.display.fov;
    execute(&mut s, "camera.add", &json!({"name": "Shot"})).unwrap();
    let selected = execute(&mut s, "camera.select", &json!({"index": 0})).unwrap();
    execute(&mut s, "camera.options", &json!({"fov": 30, "expectedSelection": selected["selectionToken"]})).unwrap();

    execute(&mut s, "camera.set", &json!({"fov": 45})).unwrap();
    assert_eq!(s.camera.fov, 45.0);
    assert_eq!(s.doc.project.display.fov, default);
    assert_eq!(s.doc.project.cameras[0].edited_fov, Some(30.0));

    execute(&mut s, "display.set", &json!({"fov": 60})).unwrap();
    assert_eq!(s.camera.fov, 60.0);
    assert_eq!(s.doc.project.display.fov, 60.0);
    assert_eq!(s.doc.project.cameras[0].edited_fov, Some(30.0));
    execute(&mut s, "camera.select", &json!({})).unwrap();
    assert_eq!(s.camera.fov, 60.0);
    execute(&mut s, "camera.select", &json!({"index": 0})).unwrap();
    assert_eq!(s.camera.fov, 30.0);
}

#[test]
fn display_fov_marks_only_a_changed_project_default_for_saving() {
    let mut s = session();
    execute(&mut s, "camera.add", &json!({})).unwrap();
    for selection in [json!({}), json!({"index": 0})] {
        execute(&mut s, "camera.select", &selection).unwrap();
        let next = json!({"fov": s.doc.project.display.fov + 5.0});
        s.modified = false;
        execute(&mut s, "display.set", &next).unwrap();
        assert!(s.modified);

        s.modified = false;
        execute(&mut s, "camera.set", &json!({"fov": 30})).unwrap();
        assert!(!s.modified);
        execute(&mut s, "display.set", &next).unwrap();
        assert!(!s.modified);
        assert_eq!(s.camera.fov, s.doc.project.display.fov);
    }
}

#[test]
fn a_stale_lens_edit_never_reaches_a_different_selection() {
    let mut s = session();
    for name in ["First", "Second"] {
        execute(&mut s, "camera.add", &json!({"name": name})).unwrap();
    }
    let first = execute(&mut s, "camera.select", &json!({"index": 0})).unwrap();
    execute(&mut s, "camera.select", &json!({"index": 1})).unwrap();
    let view = s.camera;
    let default = s.doc.project.display.fov;
    for id in ["camera.options", "camera.set", "display.set"] {
        let params = json!({"expectedSelection": first["selectionToken"], "fov": 70, "yaw": 80, "frameOpacity": 0.25});
        assert!(execute(&mut s, id, &params).is_err(), "{id}");
        assert_eq!(s.camera, view);
        assert_eq!(s.doc.project.display.fov, default);
        assert_eq!(s.doc.project.cameras[1].edited_fov, None);
    }
}

#[test]
fn changes_belong_to_one_camera_and_the_lock_protects_its_lens_and_pose() {
    let mut s = session();
    let default = s.doc.project.display.fov;
    execute(&mut s, "camera.set", &json!({"fov": 20})).unwrap();
    execute(&mut s, "camera.add", &json!({"name": "Shot"})).unwrap();
    execute(&mut s, "camera.select", &json!({"index": 0})).unwrap();
    execute(&mut s, "camera.options", &json!({"fov": 60})).unwrap();
    assert_eq!(s.doc.project.display.fov, default);
    execute(&mut s, "camera.select", &json!({})).unwrap();
    assert_eq!(s.camera.fov, default);
    execute(&mut s, "camera.select", &json!({"index": 0})).unwrap();
    assert_eq!(s.camera.fov, 60.0);
    execute(&mut s, "camera.restore", &json!({})).unwrap();
    assert_eq!(s.camera.fov, 20.0);
    let lens = execute(&mut s, "camera.options", &json!({"focalLength": 50})).unwrap();
    assert!((s.camera.fov - 2.0 * 0.24_f32.atan().to_degrees()).abs() < 0.001);
    assert!((lens["focalLength"].as_f64().unwrap() - 50.0).abs() < 0.001);
    execute(&mut s, "camera.update", &json!({})).unwrap();
    execute(&mut s, "camera.options", &json!({"locked": true})).unwrap();
    for id in ["camera.set", "display.set", "camera.options", "camera.update"] {
        assert!(execute(&mut s, id, &json!({"fov": 70})).is_err(), "{id}");
    }
    let before = s.camera;
    let exposure = s.doc.project.display.env_exposure;
    let requested = if exposure > 0.0 { -1.0 } else { 1.0 };
    assert!(execute(&mut s, "display.set", &json!({"fov": 70, "exposure": requested})).is_err());
    for fov in [json!(null), json!("wide")] {
        assert!(execute(&mut s, "camera.set", &json!({"fov": fov, "yaw": 80})).is_err(), "{fov}");
        assert!(execute(&mut s, "display.set", &json!({"fov": fov, "exposure": requested})).is_err(), "{fov}");
    }
    assert_eq!(s.camera, before);
    assert_eq!(s.doc.project.display.fov, default);
    assert_eq!(s.doc.project.display.env_exposure, exposure);
    execute(&mut s, "display.set", &json!({"exposure": requested})).unwrap();
    assert_eq!(s.doc.project.display.env_exposure, requested);
    execute(&mut s, "camera.set", &json!({"yaw": 80})).unwrap();
    assert_ne!(s.camera, before);

    execute(&mut s, "camera.orbit", &json!({"dx": 40})).unwrap();
    assert_eq!(execute(&mut s, "camera.restore", &json!({})).unwrap()["fov"], lens["fov"]);
}

fn updated_shot() -> Session {
    let mut s = session();
    execute(&mut s, "camera.set", &json!({"fov": 20})).unwrap();
    execute(&mut s, "camera.add", &json!({"name": "Shot"})).unwrap();
    execute(&mut s, "camera.select", &json!({"index": 0})).unwrap();
    execute(&mut s, "camera.set", &json!({"fov": 35, "yaw": 40})).unwrap();
    execute(&mut s, "camera.update", &json!({})).unwrap();
    s
}

#[test]
fn locked_presets_block_history_replacements_without_losing_the_step() {
    let mut s = updated_shot();
    execute(&mut s, "edit.undo", &json!({})).unwrap();

    for (command, saved, after) in [("edit.redo", 20.0, 35.0), ("edit.undo", 35.0, 20.0)] {
        execute(&mut s, "camera.options", &json!({"locked": true})).unwrap();
        let history = execute(&mut s, "edit.history", &json!({})).unwrap();
        let before = s.doc.project.cameras.clone();
        assert!(execute(&mut s, command, &json!({})).is_err());
        assert_eq!(s.doc.project.cameras, before);
        assert_eq!(execute(&mut s, "edit.history", &json!({})).unwrap(), history);
        assert_eq!(execute(&mut s, "camera.restore", &json!({})).unwrap()["fov"], saved);

        execute(&mut s, "camera.options", &json!({"locked": false})).unwrap();
        execute(&mut s, command, &json!({})).unwrap();
        assert_eq!(execute(&mut s, "camera.restore", &json!({})).unwrap()["fov"], after);
    }
}

#[test]
fn working_lens_survives_history_reselection_and_reopening() {
    let mut s = updated_shot();
    execute(&mut s, "camera.options", &json!({"fov": 55})).unwrap();
    for (command, saved) in [("edit.undo", 20.0), ("edit.redo", 35.0), ("edit.undo", 20.0)] {
        execute(&mut s, command, &json!({})).unwrap();
        assert_eq!(s.camera.fov, 55.0);
        let shot = &s.doc.project.cameras[0];
        assert_eq!(shot.fov, saved);
        assert_eq!(shot.edited_fov, Some(s.camera.fov));
        execute(&mut s, "camera.select", &json!({})).unwrap();
        assert_eq!(execute(&mut s, "camera.select", &json!({"index": 0})).unwrap()["fov"], 55.0);
    }

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("working.tcraft");
    execute(&mut s, "file.saveAs", &json!({"path": path})).unwrap();
    execute(&mut s, "file.open", &json!({"path": path})).unwrap();
    assert_eq!(execute(&mut s, "camera.select", &json!({"index": 0})).unwrap()["fov"], 55.0);
    assert_eq!(execute(&mut s, "camera.restore", &json!({})).unwrap()["fov"], 20.0);
}

#[test]
fn selection_tokens_protect_update_and_restore_across_selection_and_document_changes() {
    let mut s = updated_shot();
    let first = execute(&mut s, "camera.list", &json!({})).unwrap()["selectionToken"].clone();
    execute(&mut s, "camera.add", &json!({"name": "Other"})).unwrap();
    s.doc.project.cameras[1].name = "Shot".into();
    let selected = execute(&mut s, "camera.select", &json!({"index": 1})).unwrap();
    let token = &selected["selectionToken"];
    execute(&mut s, "camera.options", &json!({"fov": 60})).unwrap();

    for cmd in ["camera.update", "camera.restore"] {
        for stale in [first.clone(), json!(null), json!("bad")] {
            assert!(execute(&mut s, cmd, &json!({"expectedSelection": stale})).is_err());
        }
    }
    assert_eq!(s.doc.project.cameras[1].edited_fov, Some(60.0));
    assert_ne!(&first, token);

    execute(&mut s, "camera.remove", &json!({"index": 0})).unwrap();
    let guard = json!({"expectedSelection": token});
    execute(&mut s, "camera.update", &guard).unwrap();
    assert_eq!(s.doc.project.cameras[0].fov, 60.0);
    execute(&mut s, "camera.options", &json!({"fov": 45})).unwrap();
    execute(&mut s, "camera.options", &json!({"locked": true})).unwrap();
    assert_eq!(execute(&mut s, "camera.restore", &guard).unwrap()["fov"], 60.0);

    let mut replacement = updated_shot();
    for cmd in ["camera.update", "camera.restore"] {
        assert!(execute(&mut replacement, cmd, &json!({"expectedSelection": first})).is_err());
    }
}

#[test]
fn undo_of_a_different_camera_keeps_the_working_lens_and_lock() {
    let mut s = session();
    execute(&mut s, "camera.add", &json!({"name": "A"})).unwrap();
    execute(&mut s, "camera.select", &json!({"index": 0})).unwrap();
    execute(&mut s, "camera.add", &json!({"name": "B"})).unwrap();
    execute(&mut s, "camera.options", &json!({"fov": 30})).unwrap();
    execute(&mut s, "camera.options", &json!({"locked": true, "frameOpacity": 0.25})).unwrap();
    for (cmd, count) in [("edit.undo", 1), ("edit.redo", 2)] {
        execute(&mut s, cmd, &json!({})).unwrap();
        let list = execute(&mut s, "camera.list", &json!({})).unwrap();
        assert_eq!(list["cameras"].as_array().unwrap().len(), count);
        assert_eq!(list["selected"], 0);
        let camera = &list["cameras"][0];
        assert_eq!(camera["editedFov"], 30.0);
        assert_eq!(camera["locked"], true);
        assert_eq!(camera["frameOpacity"], 0.25);
    }
}

#[test]
fn undo_of_removal_distinguishes_identical_presets() {
    let mut s = session();
    for name in ["Shot", "Other"] {
        execute(&mut s, "camera.add", &json!({"name": name})).unwrap();
    }
    // Imported cameras can share the same name and pose
    s.doc.project.cameras[1].name = "Shot".into();
    execute(&mut s, "camera.select", &json!({"index": 0})).unwrap();
    execute(&mut s, "camera.options", &json!({"locked": true})).unwrap();
    execute(&mut s, "camera.select", &json!({"index": 1})).unwrap();
    execute(&mut s, "camera.remove", &json!({"index": 0})).unwrap();
    execute(&mut s, "edit.undo", &json!({})).unwrap();
    let list = execute(&mut s, "camera.list", &json!({})).unwrap();
    assert_eq!(list["selected"], 1);
    assert_eq!(list["cameras"][0]["locked"], true);
    assert_eq!(list["cameras"][1]["locked"], false);
}

#[test]
fn two_imported_cameras_keep_distinct_frames_and_lenses_after_reopening() {
    let mut s = session();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("two.gltf");
    let file = json!({
        "asset": {"version": "2.0"},
        "buffers": [{"byteLength": 36, "uri": "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],
        "bufferViews": [{"buffer": 0, "byteLength": 36}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0,0,0], "max": [1,1,0]}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "cameras": [
            {"name": "Wide", "type": "perspective", "perspective": {"aspectRatio": 2, "yfov": 0.8, "znear": 0.1}},
            {"name": "Wide", "type": "orthographic", "orthographic": {"xmag": 1, "ymag": 2, "znear": 0.1, "zfar": 10}}
        ],
        "nodes": [{"mesh": 0}, {"camera": 0, "translation": [0.5, 0.5, 4]}, {"camera": 1, "translation": [0.5, 0.5, 3]}],
        "scenes": [{"nodes": [0,1,2]}], "scene": 0
    });
    std::fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
    execute(&mut s, "file.new", &json!({"mesh": path, "resolution": 128})).unwrap();
    let first = execute(&mut s, "camera.select", &json!({"index": 0})).unwrap();
    assert_eq!(first["frameAspect"], 2.0);
    let wide = s.camera.proj(2.0);
    let square = s.camera.proj(1.0);
    assert!((wide.x_axis.x - square.x_axis.x).abs() < 0.0001);
    execute(&mut s, "camera.options", &json!({"frameOpacity": 0.25, "fov": 30})).unwrap();
    execute(&mut s, "camera.options", &json!({"locked": true})).unwrap();
    let save = dir.path().join("two.tcraft");
    execute(&mut s, "file.saveAs", &json!({"path": save})).unwrap();
    execute(&mut s, "project.new", &json!({})).unwrap();
    execute(&mut s, "file.open", &json!({"path": save})).unwrap();
    let list = execute(&mut s, "camera.list", &json!({})).unwrap();
    let cameras = &list["cameras"];
    assert_eq!(cameras[0]["frameOpacity"], 0.25);
    assert_eq!(cameras[0]["locked"], true);
    assert_eq!(cameras[0]["editedFov"], 30.0);
    assert_eq!(cameras[1]["locked"], false);
    assert_eq!(execute(&mut s, "camera.select", &json!({"index": 1})).unwrap()["frameAspect"], 0.5);
    assert!(s.camera.ortho);
    assert_eq!(execute(&mut s, "camera.list", &json!({})).unwrap()["selected"], 1);
    execute(&mut s, "camera.options", &json!({"frameOpacity": 0.4})).unwrap();
    execute(&mut s, "camera.rename", &json!({"index": 1, "to": "Tall"})).unwrap();
    execute(&mut s, "edit.undo", &json!({})).unwrap();
    execute(&mut s, "camera.orbit", &json!({"dx": 30})).unwrap();
    assert_eq!(execute(&mut s, "camera.restore", &json!({})).unwrap()["frameAspect"], 0.5);
    execute(&mut s, "camera.add", &json!({"name": "Copy"})).unwrap();
    let copied = execute(&mut s, "camera.list", &json!({})).unwrap();
    assert_eq!(copied["cameras"][2]["frameOpacity"], copied["cameras"][1]["frameOpacity"]);
    assert_eq!(copied["cameras"][0]["frameOpacity"], 0.25);
    assert!(execute(&mut s, "camera.select", &json!({})).unwrap()["frameAspect"].is_null());
}
