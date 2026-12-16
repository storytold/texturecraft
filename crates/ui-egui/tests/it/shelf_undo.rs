//! The Assets panel's Undo strip after a delete or a replace: Undo brings the asset back, and the strip goes with the project

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use texturecraft_ui_egui::TextureCraftApp;

/// The types' positions in the shelf's type row (its table is crate-private)
const BRUSHES_TYPE: usize = 4;
const TEXTURES_TYPE: usize = 6;

/// The sample project with the shelf on type `tab`
fn shelf(tab: usize) -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = tab;
    harness.run_steps(4);
    harness
}

/// Picks `row` in the right-click menu of tile `label`
fn pick_from_menu(harness: &mut Harness<'_, TextureCraftApp>, label: &str, row: &str) {
    harness.get_all_by_label(label).next().unwrap_or_else(|| panic!("no tile {label}")).click_secondary();
    harness.run_steps(3);
    harness.get_by_label(row).click();
    harness.run_steps(3);
}

fn click_undo(harness: &mut Harness<'_, TextureCraftApp>) {
    harness.get_by_role_and_label(Role::Link, "Undo").click();
    harness.run_steps(3);
}

fn strip_shown(harness: &Harness<'_, TextureCraftApp>) -> bool {
    harness.query_by_role_and_label(Role::Link, "Undo").is_some()
}

/// The sample project with a 4x4 image added; returns its name
fn with_image(harness: &mut Harness<'_, TextureCraftApp>) -> String {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([180, 90, 40, 255])).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
    let name = harness.state_mut().session.import_resource_bytes("plate.png", bytes).unwrap();
    harness.run_steps(3);
    name
}

#[test]
fn undo_strip_restores_deleted_and_replaced_brush() {
    let dir = super::temp_dir::TempDir::new("shelf-undo-brush");
    let mut harness = shelf(BRUSHES_TYPE);
    harness.state_mut().session.brush_presets.dir = Some(dir.to_path_buf());
    texturecraft_engine::execute(&mut harness.state_mut().session, "brush.preset.store", &json!({"name": "Aa ink"})).unwrap();
    let saved = harness.state().session.brush_presets.list[0].brush.clone();
    harness.run_steps(3);

    texturecraft_engine::execute(&mut harness.state_mut().session, "tool.brush", &json!({"size": 77})).unwrap();
    pick_from_menu(&mut harness, "Aa ink", "Replace with the current brush");

    assert!(harness.query_by_label("Replaced Aa ink").is_some(), "the strip says the brush was replaced");
    assert_ne!(harness.state().session.brush_presets.list[0].brush, saved);

    click_undo(&mut harness);

    assert_eq!(harness.state().session.brush_presets.list[0].brush, saved, "Undo puts the replaced brush back");
    assert!(!strip_shown(&harness), "the strip goes after Undo");

    pick_from_menu(&mut harness, "Aa ink", "Delete");

    assert!(harness.query_by_label("Deleted Aa ink").is_some(), "the strip names the deleted brush");

    click_undo(&mut harness);

    let names: Vec<String> = harness.state().session.brush_presets.list.iter().map(|preset| preset.name.clone()).collect();
    assert_eq!(names, ["Aa ink"], "Undo brings the deleted brush back");
}

#[test]
fn undo_strip_restores_project_image() {
    let mut harness = shelf(TEXTURES_TYPE);
    let name = with_image(&mut harness);

    pick_from_menu(&mut harness, &name, "Delete");

    assert!(!harness.state().session.doc.resources.contains_key(&name));
    assert!(harness.query_by_label(&format!("Deleted {name}")).is_some(), "the strip names the deleted image");

    click_undo(&mut harness);

    assert!(harness.state().session.doc.resources.contains_key(&name), "Undo brings the image back");
    assert!(!strip_shown(&harness), "the strip goes after Undo");
}

#[test]
fn strip_gone_after_dismiss_and_after_project_close() {
    let mut harness = shelf(TEXTURES_TYPE);
    let name = with_image(&mut harness);
    pick_from_menu(&mut harness, &name, "Delete");
    harness.get_by_role_and_label(Role::Button, "Dismiss").click();
    harness.run_steps(3);

    assert!(!strip_shown(&harness), "the x closes the strip");
    assert!(harness.state().session.asset_trash.is_none(), "the x lets the kept image go");

    let name = with_image(&mut harness);
    pick_from_menu(&mut harness, &name, "Delete");

    assert!(strip_shown(&harness));

    harness.state_mut().run("file.close", json!({}));
    harness.run_steps(3);

    assert!(!strip_shown(&harness), "another project has nothing to undo");
}
