//! Camera import on mesh replacement and reimport

use serde_json::{Value, json};
use texturecraft_engine::{Session, execute};

fn scene(shot: f64, other: &str) -> Vec<u8> {
    let camera = |name: &str, fov| json!({"name": name, "type":"perspective", "perspective":{"yfov": fov, "znear":0.1}});
    serde_json::to_vec(&json!({
        "asset":{"version":"2.0"},
        "buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],
        "bufferViews":[{"buffer":0, "byteLength":36}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "cameras":[camera("Shot",shot), camera(other,0.6)],
        "nodes":[{"mesh":0},{"camera":0,"translation":[0.5,0.5,4.0]},{"camera":1,"translation":[0.5,0.5,3.0]}],
        "scenes":[{"nodes":[0,1,2]}],"scene":0
    }))
    .unwrap()
}

#[test]
fn reload_cameras_updates_imports_in_place_and_remembers_the_choice() {
    let mut s = Session::from_mesh_bytes("shot.gltf", &scene(0.8, "Side"), 128, "scene").unwrap();
    execute(&mut s, "camera.add", &json!({"name":"My view"})).unwrap();
    let before = s.doc.project.cameras.clone();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("updated.gltf");
    std::fs::write(&path, scene(0.5, "New")).unwrap();
    execute(&mut s, "file.changeMesh", &json!({"path":path})).unwrap();
    assert_eq!(s.doc.project.cameras, before);

    execute(&mut s, "file.reimportMesh", &json!({"importCameras":true})).unwrap();
    let cameras = &s.doc.project.cameras;
    assert_eq!(cameras.len(), 4);
    assert!((cameras[0].fov - 0.5_f32.to_degrees()).abs() < 0.001);
    assert_eq!(cameras[1..3], before[1..3]);
    assert_eq!(cameras[3].name, "New");

    let mut reopened = Session::from_project_bytes(&s.to_project_bytes().unwrap()).unwrap();
    assert_eq!(reopened.doc.project.cameras, *cameras);
    std::fs::write(&path, scene(0.7, "My view")).unwrap();
    execute(&mut reopened, "file.reimportMesh", &json!({"path":path})).unwrap();
    let refreshed = &reopened.doc.project.cameras;
    assert_eq!(refreshed.len(), 4);
    assert!((refreshed[0].fov - 0.7_f32.to_degrees()).abs() < 0.001);
    assert_eq!(refreshed[2], before[2], "a project view wins a name collision");

    let stable = refreshed.clone();
    std::fs::write(&path, scene(0.4, "Another")).unwrap();
    execute(&mut reopened, "file.changeMesh", &json!({"path":path,"importCameras":false})).unwrap();
    execute(&mut reopened, "file.reimportMesh", &Value::Null).unwrap();
    assert_eq!(reopened.doc.project.cameras, stable);
}

#[test]
fn reload_cameras_rejects_bad_options_and_does_not_commit_a_failed_import() {
    let mut s = Session::from_mesh_bytes("shot.gltf", &scene(0.8, "Side"), 128, "scene").unwrap();
    let before = s.doc.project.clone();
    assert!(execute(&mut s, "file.reimportMesh", &json!({"importCameras":"no"})).is_err());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing.gltf");
    assert!(execute(&mut s, "file.changeMesh", &json!({"path":path,"importCameras":true})).is_err());
    assert_eq!(s.doc.project, before);
}

#[test]
fn reload_cameras_overflow_leaves_the_existing_project_reopenable() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("overflow.gltf");
    let mut s = Session::from_mesh_bytes("shot.gltf", &scene(0.8, "Side"), 128, "scene").unwrap();
    execute(&mut s, "layer.add.paint", &json!({"name":"Keep"})).unwrap();
    let before = s.doc.project.clone();
    let source = s.mesh_source.clone();

    // Yaw towards the origin overflows distance. Yaw away overflows target.x alone
    for yaw in [45.0_f64, -22.5] {
        let half_angle = yaw.to_radians() * 0.5;
        let mut mesh: Value = serde_json::from_slice(&scene(0.4, "Shot")).unwrap();
        mesh["nodes"][1]["translation"] = json!([3.3e38, 0.0, 3.3e38]);
        mesh["nodes"][1]["rotation"] = json!([0.0, half_angle.sin(), 0.0, half_angle.cos()]);
        let bytes = serde_json::to_vec(&mesh).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        assert!(execute(&mut s, "file.reimportMesh", &json!({"path":path,"importCameras":true})).is_err());
        assert_eq!(s.doc.project, before);
        assert_eq!(s.mesh_source, source);
        let reopened = Session::from_project_bytes(&s.to_project_bytes().unwrap()).unwrap();
        assert_eq!(reopened.doc.project.cameras, before.cameras);
        assert_eq!(reopened.doc.project.layers, before.layers);

        let new = Session::from_mesh_bytes("overflow.gltf", &bytes, 128, "new").unwrap();
        assert_eq!(new.doc.project.cameras.len(), 1);
        assert!(new.log.iter().any(|entry| entry.contains("camera") && entry.contains("skipped")));
        let mut back = Session::from_project_bytes(&new.to_project_bytes().unwrap()).unwrap();
        execute(&mut back, "file.reimportMesh", &json!({"importCameras":false})).unwrap();
        assert_eq!(back.doc.project.cameras, new.doc.project.cameras);
    }
}

#[test]
fn reload_cameras_change_mesh_keeps_renamed_and_legacy_views() {
    let mut s = Session::from_mesh_bytes("shot.gltf", &scene(0.8, "Side"), 128, "scene").unwrap();
    execute(&mut s, "camera.rename", &json!({"name":"Side","to":"Mine"})).unwrap();
    let legacy = serde_json::from_value(json!({"name":"Legacy","fov":51.0})).unwrap();
    s.doc.project.cameras.push(legacy);
    let before = s.doc.project.cameras.clone();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("changed.gltf");
    std::fs::write(&path, scene(0.4, "Mine")).unwrap();
    execute(&mut s, "file.changeMesh", &json!({"path":path,"importCameras":true})).unwrap();
    assert!((s.doc.project.cameras[0].fov - 0.4_f32.to_degrees()).abs() < 0.001);
    std::fs::write(&path, scene(0.6, "Legacy")).unwrap();
    execute(&mut s, "file.changeMesh", &json!({"path":path})).unwrap();
    assert_eq!(s.doc.project.cameras[1..], before[1..]);
}

#[test]
fn reload_cameras_matches_repeated_names_in_source_order() {
    let source = scene(0.9, "Shot");
    let mut s = Session::from_mesh_bytes("shot.gltf", &source, 128, "scene").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("updated.gltf");
    std::fs::write(&path, scene(0.5, "Shot")).unwrap();
    for clear in [false, true, false] {
        if clear {
            s.doc.project.cameras.clear();
        }
        execute(&mut s, "file.reimportMesh", &json!({"path":path,"importCameras":true})).unwrap();
        let cameras = &s.doc.project.cameras;
        assert_eq!(cameras.len(), 2);
        for (camera, fov) in cameras.iter().zip([0.5_f32, 0.6]) {
            assert_eq!(camera.name, "Shot");
            assert!((camera.fov - fov.to_degrees()).abs() < 0.001);
        }
    }
}
