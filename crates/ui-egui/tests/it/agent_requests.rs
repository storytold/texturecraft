//! Agent requests in the open window (the ArtCraft Launcher's switch): files are opened and saved
//! only in the agent folders, and the person's unsaved work and preferences stay out of reach.

use egui_kittest::Harness;
use serde_json::{Value, json};
use texturecraft_automation::AuthorizedWorkspace;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::agents::AgentScope;
use texturecraft_ui_egui::control::{handle, handle_agent};

use crate::temp_dir::TempDir;

fn harness(modified: bool) -> Harness<'static, TextureCraftApp> {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    session.modified = modified;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.run_steps(2);
    h
}

fn scope(folder: &std::path::Path) -> AgentScope {
    AgentScope { workspace: AuthorizedWorkspace::new(Some(folder), Some(folder)).unwrap() }
}

fn path_text(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn an_agent_opens_and_saves_only_in_its_folders() {
    let (folder, outside) = (TempDir::new("agent-folder"), TempDir::new("agent-outside"));
    let scope = scope(&folder);
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    let agent = |app: &mut TextureCraftApp, method: &str, params: Value| handle_agent(app, &ctx, method, &params, &scope);

    // Host paths are refused, through the file tools and through engine commands alike.
    let elsewhere = path_text(&outside.join("x"));
    assert_eq!(agent(app, "project.save", json!({"path": elsewhere}))["ok"], false);
    assert_eq!(agent(app, "command.run", json!({"id": "file.saveAs", "params": {"path": path_text(&outside.join("y.tcraft"))}}))["ok"], false);
    assert_eq!(agent(app, "command.run", json!({"id": "material.save", "params": {"path": path_text(&outside.join("m.tcmat"))}}))["ok"], false);
    // Menu items that write the project's own file, and preferences that name folders, are the person's.
    assert_eq!(agent(app, "ui.menu.invoke", json!({"id": "file.save"}))["ok"], false);
    let prefs = serde_json::to_value(&app.ui.prefs).unwrap();
    assert_eq!(agent(app, "ui.set", json!({"prefs": prefs}))["ok"], false);
    // UI methods that name a file on this computer (a picker answer, a drop, a PBR source) are the person's too.
    let photo = path_text(&outside.join("photo.png"));
    for (method, params) in
        [("ui.pick", json!({"files": [photo]})), ("ui.drop", json!({"paths": [photo]})), ("ui.pbr.open", json!({"path": path_text(&outside)}))]
    {
        let r = agent(app, method, params);
        assert_eq!(r["ok"], false, "{method}: {r}");
    }
    assert!(agent(app, "ui.pick", json!({"cancel": true}))["error"].as_str().is_none_or(|e| !e.contains("this computer")), "cancelling a picker names no file");
    assert!(std::fs::read_dir(&*outside).unwrap().next().is_none(), "something was written outside the agent folder");
    // The person's libraries (brush presets, export presets, templates) are files outside the folders.
    for (id, params) in [
        ("brush.preset.store", json!({"name": "Agent ink"})),
        ("brush.preset.rename", json!({"name": "Agent ink", "to": "Other"})),
        ("brush.preset.delete", json!({"name": "Agent ink"})),
        ("export.preset.save", json!({"preset": {"name": "Agent preset", "maps": []}})),
        ("export.preset.remove", json!({"name": "Agent preset"})),
        ("project.template.save", json!({"name": "Agent template"})),
    ] {
        let r = agent(app, "command.run", json!({"id": id, "params": params}));
        assert!(r["error"].as_str().is_some_and(|e| e.contains("libraries")), "{id}: {r}");
    }
    assert!(agent(app, "ui.menu.invoke", json!({"id": "brush.preset.store"}))["error"].as_str().is_some_and(|e| e.contains("libraries")));
    assert!(app.session.brush_presets.find("Agent ink").is_none());

    // Inside the folder: saved there, and the window keeps the file's real path for Save and the title.
    let saved = agent(app, "project.save", json!({"path": "made"}));
    assert_eq!(saved["ok"], true, "{saved}");
    let made = folder.join("made.tcraft");
    assert!(made.is_file());
    assert_eq!(app.session.path.as_deref(), Some(path_text(&made).as_str()));
    // Without a path: the project's own file, which is in the folder now.
    assert_eq!(agent(app, "project.save", json!({}))["ok"], true);
    // Even when the person's project had the same relative name (relative to the working folder).
    app.session.path = Some("made.tcraft".into());
    let opened = agent(app, "project.open", json!({"path": "made.tcraft"}));
    assert_eq!(opened["ok"], true, "{opened}");
    assert_eq!(app.session.path.as_deref(), Some(path_text(&made).as_str()));

    let folders = agent(app, "agent.folders", json!({}));
    assert_eq!(folders["result"]["write_folder"], json!(path_text(&folder)), "{folders}");
    assert_eq!(folders["result"]["confined"], true);

    // The person's own `--control` channel is not held to the agent folders.
    let mine = outside.join("mine.tcraft");
    let r = handle(app, &ctx, "command.run", &json!({"id": "file.saveAs", "params": {"path": path_text(&mine)}}));
    assert_eq!(r["ok"], true, "{r}");
    assert!(mine.is_file());
}

#[test]
fn reload_cameras_uses_only_the_embedded_copy_or_an_agent_path() {
    let folder = TempDir::new("agent-camera-reload");
    let scope = scope(&folder);
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    let method = "mesh.reimportWithCameras";
    let mesh = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
    std::fs::write(folder.join("new.obj"), mesh).unwrap();
    app.session = texturecraft_engine::Session::from_mesh_bytes("old.obj", mesh, 128, "scene").unwrap();

    for enabled in [true, false] {
        let params = json!({"importCameras": enabled, "path": null});
        assert_eq!(handle(app, &ctx, method, &params)["ok"], true);
        assert_eq!(app.session.doc.project.mesh_import_cameras, enabled);
    }

    let enabled = json!({"importCameras":true});
    assert_eq!(handle(app, &ctx, method, &enabled)["ok"], true);
    assert!(app.session.doc.project.mesh_import_cameras);
    let path = json!({"path":"new.obj","importCameras":false});
    assert_eq!(handle(app, &ctx, method, &path)["ok"], false);
    assert_eq!(handle_agent(app, &ctx, method, &json!({"path":"new.obj"}), &scope)["ok"], false);
    assert!(app.session.doc.project.mesh_import_cameras);
    assert_eq!(handle_agent(app, &ctx, method, &path, &scope)["ok"], true);
    assert!(!app.session.doc.project.mesh_import_cameras);
    assert_eq!(app.session.doc.project.mesh_file, "new.obj");
}

/// Two identically named views start at the same pose. Only one lens changes on reload
fn identical_bookmarks(refreshed_index: usize) -> (texturecraft_engine::Session, Vec<u8>, texturecraft_engine::core::Camera) {
    let camera = |fov| json!({"name":"Shot","type":"perspective","perspective":{"yfov":fov,"znear":0.1}});
    let mesh = serde_json::to_vec(&json!({
        "asset":{"version":"2.0"},
        "buffers":[{"byteLength":36,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],
        "bufferViews":[{"buffer":0, "byteLength":36}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "cameras":[camera(0.8), camera(0.5)],
        "nodes":[{"mesh":0},{"camera":0,"translation":[0.5,0.5,4.0]},{"camera":1,"translation":[0.5,0.5,4.0]}],
        "scenes":[{"nodes":[0,1,2]}],"scene":0
    }))
    .unwrap();
    let mut session = texturecraft_engine::Session::from_mesh_bytes("shot.gltf", &mesh, 128, "scene").unwrap();
    let views = &mut session.doc.project.cameras;
    let unchanged_index = 1 - refreshed_index;
    let refreshed = views[refreshed_index].clone();
    assert_ne!(views[unchanged_index].fov, refreshed.fov);
    views[refreshed_index] = views[unchanged_index].clone();
    session.doc.project.mesh_import_cameras = true;
    (session, mesh, refreshed)
}

fn reload_during_imported_glide(method: &str, changed: bool) {
    let folder = TempDir::new("agent-reload-bookmark");
    let scope = scope(&folder);
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    let remove_first = method == "remove";
    let refreshed_index = usize::from(!remove_first);
    let unchanged_index = 1 - refreshed_index;
    let (mut session, mesh, refreshed) = identical_bookmarks(refreshed_index);
    if remove_first {
        session.doc.project.cameras.insert(0, texturecraft_engine::core::Camera::default());
    }
    h.state_mut().session = session;
    h.run_steps(3);

    let app = h.state_mut();
    let start = app.session.camera;
    if changed {
        app.run("camera.bookmark2", json!({})).unwrap();
    } else {
        app.run("camera.select", json!({"index": unchanged_index + usize::from(remove_first)})).unwrap();
    }
    if remove_first {
        let request = json!({"id":"camera.remove","params":{"index":0}});
        assert_eq!(handle(app, &ctx, "command.run", &request)["ok"], true);
    }
    let params = json!({"importCameras": true});
    match method {
        "file.changeMesh" => {
            let path = folder.join("updated.gltf");
            std::fs::write(&path, mesh).unwrap();
            app.run(method, json!({"path": path, "importCameras": true})).unwrap();
        }
        "file.reimportMesh" | "remove" => {
            app.run("file.reimportMesh", params).unwrap();
        }
        "command.run" => {
            let request = json!({"id":"file.reimportMesh","params":params});
            assert_eq!(handle(app, &ctx, method, &request)["ok"], true);
        }
        "bridge" => assert_eq!(handle(app, &ctx, "mesh.reimportWithCameras", &params)["ok"], true),
        "mesh.reimport" => assert_eq!(handle_agent(app, &ctx, method, &json!({}), &scope)["ok"], true),
        _ => assert_eq!(handle_agent(app, &ctx, method, &params, &scope)["ok"], true),
    }
    assert_eq!(app.session.doc.project.cameras[refreshed_index], refreshed);
    assert_eq!(app.session.camera, start, "{method} changed the live frame");
    h.run_steps(60);
    let session = &h.state().session;
    if changed {
        assert_eq!(session.camera, start, "{method} resumed the old bookmark");
    } else {
        assert_ne!(session.camera, start);
        assert_eq!(texturecraft_engine::camera_cmds::current(session), Some(unchanged_index));
    }
}

#[test]
fn desktop_reload_drops_an_ambiguous_glide_after_undo_or_redo() {
    for redo in [false, true] {
        let mut h = harness(false);
        let ctx = h.ctx.clone();
        let (mut session, _, refreshed) = identical_bookmarks(usize::from(!redo));
        session.doc.project.cameras.insert(0, texturecraft_engine::core::Camera::default());
        h.state_mut().session = session;
        h.run_steps(3);

        let app = h.state_mut();
        app.run("camera.remove", json!({"index":0})).unwrap();
        if redo {
            app.run("edit.undo", json!({})).unwrap();
        }
        let start = app.session.camera;
        app.run("camera.bookmark2", json!({})).unwrap();
        if redo {
            let request = json!({"id":"edit.redo"});
            assert_eq!(handle(app, &ctx, "command.run", &request)["ok"], true);
        } else {
            app.run("edit.undo", json!({})).unwrap();
        }
        app.run("file.reimportMesh", json!({})).unwrap();
        let moved_to = if redo { 0 } else { 2 };
        assert_eq!(app.session.doc.project.cameras[moved_to], refreshed);
        assert_eq!(app.session.camera, start);
        h.run_steps(60);
        assert_eq!(h.state().session.camera, start);
    }
}

#[test]
fn desktop_reload_after_undoing_a_rename_stops_only_bookmark_glides() {
    for (view, control) in [("camera.bookmark2", false), ("camera.select", true), ("camera.view.back", true)] {
        let mut h = harness(false);
        let ctx = h.ctx.clone();
        let (session, _, refreshed) = identical_bookmarks(1);
        h.state_mut().session = session;
        h.run_steps(3);

        let app = h.state_mut();
        app.run("camera.rename", json!({"index":1, "to":"Local"})).unwrap();
        assert!(!app.session.doc.project.cameras[1].from_mesh);
        let start = app.session.camera;
        let params = if view == "camera.select" { json!({"index":1}) } else { json!({}) };
        app.run(view, params).unwrap();
        if control {
            assert_eq!(handle(app, &ctx, "command.run", &json!({"id":"edit.undo"}))["ok"], true);
        } else {
            app.run("edit.undo", json!({})).unwrap();
        }
        assert!(app.session.doc.project.cameras[1].from_mesh);
        app.run("file.reimportMesh", json!({"importCameras":true})).unwrap();
        assert_eq!(app.session.doc.project.cameras[1], refreshed);
        assert_eq!(app.session.camera, start);
        h.run_steps(60);
        let camera = h.state().session.camera;
        if view == "camera.view.back" {
            assert!((camera.eye() - camera.target).normalize().z < -0.999);
        } else {
            assert_eq!(camera, start, "{view} resumed the old bookmark");
        }
    }
}

#[test]
fn desktop_reload_keeps_a_glide_after_an_unrelated_undo() {
    let mut h = harness(false);
    h.state_mut().session = identical_bookmarks(1).0;
    h.run_steps(3);
    let app = h.state_mut();
    app.run("layer.add.fill", json!({"roughness":0.5})).unwrap();
    app.run("camera.bookmark1", json!({})).unwrap();
    app.run("edit.undo", json!({})).unwrap();
    app.run("file.reimportMesh", json!({})).unwrap();
    h.run_steps(60);
    assert_eq!(texturecraft_engine::camera_cmds::current(&h.state().session), Some(0));
}

#[test]
fn desktop_reload_follows_the_replaced_bookmark_after_an_earlier_removal() {
    reload_during_imported_glide("remove", true);
}

#[test]
fn desktop_reload_follows_the_unchanged_bookmark_after_an_earlier_removal() {
    reload_during_imported_glide("remove", false);
}

#[test]
fn desktop_reload_cancels_the_glide_to_a_replaced_bookmark() {
    reload_during_imported_glide("file.reimportMesh", true);
    reload_during_imported_glide("file.changeMesh", true);
    reload_during_imported_glide("command.run", true);
    reload_during_imported_glide("bridge", true);
}

#[test]
fn agent_reload_cancels_the_glide_to_a_replaced_bookmark() {
    reload_during_imported_glide("mesh.reimport", true);
    reload_during_imported_glide("mesh.reimportWithCameras", true);
}

#[test]
fn agent_reload_keeps_a_glide_to_an_unchanged_bookmark() {
    reload_during_imported_glide("mesh.reimportWithCameras", false);
}

#[test]
fn agent_reload_only_interrupts_a_camera_glide_when_it_reframes_the_mesh() {
    let folder = TempDir::new("agent-reload-glide");
    let scope = scope(&folder);
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    let mesh = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
    h.state_mut().session = texturecraft_engine::Session::from_mesh_bytes("mesh.obj", mesh, 128, "scene").unwrap();

    h.run_steps(3);
    for (method, params) in [("mesh.reimport", json!({})), ("mesh.reimportWithCameras", json!({"importCameras": true}))] {
        for failure in [true, false] {
            h.state_mut().run("camera.set", json!({"yaw": 70, "pitch": 30})).unwrap();
            // Issue the reload before the next frame, while the glide is still pending
            h.state_mut().run("camera.view.back", json!({})).unwrap();
            let before = h.state().session.camera;
            let mut request = params.clone();
            if failure {
                request["path"] = json!("missing.obj");
            }
            let reply = handle_agent(h.state_mut(), &ctx, method, &request, &scope);
            assert_eq!(reply["ok"], !failure, "{method} {reply}");
            let after = h.state().session.camera;
            h.run_steps(60);
            let final_view = h.state().session.camera;
            if failure {
                assert_eq!(after, before);
                assert_ne!(final_view, before);
                assert!((final_view.eye() - final_view.target).normalize().z < -0.999);
            } else {
                assert_ne!(after, before);
                assert_eq!(final_view, after, "{method} resumed the previous glide");
            }
        }
    }
}

#[test]
fn an_agent_keeps_the_project_with_unsaved_changes() {
    let folder = TempDir::new("agent-unsaved");
    let scope = scope(&folder);
    let mut h = harness(true);
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    let project = app.session.project_id;
    for (method, params) in [
        ("project.open", json!({"path": "other.tcraft"})),
        ("mesh.import", json!({"path": "other.glb"})),
        ("command.run", json!({"id": "file.close"})),
        ("command.run", json!({"id": "project.new"})),
        ("ui.menu.invoke", json!({"id": "project.new"})),
    ] {
        let r = handle_agent(app, &ctx, method, &params, &scope);
        assert_eq!(r["ok"], false, "{method} {params}: {r}");
        assert!(r["error"].as_str().unwrap_or_default().contains("unsaved"), "{r}");
    }
    assert!(app.session.project_open && app.session.project_id == project, "the person's project was replaced");
    // Once saved, the agent may move on.
    assert_eq!(handle_agent(app, &ctx, "project.save", &json!({"path": "kept"}), &scope)["ok"], true);
    assert_eq!(handle_agent(app, &ctx, "command.run", &json!({"id": "file.close"}), &scope)["ok"], true);
}

#[test]
fn an_agent_cannot_replace_the_project_while_a_bake_runs() {
    let folder = TempDir::new("agent-baking");
    let scope = scope(&folder);
    let mut h = harness(false);
    crate::close_unsaved::start_a_long_bake(&mut h);
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    let project = app.session.project_id;

    for (method, params) in [
        ("project.open", json!({"path": "other.tcraft"})),
        ("mesh.import", json!({"path": "other.glb"})),
        ("ui.menu.invoke", json!({"id": "file.close"})),
        ("ui.menu.invoke", json!({"id": "project.new"})),
        ("ui.menu.invoke", json!({"id": "project.sample"})),
    ] {
        let r = handle_agent(app, &ctx, method, &params, &scope);
        assert!(r["error"].as_str().unwrap_or_default().contains("a bake is running"), "{method} {params}: {r}");
    }

    assert!(app.session.project_id == project && app.bake.is_some(), "the project and its bake stay");
    app.cancel_bake();
}

/// An agent can't grant or keep its own permission: the consent (`connectAgents`) and the agent
/// settings change only through Edit › Settings' OK, a person's click. Requests over the agent link
/// that open the Settings window or patch the UI state leave them, and the saved file, as they were.
#[test]
fn an_agent_cannot_turn_on_its_own_consent() {
    use texturecraft_automation::agents::{read_connect_agents, read_settings, write_settings};
    let (folder, settings_dir) = (TempDir::new("agent-consent-folder"), TempDir::new("agent-consent-settings"));
    let scope = scope(&folder);
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    let saved = craft::control::agents::AgentSettings::default();
    write_settings(&settings_dir, &saved, false).unwrap();
    let save_dir = settings_dir.to_path_buf();
    let switch = craft::control::agents::AgentSwitch::fixed(false, false);
    let agents = texturecraft_ui_egui::agents::Agents::new(
        Some(settings_dir.to_path_buf()),
        "TextureCraft test".into(),
        switch,
        saved.clone(),
        false,
        Box::new(move |settings, connect| write_settings(&save_dir, settings, connect)),
    );
    h.state_mut().agents = Some(agents);

    let attempts = [
        ("ui.menu.invoke", json!({"id": "ui.settings"})),
        ("ui.set", json!({"windows": {"settings": true}})),
        ("ui.set", json!({"connectAgents": true, "agents": {"connectAgents": true, "controlPort": 7878}})),
        ("command.run", json!({"id": "ui.settings"})),
        ("project.save", json!({"path": format!("../{}/agents.json", settings_dir.file_name().unwrap().to_string_lossy())})),
    ];
    for (method, params) in attempts {
        let app = h.state_mut();
        let _ = handle_agent(app, &ctx, method, &params, &scope);
        h.run_steps(2);
    }
    let app = h.state_mut();
    let agents = app.agents.as_ref().unwrap();
    assert!(!agents.connect_agents() && !agents.allowed(), "an agent request changed the consent");
    assert!(!read_connect_agents(&settings_dir), "an agent request saved a consent");
    assert_eq!(read_settings(&settings_dir), saved, "an agent request changed the saved agent settings");
}
