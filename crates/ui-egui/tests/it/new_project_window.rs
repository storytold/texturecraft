//! New project creation through the hosted dialog: retry after a failed Create, fresh forms, baked maps that do not
//! outlive the form, the settings passed to file.new and the unsaved-changes prompt.

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use texturecraft_engine::template_cmds::DEFAULT_TEMPLATE;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::new_project_advanced::create_command;
use texturecraft_ui_egui::state::NewProject;

use super::temp_dir::TempDir;

/// A quad whose UVs lie in UV tile 1002 and a camera-free OBJ
const TILE_1002_QUAD: &str = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 1.1 0.1\nvt 1.9 0.1\nvt 1.9 0.9\nvt 1.1 0.9\nf 1/1 2/2 3/3 4/4\n";

/// The app with New project opened from the menu, tall enough to show the whole form
fn harness() -> Harness<'static, TextureCraftApp> {
    let session =
        texturecraft_engine::Session::new_project("Open", texturecraft_engine::geom::primitives::cube(1.0).unwrap(), "builtin:cube", None, 128).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 2400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(2);
    new_project(&mut h);
    h
}

/// Runs `method` through the automation interface and returns its result; the call must succeed.
fn control(h: &mut Harness<'_, TextureCraftApp>, method: &str, params: Value) -> Value {
    let ctx = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, method, &params);
    assert_eq!(reply["ok"], true, "{method} {params}: {reply}");
    reply["result"].clone()
}

/// File > New project through the menu, as a click would.
fn new_project(h: &mut Harness<'_, TextureCraftApp>) {
    control(h, "ui.menu.invoke", json!({"id": "ui.newProject"}));
    h.run_steps(4);
}

/// The open hosted dialogs as `ui.inspect` lists them.
fn dialogs(h: &mut Harness<'_, TextureCraftApp>) -> Vec<Value> {
    control(h, "ui.inspect", json!({}))["dialogs"].as_array().cloned().unwrap_or_default()
}

/// The listed New Project dialog: the one whose fields hold the baked map list.
fn new_project_dialog(h: &mut Harness<'_, TextureCraftApp>) -> Option<Value> {
    dialogs(h).into_iter().find(|dialog| dialog["fields"].get("bakedMaps").is_some())
}

/// The New Project form's fields as automation reads them.
fn form(h: &mut Harness<'_, TextureCraftApp>) -> Value {
    new_project_dialog(h).expect("New Project is open")["fields"].clone()
}

/// Sets a field of the top dialog as the user editing it would.
fn set(h: &mut Harness<'_, TextureCraftApp>, field: &str, value: Value) {
    control(h, "ui.dialog.set", json!({"dialog": "top", "field": field, "value": value}));
    h.run_steps(2);
}

fn mesh_file(dir: &std::path::Path, contents: &str) -> String {
    let path = dir.join("tiles.obj");
    std::fs::write(&path, contents).unwrap();

    path.display().to_string()
}

#[test]
fn create_keeps_the_mesh_buffer_for_retry_and_drops_it_after_success() {
    let dir = TempDir::new("new-project-create-retry");
    let path = dir.join("retry.obj").display().to_string();
    let mut h = harness();
    set(&mut h, "resolution", json!(128));
    set(&mut h, "file", json!(path));

    h.get_by_role_and_label(Role::Button, "Create").click();
    h.run_steps(3);
    crate::project_loading::settle(&mut h);

    assert!(new_project_dialog(&mut h).is_some(), "a failed Create keeps the dialog open");
    assert_eq!(form(&mut h)["file"], json!(path), "with its values");
    assert_eq!(h.state().session.doc.project.name, "Open");

    std::fs::write(&path, TILE_1002_QUAD).unwrap();
    let color_map = dir.join("retry_basecolor.png");
    image::RgbaImage::new(4, 4).save(&color_map).unwrap();
    control(&mut h, "ui.pbr.open", json!({"files": [color_map]}));
    h.run_steps(3);
    assert!(h.query_all_by_role_and_label(egui::accesskit::Role::Dialog, "Import PBR Textures").next().is_some(), "the PBR import is open");

    // The PBR import is modal over New Project, so Create is answered through the dialog's listed id.
    let id = new_project_dialog(&mut h).unwrap()["id"].clone();
    control(&mut h, "ui.dialog.confirm", json!({"dialog": id}));
    h.run_steps(3);
    crate::project_loading::settle(&mut h);

    assert!(new_project_dialog(&mut h).is_none(), "a successful Create closes the dialog");
    assert!(h.query_by_label("Import PBR Textures").is_none(), "the new project drops the old project's PBR import");
    assert_eq!(h.state().session.doc.project.name, "retry");
}

#[test]
fn new_project_mesh_row_and_footer_follow_the_requested_layout() {
    let mut h = harness();
    h.ctx.all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    let placeholder = h.get_by_label("No file selected");
    let select = h.get_by_role_and_label(Role::Button, "Select...");
    let cancel = h.get_by_role_and_label(Role::Button, "Cancel");
    let create = h.get_by_role_and_label(Role::Button, "Create");

    assert!(placeholder.rect().right() <= select.rect().left(), "the full placeholder sits before Select...");
    assert!(cancel.rect().left() < create.rect().left(), "Cancel precedes the primary action");
    let template = h.get_by_role_and_label(Role::ComboBox, "Project template").rect();
    let resolution = h.get_by_role_and_label(Role::ComboBox, "Document resolution (px)").rect();
    assert!((template.left() - resolution.left()).abs() < 2.0, "the Basic Settings dropdowns share a control column");
    let mut information_has_keyboard_focus = false;
    for _ in 0..64 {
        if h.get_by_role_and_label(Role::Button, "3D mesh information").is_focused() {
            information_has_keyboard_focus = true;
            break;
        }
        h.key_press(egui::Key::Tab);
        h.run_steps(2);
    }
    assert!(information_has_keyboard_focus, "Tab navigation reaches the mesh explanation");
    h.run_steps(6);
    let information = h.get_by_role_and_label(Role::Button, "3D mesh information");
    assert!(information.is_focused(), "the explanation can be reached through keyboard focus");
    assert_eq!(
        information.accesskit_node().description().as_deref(),
        Some("The mesh file to paint. Create is available once one is selected."),
        "assistive technology receives the same explanation as the tooltip",
    );
    assert!(
        h.query_by_label("The mesh file to paint. Create is available once one is selected.").is_some(),
        "the tooltip is also shown when the keyboard focuses the control"
    );
    let baked_maps_explanation = "Import mesh normal maps and baked maps for all materials.";
    assert!(h.get_by_role_and_label(Role::Label, baked_maps_explanation).rect().is_positive(), "the explanation is visible in the form");
    assert!(h.query_by_role_and_label(Role::Button, "Import baked maps information").is_none(), "visible help needs no duplicate focus stop");
    for (label, explanation) in [
        ("Import cameras", "Keep the cameras stored in the mesh file"),
        ("Rebuild mesh UVs", "Generate a fresh UV layout even when the mesh already has UVs. Meshes without UVs are always unwrapped."),
    ] {
        assert_eq!(h.query_all_by_role_and_label(Role::CheckBox, label).count(), 1, "{label} names one checkbox");
        let information_label = format!("{label} information");
        let information = h.get_by_role_and_label(Role::Button, &information_label);
        assert_eq!(information.accesskit_node().description().as_deref(), Some(explanation));
    }
    for (label, explanation) in [
        ("UV Tile settings (UDIMs)", "Paint meshes whose UVs span several UV tiles (UDIMs)"),
        ("Physical size", "The real-world size of one unit of the mesh"),
        ("Keep UV tiles together per material", "Each material keeps its UV tiles in one texture set, and strokes paint across tiles"),
        ("Use a separate texture set for each tile", "Each UV tile becomes a texture set of its own"),
        ("Use the mesh file’s unit scale", "Use the unit scale stored in the mesh file"),
        ("Custom unit scale", "Set the size of one unit yourself"),
        ("Scale material fills in real-world units", "Fill layers of applied materials are scaled in physical size instead of UV space"),
    ] {
        let information_label = format!("{label} information");
        let information = h.get_by_role_and_label(Role::Button, &information_label).accesskit_node();
        assert!(!information.is_disabled(), "{label} help is available even when its option is disabled");
        assert_eq!(information.description().as_deref(), Some(explanation), "{label} has its help text on the focusable icon");
    }
    let mesh_units = h.get_by_role_and_label(Role::RadioButton, "Use the mesh file’s unit scale").accesskit_node();
    assert_eq!(mesh_units.toggled(), Some(egui::accesskit::Toggled::True), "the mesh unit scale stays selected");
    let custom_units = h.get_by_role_and_label(Role::RadioButton, "Custom unit scale").accesskit_node();
    assert!(custom_units.is_disabled(), "custom unit scale remains unavailable");
}

#[test]
fn the_empty_mesh_filename_paints_all_its_text_before_select() {
    const EMPTY: &str = "No file selected";
    for (size, density) in [(egui::vec2(960.0, 720.0), 1.0), (egui::vec2(900.0, 1200.0), 1.25)] {
        let mesh = texturecraft_engine::geom::primitives::builtin("cube").unwrap();
        let session = texturecraft_engine::Session::new_project("Open", mesh, "builtin:cube", None, 128).unwrap();
        let mut h = Harness::builder()
            .with_size(size)
            .with_pixels_per_point(density)
            .with_context_setup(texturecraft_ui_egui::framework::install_headless)
            .build_eframe(|cc| TextureCraftApp::new(cc, session));
        h.state_mut().ui.prefs.language = "en".into();
        h.run_steps(2);
        new_project(&mut h);
        let select = h.get_by_role_and_label(Role::Button, "Select...").rect();
        let placeholder = h.get_by_label(EMPTY).rect();
        assert!(placeholder.right() <= select.left());

        // The renderer rounds the clip to physical pixels, including at fractional density.
        let pixels_per_point = h.output().pixels_per_point;
        let snap =
            |point: egui::Pos2| egui::pos2((point.x * pixels_per_point).round() / pixels_per_point, (point.y * pixels_per_point).round() / pixels_per_point);
        let mut paint: Vec<_> = h.output().shapes.iter().map(|shape| (&shape.shape, shape.clip_rect, shape.transform_after_tessellation)).collect();
        let visible = loop {
            let (shape, clip, transform) = paint.pop().expect("the mesh row paints its entire empty filename");
            match shape {
                egui::Shape::Vec(children) => paint.extend(children.iter().map(|child| (child, clip, transform))),
                egui::Shape::PaintChunk(children) => {
                    paint.extend(
                        children
                            .iter()
                            .map(|child| (&child.shape, clip.intersect(transform * child.clip_rect), transform * child.transform_after_tessellation)),
                    );
                }
                egui::Shape::Text(text) if text.galley.text() == EMPTY => {
                    assert_eq!(text.galley.rows.len(), 1, "the placeholder stays on one line at {size:?}");
                    let bounds = transform * text.visual_bounding_rect();
                    let scissor = egui::Rect::from_min_max(snap(clip.min), snap(clip.max));
                    assert!(scissor.contains_rect(bounds), "the filename ink {bounds:?} fits the visible area {scissor:?}");
                    break bounds;
                }
                _ => {}
            }
        };
        assert!(visible.right() <= select.left(), "the last glyph stays clear of the Select button");
    }
}

#[test]
fn mesh_select_stays_inside_a_narrow_new_project_dialog_with_a_long_filename() {
    let mesh = texturecraft_engine::geom::primitives::cube(1.0).unwrap();
    let session = texturecraft_engine::Session::new_project("Open", mesh, "builtin:cube", None, 128).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(900.0, 1200.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(2);
    new_project(&mut h);
    set(&mut h, "file", json!(format!("C:/{}mesh.obj", "a".repeat(240))));

    let select = h.get_by_role_and_label(Role::Button, "Select...");
    let dialog = h.get_by_role_and_label(Role::Dialog, "New Project");
    assert!(
        dialog.rect().contains_rect(select.rect()),
        "Select... has a visible mouse hit target within the New Project dialog, including with a long filename"
    );
    let position = select.rect().center();
    assert!(control(&mut h, "ui.inspect", json!({}))["pick"].is_null());

    h.hover_at(position);
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: position, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.step();
    }
    // The dialog's path request is consumed on the next pass
    h.step();

    let state = control(&mut h, "ui.inspect", json!({}));
    let pick = &state["pick"];
    assert_eq!(pick["purpose"], "newProject.mesh", "clicking Select... opens the mesh picker");
    assert_eq!(pick["kind"], "open");
}

#[test]
fn replacing_the_project_through_the_command_discards_a_pending_pbr_import() {
    let dir = TempDir::new("new-project-pending-pbr");
    let mut h = harness();
    let form = NewProject { file: Some(mesh_file(&dir, TILE_1002_QUAD)), resolution: 128, ..NewProject::default() };
    let params = create_command(&form).unwrap();
    let color_map = dir.join("pending_basecolor.png");
    image::RgbaImage::new(4, 4).save(&color_map).unwrap();
    control(&mut h, "ui.pbr.open", json!({"files": [color_map]}));
    h.run_steps(3);
    assert!(h.query_all_by_role_and_label(Role::Dialog, "Import PBR Textures").next().is_some(), "the PBR import is open");

    assert!(h.state_mut().run("file.new", params).is_some());
    h.run_steps(3);

    assert_eq!(h.state().session.doc.project.name, "tiles");
    assert!(h.query_by_label("Import PBR Textures").is_none(), "a replacement cannot keep the previous project's pending import");
}

#[test]
fn create_reads_the_mesh_in_the_background_and_the_form_is_hidden_meanwhile() {
    let mut h = harness();
    let dir = TempDir::new("new-project-create-background");
    set(&mut h, "file", json!(mesh_file(&dir, TILE_1002_QUAD)));
    let open_project = h.state().session.doc.project.name.clone();

    h.get_by_role_and_label(Role::Button, "Create").click();
    super::project_loading::step_until_submitted(&mut h);

    assert!(h.state().loading(), "the mesh is read on a worker");
    assert!(new_project_dialog(&mut h).is_none(), "the form is hidden while it is read, so the status bar's Cancel is reachable");
    assert_eq!(h.state().session.doc.project.name, open_project, "the open project is not replaced yet");

    super::project_loading::settle(&mut h);

    assert!(new_project_dialog(&mut h).is_none(), "the form stays closed once the project is ready");
    assert_eq!(h.state().session.doc.project.name, "tiles");
}

#[test]
fn tangent_space_per_fragment_is_checked_and_disabled() {
    let h = harness();

    let node = h.get_by_role_and_label(Role::CheckBox, "Compute tangent space per fragment");
    let checkbox = node.accesskit_node();
    assert!(checkbox.is_disabled(), "it cannot be changed yet");
    assert_eq!(checkbox.toggled(), Some(egui::accesskit::Toggled::True));
}

#[test]
fn the_menu_opens_a_fresh_form_after_cancel() {
    let mut h = harness();
    set(&mut h, "file", json!("/old/mesh.obj"));
    set(&mut h, "resolution", json!(4096));
    set(&mut h, "uvTiles", json!(true));
    set(&mut h, "importCameras", json!(false));
    queue_baked_maps(&mut h);

    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(3);
    assert!(new_project_dialog(&mut h).is_none());
    new_project(&mut h);

    let fresh = NewProject::default();
    let form = form(&mut h);
    assert_eq!(form["file"], json!(fresh.file));
    assert_eq!(form["resolution"], json!(fresh.resolution));
    assert_eq!(form["uvTiles"], json!(fresh.uv_tiles == Some(true)));
    assert_eq!(form["importCameras"], json!(fresh.import_cameras));
    assert_eq!(form["template"], json!(fresh.template), "no project was created, so the last template is still the default");
    assert_eq!(form["bakedMaps"], json!(fresh.baked_maps), "canceled files stayed queued");
    assert!(h.query_by_label("Ball_normal.png").is_none());
}

/// Lists three baked map files through Add and the file picker's answer.
fn queue_baked_maps(h: &mut Harness<'_, TextureCraftApp>) {
    h.get_by_role_and_label(Role::Button, "Add").click();
    h.run_steps(2);
    control(h, "ui.pick", json!({"files": ["Ball_normal.png", "Ball_ao.png", "Ball_curvature.png"]}));
    h.run_steps(3);

    assert_eq!(form(h)["bakedMaps"].as_array().map(Vec::len), Some(3));
    h.get_by_label("Ball_normal.png");
    h.get_by_label("Ball_ao.png");
    h.get_by_label("Ball_curvature.png");
}

#[test]
fn closing_the_form_from_its_title_bar_discards_baked_maps() {
    let mut h = harness();
    queue_baked_maps(&mut h);

    h.get_by_role_and_label(Role::Button, "Close").click();
    h.run_steps(3);
    assert!(new_project_dialog(&mut h).is_none(), "the title bar's close action closes the form");

    new_project(&mut h);
    assert_eq!(form(&mut h)["bakedMaps"], json!([]));
    assert!(h.query_by_label("Ball_normal.png").is_none());
}

#[test]
fn invoking_new_project_again_discards_the_open_forms_baked_maps() {
    let mut h = harness();
    queue_baked_maps(&mut h);

    new_project(&mut h);

    assert!(new_project_dialog(&mut h).is_some());
    assert_eq!(form(&mut h)["bakedMaps"], json!([]));
    assert!(h.query_by_label("Ball_normal.png").is_none());
}

#[test]
fn the_supported_settings_reach_the_create_command() {
    let mut form = NewProject::default();

    assert!(create_command(&form).is_none(), "no command without a mesh file");

    form.file = Some("/meshes/robot.fbx".into());
    let params = create_command(&form).unwrap();

    assert_eq!(params["mesh"], "/meshes/robot.fbx");
    assert_eq!(params["resolution"], 1024);
    assert_eq!(params["uvTiles"], false, "UV tiles are off unless ticked");
    assert_eq!(params["importCameras"], true);
    assert_eq!(params["template"], DEFAULT_TEMPLATE);
    assert!(params.get("name").is_none(), "the project is named after the file");

    form.uv_tiles = Some(true);
    form.import_cameras = false;
    form.resolution = 2048;
    form.color_management = texturecraft_ui_egui::project_form::ColorManagement::OpenColorIo;
    let params = create_command(&form).unwrap();

    assert_eq!((params["uvTiles"].as_bool(), params["importCameras"].as_bool(), params["resolution"].as_u64()), (Some(true), Some(false), Some(2048)));
    assert!(params.get("colorManagement").is_none(), "nothing about color management reaches the command: projects are created as Legacy");
}

#[test]
fn ticking_uv_tiles_creates_a_uv_tile_project() {
    for (enable_uv_tiles, rebuild_uvs, expected_tiles) in [(false, false, vec![]), (true, false, vec![1002]), (true, true, vec![1001])] {
        let mut h = harness();
        let dir = TempDir::new("new-project-udim");
        set(&mut h, "file", json!(mesh_file(&dir, TILE_1002_QUAD)));
        set(&mut h, "resolution", json!(128));
        if enable_uv_tiles {
            h.get_by_role_and_label(Role::CheckBox, "Use UV Tile workflow").click();
            h.run_steps(3);
        }

        if rebuild_uvs {
            h.get_by_role_and_label(Role::CheckBox, "Rebuild mesh UVs").click();
            h.run_steps(3);
        }

        h.get_by_role_and_label(Role::CheckBox, "Import cameras").click();
        h.run_steps(2);
        h.get_by_role_and_label(Role::Button, "Create").click();
        h.run_steps(3);
        super::project_loading::settle(&mut h);

        assert!(new_project_dialog(&mut h).is_none(), "the dialog closes");
        let app = h.state();
        assert_eq!(app.session.doc.project.name, "tiles");
        assert_eq!(app.session.doc.project.texture_sets[0].uv_tiles, expected_tiles, "UV tiles enabled: {enable_uv_tiles}, rebuild UVs: {rebuild_uvs}");
        assert_eq!(app.session.doc.project.texture_sets[0].resolution, 128);

        if rebuild_uvs {
            let bytes = texturecraft_engine::formats::save_project_bytes(&app.session.project_file()).unwrap();
            let reopened = texturecraft_engine::Session::from_project_bytes(&bytes).unwrap();

            assert_eq!(reopened.source_mesh().uvs, app.session.source_mesh().uvs);
            assert_eq!(reopened.doc.project.format_version, texturecraft_engine::core::project::REBUILT_MESH_UVS_VERSION);
        }
    }
}

#[test]
fn picking_a_template_sets_its_resolution_and_normal_map_format() {
    let mut h = harness();
    h.state_mut().session.templates.dir = None;
    h.state_mut().run("textureSet.settings", json!({"normalFormat": "directX"})).unwrap();
    h.state_mut().run("project.template.save", json!({"name": "Small DirectX"})).unwrap();
    h.run_steps(2);

    h.get_by_value("Default (OpenPBR)").click();
    h.run_steps(3);
    h.get_by_label("Small DirectX (your_assets)").click();
    h.run_steps(3);

    assert!(h.query_by_value("Small DirectX (your_assets)").is_some());
    assert!(h.query_by_value("128 x 128").is_some(), "the template's resolution (the open project's 128 px)");
    assert!(h.query_by_value("DirectX").is_some(), "the template's normal map format");
    assert_eq!(form(&mut h)["resolution"], json!(128));
}

#[test]
fn create_asks_before_discarding_edits_made_after_the_form_opened() {
    let dir = TempDir::new("new-project-unsaved");
    let path = dir.join("tiles.obj");
    let mut h = harness();
    set(&mut h, "file", json!(path.display().to_string()));
    set(&mut h, "resolution", json!(128));
    h.state_mut().run("layer.add.paint", Value::Null).unwrap();
    h.run_steps(3);

    h.get_by_role_and_label(Role::Button, "Create").click();
    h.run_steps(3);

    assert!(h.query_all_by_role(Role::AlertDialog).next().is_some(), "Create asks whether to save the changes first");
    assert_eq!(h.state().session.doc.project.name, "Open");

    h.get_by_role_and_label(Role::Button, "Don't save").click();
    h.run_steps(3);
    super::project_loading::settle(&mut h);

    assert!(new_project_dialog(&mut h).is_some(), "a refused replacement keeps the form");
    assert!(h.state().session.modified, "a failed replacement keeps the old project dirty");
    assert_eq!(h.state().session.doc.project.name, "Open");

    std::fs::write(path, TILE_1002_QUAD).unwrap();
    h.get_by_role_and_label(Role::Button, "Create").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Don't save").click();
    super::project_loading::step_until_submitted(&mut h);

    assert!(h.state().loading());
    assert!(h.state().session.modified, "discard consent may only take effect when this replacement succeeds");

    super::project_loading::settle(&mut h);

    assert_eq!(h.state().session.doc.project.name, "tiles");
    assert!(new_project_dialog(&mut h).is_none());
}
