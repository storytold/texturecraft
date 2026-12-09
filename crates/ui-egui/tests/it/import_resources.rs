//! File > Import resources...: the dialog that collects files and imports them together. File
//! pickers are answered through `ui.pick`, never shown.

use std::path::{Path, PathBuf};

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use serde_json::json;
use texturecraft_engine::Session;
use texturecraft_ui_egui::TextureCraftApp;

use super::temp_dir::TempDir;

const TITLE: &str = "Import Resources";

fn app() -> Harness<'static, TextureCraftApp> {
    let session = Session::new_project("Test", texturecraft_engine::geom::primitives::cube(1.0), "builtin:cube", None, 128).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);

    h
}

fn png(dir: &Path, name: &str) -> PathBuf {
    let file = dir.join(name);
    image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 200, 30, 255])).save(&file).unwrap();

    file
}

fn invoke(h: &mut Harness<'_, TextureCraftApp>) {
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, "resource.import");
    h.run_steps(3);
}

fn is_open(h: &Harness<'_, TextureCraftApp>) -> bool {
    h.query_all_by_role_and_label(Role::Dialog, TITLE).next().is_some()
}

fn click(h: &mut Harness<'_, TextureCraftApp>, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click();
    h.run_steps(3);
}

/// The row named `name` (its name cell carries the same label).
fn row<'h>(h: &'h Harness<'_, TextureCraftApp>, name: &'h str) -> Option<egui_kittest::Node<'h>> {
    h.query_all_by_role_and_label(Role::ListItem, name).next()
}

/// Plain click on the row named `name`.
fn select_row(h: &mut Harness<'_, TextureCraftApp>, name: &str) {
    row(h, name).expect("the row").click();
    h.run_steps(3);
}

/// Add resources, answered with `files`.
fn add(h: &mut Harness<'_, TextureCraftApp>, files: &[PathBuf]) {
    click(h, "Add resources");
    let ctx = h.ctx.clone();
    let files: Vec<String> = files.iter().map(|file| file.display().to_string()).collect();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.pick", &json!({ "files": files }));
    assert!(reply.get("error").is_none(), "{reply}");
    h.run_steps(3);
}

/// The dropdowns showing `value` (they have no label, only a value).
fn combos<'h>(h: &'h Harness<'_, TextureCraftApp>, value: &'h str) -> impl Iterator<Item = egui_kittest::Node<'h>> {
    h.get_all_by_role(Role::ComboBox).filter(move |node| node.value().as_deref() == Some(value))
}

fn resources(h: &Harness<'_, TextureCraftApp>) -> Vec<String> {
    h.state().session.doc.resources.keys().cloned().collect()
}

/// Pick `usage` in the dropdown of the `n`th row (the dropdowns show "undefined" until changed).
fn choose_usage(h: &mut Harness<'_, TextureCraftApp>, n: usize, usage: &str) {
    let combo = combos(h, "undefined").nth(n).expect("a usage dropdown");
    combo.click();
    h.run_steps(3);
    h.get_by_label(usage).click();
    h.run_steps(3);
}

#[test]
fn added_files_are_listed_and_import_keeps_their_names() {
    let dir = TempDir::new("import-resources-add");
    let (a, b) = (png(&dir, "bluenoise.png"), png(&dir, "scratch.png"));
    let mut h = app();
    invoke(&mut h);
    let ctx = h.ctx.clone();
    eprintln!(
        "DIAG added_files_are_listed_and_import_keeps_their_names: open={} window={} add buttons={}",
        is_open(&h),
        h.state().ui.windows.import_resources.is_some(),
        h.query_all_by_role_and_label(Role::Button, "Add resources").count()
    );
    h.get_by_role_and_label(Role::Button, "Add resources").click();
    h.run_steps(3);
    let inspect = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.inspect", &serde_json::Value::Null);
    eprintln!("DIAG added_files_are_listed_and_import_keeps_their_names: pick after Add={}", inspect["result"]["pick"]);
    if !inspect["result"]["pick"].is_null() {
        let _ = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.pick", &json!({ "cancel": true }));
        h.run_steps(3);
    }
    add(&mut h, &[a.clone(), b]);
    eprintln!(
        "DIAG added_files_are_listed_and_import_keeps_their_names: rows={:?} combos={:?}",
        h.state().ui.windows.import_resources.as_ref().map(|w| w.rows.len()),
        h.query_all_by_role(Role::ComboBox)
            .filter(|n| n.accesskit_node().label().as_deref() == Some("Usage"))
            .map(|n| format!("value={:?} numeric={:?} rect={:?}", n.value(), n.accesskit_node().numeric_value(), n.rect()))
            .collect::<Vec<_>>()
    );

    assert!(combos(&h, "All files (2)").next().is_some());
    assert!(row(&h, "bluenoise.png").is_some() && row(&h, "scratch.png").is_some());
    assert!(resources(&h).is_empty(), "adding only lists");

    // The same file twice is one row
    add(&mut h, &[a]);
    assert!(combos(&h, "All files (2)").next().is_some());

    click(&mut h, "Import");
    assert!(!is_open(&h));
    assert_eq!(resources(&h), ["bluenoise.png", "scratch.png"]);
}

#[test]
fn remove_selected_drops_only_the_selected_rows() {
    let dir = TempDir::new("import-resources-remove");
    let mut h = app();
    invoke(&mut h);
    add(&mut h, &[png(&dir, "one.png"), png(&dir, "two.png")]);

    select_row(&mut h, "one.png");
    click(&mut h, "Remove selected resources");

    assert!(row(&h, "one.png").is_none());
    assert!(row(&h, "two.png").is_some());
    assert!(combos(&h, "All files (1)").next().is_some());
    click(&mut h, "Import");
    assert_eq!(resources(&h), ["two.png"]);
}

#[test]
fn the_usage_defaults_to_undefined_and_the_choice_reaches_the_import() {
    let dir = TempDir::new("import-resources-usage");
    let mut h = app();
    invoke(&mut h);
    add(&mut h, &[png(&dir, "plain.png"), png(&dir, "brush.png"), png(&dir, "sky.png")]);
    assert_eq!(combos(&h, "undefined").count(), 3);

    select_row(&mut h, "brush.png");
    choose_usage(&mut h, 1, "alpha");

    row(&h, "plain.png").expect("the row").click_modifiers(egui::Modifiers::SHIFT);
    h.run_steps(3);
    assert_eq!(h.state().ui.windows.import_resources.as_ref().unwrap().selection.items.len(), 2);

    choose_usage(&mut h, 1, "environment");

    assert_eq!(combos(&h, "undefined").count(), 1, "editing an unselected row keeps the selected images' usages");

    click(&mut h, "Import");

    assert_eq!(resources(&h), ["brush.png", "plain.png", "sky.png"]);
    let project = &h.state().session.doc.project;
    assert_eq!(project.display.environment_resource(), Some("sky.png"), "the environment usage lights the scene");
    assert_eq!(h.state().session.tool.brush.alpha_image.as_deref(), Some("brush.png"), "the alpha usage sets the brush alpha");
}

#[test]
fn choosing_a_usage_updates_the_selected_images() {
    let dir = TempDir::new("import-resources-multi-usage");
    let mut h = app();
    invoke(&mut h);
    add(&mut h, &[png(&dir, "one.png"), png(&dir, "two.png"), dir.join("material.TCMAT"), dir.join("coat.MTLX"), png(&dir, "three.png")]);
    choose_usage(&mut h, 1, "alpha");

    select_row(&mut h, "one.png");
    row(&h, "coat.MTLX").expect("the row").click_modifiers(egui::Modifiers::SHIFT);
    h.run_steps(3);
    combos(&h, "All files (5)").next().expect("the filter dropdown").click();
    h.run_steps(3);
    h.get_by_label("undefined (4)").click();
    h.run_steps(3);

    assert_eq!(h.state().ui.windows.import_resources.as_ref().unwrap().selection.items.len(), 4);
    assert!(row(&h, "two.png").is_none(), "the selected image with a different usage is filtered out");

    choose_usage(&mut h, 0, "texture");

    let rows = &h.state().ui.windows.import_resources.as_ref().unwrap().rows;
    assert_eq!(rows.iter().map(|row| row.usage.name()).collect::<Vec<_>>(), ["texture", "texture", "undefined", "undefined", "undefined"]);
}

#[test]
fn the_engine_command_still_imports_a_path_with_an_optional_prefix() {
    let dir = TempDir::new("import-resources-command");
    let file = png(&dir, "tile.png");
    let mut session = Session::new_project("Test", texturecraft_engine::geom::primitives::cube(1.0), "builtin:cube", None, 128).unwrap();

    let plain = texturecraft_engine::execute(&mut session, "resource.import", &serde_json::json!({"path": file.display().to_string()})).unwrap();
    let prefixed =
        texturecraft_engine::execute(&mut session, "resource.import", &serde_json::json!({"path": file.display().to_string(), "prefix": "a/b/"})).unwrap();

    assert_eq!(plain["name"], "tile.png");
    assert_eq!(prefixed["name"], "a_b_tile.png");
}

#[test]
fn a_materialx_document_imports_as_a_layer() {
    let dir = TempDir::new("import-resources-materialx");
    let file = dir.join("paint.MTLX");
    std::fs::write(
        &file,
        r#"<?xml version="1.0"?>
<materialx version="1.39">
  <open_pbr_surface name="S" type="surfaceshader">
    <input name="base_color" type="color3" value="0.8, 0.2, 0.1" />
  </open_pbr_surface>
  <surfacematerial name="Paint" type="material"><input name="surfaceshader" type="surfaceshader" nodename="S" /></surfacematerial>
</materialx>"#,
    )
    .unwrap();
    let mut h = app();
    let layers = h.state().session.doc.project.layers.len();
    invoke(&mut h);
    add(&mut h, &[file]);

    click(&mut h, "Import");

    assert!(!is_open(&h), "the document was imported");
    assert!(h.state().session.doc.project.layers.len() > layers, "the material became a layer");
    assert!(resources(&h).is_empty(), "the document itself is not an image resource");
}

#[test]
fn only_failed_rows_remain_after_a_partial_import() {
    let dir = TempDir::new("import-resources-retry");
    let good = png(&dir, "good.png");
    let failed = dir.join("retry.png");
    let mut h = app();
    invoke(&mut h);
    add(&mut h, &[good, failed.clone()]);
    choose_usage(&mut h, 1, "alpha");
    {
        let rows = &mut h.state_mut().ui.windows.import_resources.as_mut().unwrap().rows;
        rows[1].prefix = "brush_".into();
    }
    h.run_steps(2);

    click(&mut h, "Import");

    let rows = &h.state().ui.windows.import_resources.as_ref().expect("failed row stays open").rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].path, failed);
    assert_eq!(rows[0].prefix, "brush_");
    assert_eq!(resources(&h), ["good.png"]);

    png(&dir, "retry.png");
    click(&mut h, "Import");

    assert!(!is_open(&h));
    assert_eq!(resources(&h), ["brush_retry.png", "good.png"]);
    assert_eq!(h.state().session.tool.brush.alpha_image.as_deref(), Some("brush_retry.png"));
}

#[test]
fn opening_import_resources_replaces_project_configuration() {
    let mut h = app();
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, "ui.projectConfig");
    h.run_steps(3);
    assert!(h.query_all_by_role_and_label(egui::accesskit::Role::Dialog, "Project Configuration").next().is_some());

    invoke(&mut h);

    assert!(is_open(&h));
    assert!(h.query_all_by_role_and_label(egui::accesskit::Role::Dialog, "Project Configuration").next().is_none());
}
