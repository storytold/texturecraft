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
fn the_agent_cannot_grant_or_inspect_desktop_export_approvals() {
    let folder = TempDir::new("agent-export-folder");
    let scope = scope(&folder);
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    let chosen = path_text(&folder.join("chosen"));
    let file = path_text(&folder.join("project.tcraft"));
    app.ui.export_folders.insert(file.clone(), chosen.clone());
    let mut proposed = app.ui.export.clone();
    proposed.dir = path_text(&folder.join("other"));
    for patch in [json!({"export_folders": {(file.clone()): proposed.dir}}), json!({"export": proposed})] {
        assert_eq!(handle_agent(app, &ctx, "ui.set", &patch, &scope)["ok"], false);
    }
    assert_eq!(handle_agent(app, &ctx, "ui.set", &json!({"swap_views": true}), &scope)["ok"], true);
    assert!(app.ui.swap_views);
    assert_ne!(app.ui.export.dir, proposed.dir);
    let reply = handle_agent(app, &ctx, "ui.inspect", &Value::Null, &scope);
    let state = &reply["result"]["state"];
    assert_eq!(state["swap_views"], true);
    assert!(state.get("export_folders").is_none());
    assert!(state["export"].get("dir").is_none());
    let local = handle(app, &ctx, "ui.inspect", &Value::Null);
    assert_eq!(local["result"]["state"]["export_folders"][&file], chosen);
}

#[test]
fn resetting_the_layout_keeps_local_export_approvals() {
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    app.ui.export_folders.insert("model.tcraft".into(), "textures".into());

    assert_eq!(handle(app, &ctx, "ui.reset", &Value::Null)["ok"], true);
    assert_eq!(app.ui.export_folders["model.tcraft"], "textures");
}

#[test]
fn export_inspection_shows_the_live_draft_without_changing_preferences() {
    let folder = TempDir::new("agent-export-inspect");
    let scope = scope(&folder);
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    h.state_mut().ui.export.size = 1024;
    let mut saved = json!(h.state().ui.export);
    saved["size"] = json!(4096);
    h.state_mut().session.doc.project.export_settings = Some(saved);
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);

    let app = h.state_mut();
    for size in [4096, 2048] {
        let local = handle(app, &ctx, "ui.inspect", &Value::Null);
        let remote = handle_agent(app, &ctx, "ui.inspect", &Value::Null, &scope);
        assert_eq!(local["result"]["state"]["export"]["size"], size);
        assert_eq!(remote["result"]["state"]["export"]["size"], size);
        assert!(remote["result"]["state"]["export"].get("dir").is_none());
        assert_eq!(json!(app.ui)["export"]["size"], 1024);
        app.ui.export.size = 2048;
    }
}

#[test]
fn export_folder_errors_stay_on_the_desktop_when_the_destination_changes() {
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    let folder = TempDir::new("agent-export-notice");
    let scope = scope(&folder);
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    let blocked = folder.join("private-folder");
    std::fs::write(&blocked, b"not a directory").unwrap();
    h.state_mut().ui.prefs.language = "en".into();
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    h.state_mut().ui.export.dir = path_text(&blocked);
    h.state_mut().ui.export.tab = 2;
    h.run_steps(4);
    h.get_by_label("Open output directory").click();
    h.run_steps(2);

    let app = h.state_mut();
    assert!(blocked.is_file());
    app.ui.export.dir = path_text(&folder);
    assert!(app.run("unknown.visibleNotice", Value::Null).is_none());
    let local = handle(app, &ctx, "ui.inspect", &Value::Null);
    let remote = handle_agent(app, &ctx, "ui.inspect", &Value::Null, &scope);
    assert!(local["result"]["toasts"].to_string().contains("private-folder"));
    assert!(!remote.to_string().contains("private-folder"));
    assert!(remote["result"]["toasts"].to_string().contains("unknown.visibleNotice"));
    assert!(
        craft::ui::runtime::toast::snapshot(&h.ctx).into_iter().any(|(_, card)| card
            .toast
            .title
            .as_ref()
            .unwrap_or(&card.toast.message)
            .as_str()
            .contains("Could not open")
            && card.toast.politeness == craft::ui::contract::Politeness::Assertive)
    );
}

#[test]
fn export_agent_patches_open_as_complete_settings_even_after_clear() {
    let folder = TempDir::new("agent-export-init");
    let scope = scope(&folder);
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    let patch = |app: &mut TextureCraftApp, settings| {
        let request = json!({"id": "export.settings", "params": {"settings": settings}});
        handle_agent(app, &ctx, "command.run", &request, &scope)
    };

    for size in [512, 2048] {
        assert_eq!(patch(h.state_mut(), json!({"size": size, "sets": {"0": {"size": 1024}}}))["ok"], true);
        let stored = h.state().session.doc.project.export_settings.clone();
        assert!(stored.as_ref().unwrap().get("dir").is_none());
        h.state_mut().ui.windows.export = true;
        h.run_steps(4);
        assert_eq!(h.state().ui.export.size, size);
        assert_eq!(h.state().ui.export.sets[&0].size, Some(1024));
        h.state_mut().ui.windows.export = false;
        h.run_steps(2);
        assert_eq!(patch(h.state_mut(), json!({"size": "wrong"}))["ok"], false);
        assert_eq!(h.state().session.doc.project.export_settings, stored);
        assert_eq!(patch(h.state_mut(), json!({}))["ok"], true);
        assert_eq!(h.state().session.doc.project.export_settings, Some(json!({})));
    }
}

#[test]
fn export_agent_selects_the_current_texture_set_after_a_rename() {
    use egui_kittest::kittest::Queryable as _;

    let folder = TempDir::new("agent-export-rename");
    let scope = scope(&folder);
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    let patch = |app: &mut TextureCraftApp, settings| {
        let request = json!({"id": "export.settings", "params": {"settings": settings}});
        handle_agent(app, &ctx, "command.run", &request, &scope)
    };
    h.state_mut().ui.prefs.language = "en".into();
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    h.get_all_by_label("Save settings").last().unwrap().click();
    h.run_steps(4);
    assert!(!h.state().ui.windows.export);

    h.state_mut().run("textureSet.rename", json!({"ts": 0, "name": "First rename"})).unwrap();
    assert_eq!(patch(h.state_mut(), json!({"skip": [0]}))["ok"], true);
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    assert_eq!(h.state().ui.export.skip, [0]);
    h.state_mut().ui.windows.export = false;
    h.run_steps(2);

    let app = h.state_mut();
    app.run("textureSet.rename", json!({"ts": 0, "name": "Second rename"})).unwrap();
    let before = app.session.doc.project.export_settings.clone();
    let sets = json!({"0": {"size": 512}});
    assert_eq!(patch(app, json!({"sets": sets}))["ok"], false);
    assert_eq!(app.session.doc.project.export_settings, before);
    assert_eq!(patch(app, json!({"sets": sets, "skip": []}))["ok"], true);
    app.ui.windows.export = true;
    h.run_steps(4);
    assert!(h.state().ui.export.skip.is_empty());
    assert_eq!(h.state().ui.export.sets[&0].size, Some(512));
}

#[test]
fn export_agent_repairs_an_incomplete_setup_without_replacing_hidden_fields() {
    let folder = TempDir::new("agent-export-repair");
    let scope = scope(&folder);
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    let saved =
        json!({"dir": path_text(&folder.join("private")), "templates": {"Studio": app.session.export_preset("Separate maps").unwrap()}, "materialx": true});
    app.session.doc.project.export_settings = Some(saved.clone());
    let request = json!({"id": "export.settings", "params": {"settings": {"size": 512}}});
    let reply = handle_agent(app, &ctx, "command.run", &request, &scope);
    assert_eq!(reply["ok"], true);
    let stored = app.session.doc.project.export_settings.as_ref().unwrap();
    for field in ["dir", "templates", "materialx"] {
        assert_eq!(stored[field], saved[field]);
    }
    let restored: texturecraft_ui_egui::state::ExportUi = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(restored.size, 512);
}

#[test]
fn scoped_export_settings_allow_edits_without_disclosing_the_folder_or_templates() {
    let folder = TempDir::new("agent-export-options");
    let scope = scope(&folder);
    let mut h = harness(false);
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    let mut saved = json!(app.ui.export);
    saved["dir"] = json!(path_text(&folder.join("chosen")));
    saved["templates"] = json!({"Studio": app.session.export_preset("Separate maps").unwrap()});
    saved["materialx"] = json!(true);
    app.session.doc.project.export_settings = Some(saved.clone());
    let request = |params: Value| json!({"id": "export.settings", "params": params});
    let agent = |app: &mut TextureCraftApp, params| handle_agent(app, &ctx, "command.run", &request(params), &scope);

    let visible = agent(app, json!({}));
    assert_eq!(visible["result"]["materialx"], true);
    for key in ["dir", "templates"] {
        assert!(visible["result"].get(key).is_none());
        assert_eq!(agent(app, json!({"settings": {(key): saved[key]}}))["ok"], false);
    }
    assert_eq!(agent(app, json!({"settings": {"size": 512}}))["ok"], true);
    saved["size"] = json!(512);
    assert_eq!(handle(app, &ctx, "command.run", &request(json!({})))["result"], saved);

    assert_eq!(agent(app, json!({"settings": {}}))["ok"], true);
    assert_eq!(app.session.doc.project.export_settings, Some(json!({})));
    assert_eq!(agent(app, json!({"settings": visible["result"]}))["ok"], true);
    let restored: texturecraft_ui_egui::state::ExportUi = serde_json::from_value(app.session.doc.project.export_settings.clone().unwrap()).unwrap();
    assert!(restored.materialx);
    assert_eq!(restored.dir, texturecraft_ui_egui::state::ExportUi::default().dir);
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
