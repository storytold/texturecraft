//! The layer menu's Gamma corrected alpha/mask, Export channels to files and Lock layer, and the
//! lock icon on a locked layer's row.

use std::path::PathBuf;

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use texturecraft_engine::core::LayerId;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::file_dialogs::Answer;

const LAYER: &str = "Masked layer";

fn harness(mask: bool) -> (Harness<'static, TextureCraftApp>, LayerId) {
    let mut session = Session::new_project("t", primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
    let layer = LayerId(execute(&mut session, "layer.add.fill", &json!({"name": LAYER})).unwrap()["layer"].as_u64().unwrap());
    if mask {
        execute(&mut session, "mask.add.black", &Value::Null).unwrap();
    }
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.run_steps(4);
    (h, layer)
}

fn open_menu(h: &mut Harness<'_, TextureCraftApp>) {
    h.get_by_label(LAYER).click_secondary();
    h.run_steps(3);
}

fn layer<'a>(h: &'a Harness<'_, TextureCraftApp>, id: LayerId) -> &'a texturecraft_engine::core::Layer {
    h.state().session.doc.project.layer(id).unwrap()
}

#[test]
fn gamma_corrected_alpha_mask_toggles_from_the_layer_menu() {
    let (mut h, id) = harness(true);
    open_menu(&mut h);
    h.get_by_label("Gamma corrected alpha/mask").click();
    h.run_steps(3);
    assert!(layer(&h, id).mask.as_ref().unwrap().gamma_corrected);

    // The item is checked now, and a second click switches it off again
    open_menu(&mut h);
    h.get_by_label("Gamma corrected alpha/mask").click();
    h.run_steps(3);
    assert!(!layer(&h, id).mask.as_ref().unwrap().gamma_corrected);
}

#[test]
fn lock_layer_locks_the_row_and_its_lock_icon_unlocks() {
    let (mut h, id) = harness(false);
    assert!(h.query_by_label("Unlock layer").is_none(), "no lock icon on an unlocked layer");
    open_menu(&mut h);
    h.get_by_label("Lock layer").click();
    h.run_steps(3);
    assert!(layer(&h, id).locked);
    let row = h.get_by_role_and_label(egui::accesskit::Role::ListItem, LAYER).accesskit_node().description();
    assert_eq!(row.as_deref(), Some("Locked"), "the row says it is locked");

    h.get_by_label("Unlock layer").click();
    h.run_steps(3);
    assert!(!layer(&h, id).locked);
    assert!(h.query_by_label("Unlock layer").is_none(), "the icon goes with the lock");
}

/// Height of the window the layer menu is checked in
const WINDOW_HEIGHT: f32 = 960.0;

/// The menu holds more rows with Export channels to files, Lock layer and Gamma corrected alpha/mask. In the
/// 960-point window it scrolls, so Blending options still opens by a click (not only by hovering it) and the
/// items below it, up to the last effect item, can be brought into the window and clicked.
#[test]
fn blending_options_opens_by_click_and_the_items_below_it_stay_reachable_in_a_960_point_window() {
    let (mut h, id) = harness(true);
    open_menu(&mut h);

    let options = h.get_all_by_label("Blending options").last().unwrap();
    assert!(options.rect().bottom() > WINDOW_HEIGHT, "the menu is taller than the window, so it has to scroll: {:?}", options.rect());
    options.scroll_to_me();
    h.run_steps(3);
    let options = h.get_all_by_label("Blending options").last().unwrap();
    assert!(options.rect().bottom() <= WINDOW_HEIGHT, "Blending options is inside the window once scrolled to: {:?}", options.rect());
    options.click();
    h.run_steps(3);
    h.get_all_by_label("Copy channel blending settings").last().unwrap().click();
    h.run_steps(3);
    assert!(h.state().ui.blend_clipboard.is_some(), "the click opened the submenu and its item ran");

    // The last item of the menu is Add anchor point: it needs the scroll too
    let before = serde_json::to_value(layer(&h, id)).unwrap();
    open_menu(&mut h);
    let last = h.get_by_label_contains("Add anchor point");
    last.scroll_to_me();
    h.run_steps(3);
    let last = h.get_by_label_contains("Add anchor point");
    assert!(last.rect().bottom() <= WINDOW_HEIGHT, "the last menu item is inside the window once scrolled to: {:?}", last.rect());
    last.click();
    h.run_steps(3);
    assert_ne!(serde_json::to_value(layer(&h, id)).unwrap(), before, "the last menu item ran");
}

fn temp_file(test: &str, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("texturecraft-layer-menu-ui-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn export_channels_writes_one_image_per_channel_where_the_dialog_answered() {
    let (mut h, _) = harness(false);
    let file = temp_file("export", "wall.png");
    let answer = file.clone();

    // The dialog never opens for real: the override answers it
    h.state_mut().file_dialogs.set_override(Some(Box::new(move |_| Answer::Paths(vec![answer.clone()]))));
    open_menu(&mut h);
    h.get_by_label("Export channels to files").click();
    h.run_steps(4);

    let dir = file.parent().unwrap();
    assert!(dir.join("wall_baseColor.png").exists(), "{:?}", std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name()).collect::<Vec<_>>());
    assert!(
        h.state().toasts.iter().any(|t| !t.error && t.text.contains("channel images")),
        "{:?}",
        h.state().toasts.iter().map(|t| &t.text).collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn export_channels_logs_the_warnings_the_export_returns() {
    let (mut h, _) = harness(false);
    let file = temp_file("warnings", "wall.pgm");
    let answer = file.clone();
    h.state_mut().file_dialogs.set_override(Some(Box::new(move |_| Answer::Paths(vec![answer.clone()]))));
    open_menu(&mut h);
    h.get_by_label("Export channels to files").click();
    h.run_steps(4);

    let warnings: Vec<String> = h
        .state()
        .session
        .log
        .iter()
        .filter(|entry| entry.source == "MapExporter" && entry.level == texturecraft_engine::LogLevel::Warning)
        .map(|entry| entry.message.clone())
        .collect();
    assert!(warnings.iter().any(|warning| warning.contains("luminance")), "the export's warning reaches the log: {warnings:?}");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}
