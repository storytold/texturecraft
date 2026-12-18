//! A layer's context menu saves its evaluated mask as an image file or copies it to the clipboard.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};
use texturecraft_ui_egui::TextureCraftApp;

const RESOLUTION: u32 = 128;
const LAYER: &str = "Masked layer";

/// A project with a layer named [`LAYER`], whose mask is 0.5 where the mesh covers the texture
/// when `mask` is set, and a harness showing it.
fn harness(mask: bool) -> Harness<'static, TextureCraftApp> {
    let mut session = Session::new_project("t", primitives::material_ball(), "builtin:material_ball", None, RESOLUTION).unwrap();
    execute(&mut session, "layer.add.fill", &json!({"name": LAYER})).unwrap();
    if mask {
        execute(&mut session, "mask.add.black", &Value::Null).unwrap();
        execute(&mut session, "effect.add.fill", &json!({"value": 0.5})).unwrap();
    }
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.run_steps(4);
    h
}

fn open_menu(h: &mut Harness<'_, TextureCraftApp>) {
    super::layer_row(h, LAYER).click_secondary();
    h.run_steps(3);
}

fn copied_images(h: &Harness<'_, TextureCraftApp>) -> Vec<egui::ColorImage> {
    h.output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::CopyImage(image) => Some(image.clone()),
            _ => None,
        })
        .collect()
}

/// Answers the pending save dialog with `path`, as the automation interface does.
fn answer_save(h: &mut Harness<'_, TextureCraftApp>, path: &std::path::Path) {
    let ctx = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.pick", &json!({"save": path.display().to_string()}));
    assert!(reply.get("error").is_none(), "ui.pick: {reply}");
    h.run_steps(4);
}

/// Answers the pending folder dialog through the same host-facing control route.
fn answer_folder(h: &mut Harness<'_, TextureCraftApp>, path: &std::path::Path) {
    let ctx = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.pick", &json!({"folder": path.display().to_string()}));
    assert!(reply.get("error").is_none(), "ui.pick: {reply}");
    h.run_steps(4);
}

#[test]
fn export_mask_to_file_writes_the_mask_where_the_dialog_answered() {
    let mut h = harness(true);
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("picked.png");
    open_menu(&mut h);
    h.get_by_label("Export mask to file...").click();
    h.run_steps(4);
    answer_save(&mut h, &file);

    let gray = image::open(&file).expect("the mask file was written").into_luma16();
    assert_eq!(gray.dimensions(), (RESOLUTION, RESOLUTION), "the texture set's size");
    assert!(gray.pixels().any(|p| p.0[0] == 32768), "the mask's 0.5 as a 16-bit level");
    let notices: Vec<(String, bool)> = crate::notices(&h);
    assert!(notices.iter().any(|(text, error)| !*error && text.contains("picked.png")), "{notices:?}");
}

#[test]
fn copy_mask_to_clipboard_puts_the_gray_image_on_the_clipboard() {
    let mut h = harness(true);
    open_menu(&mut h);
    h.get_by_label("Copy mask to clipboard").click();

    // The copy command is in the output of the frame that handled the click only
    h.step();

    let images = copied_images(&h);
    assert_eq!(images.len(), 1, "one image was copied");
    assert_eq!(images[0].size, [RESOLUTION as usize, RESOLUTION as usize]);
    assert!(images[0].pixels.iter().any(|p| *p == egui::Color32::from_gray(128)), "the mask's 0.5 as 8-bit gray");
    let notices: Vec<(String, bool)> = crate::notices(&h);
    assert!(notices.iter().any(|(text, error)| !*error && text.contains("clipboard")), "{notices:?}");
}

#[test]
fn a_layer_without_a_mask_cannot_export_or_copy_one() {
    let mut h = harness(false);
    open_menu(&mut h);
    assert!(h.get_by_label("Export mask to file...").accesskit_node().is_disabled(), "there is no mask to export");
    assert!(h.get_by_label("Copy mask to clipboard").accesskit_node().is_disabled(), "there is no mask to copy");
    assert!(copied_images(&h).is_empty(), "nothing to copy");
}

#[test]
fn selected_masks_menu_exports_without_changing_the_selection() {
    let mut h = harness(true);
    let session = &mut h.state_mut().session;
    let first = session.selected_layer().unwrap();
    let second = execute(session, "layer.duplicate", &json!({"layer": first.0})).unwrap()["layer"].as_u64().unwrap();
    let missing = execute(session, "layer.add.fill", &json!({"name": "Missing layer mask"})).unwrap()["layer"].as_u64().unwrap();
    let disabled = execute(session, "layer.duplicate", &json!({"layer": first.0})).unwrap()["layer"].as_u64().unwrap();
    execute(session, "layer.rename", &json!({"layer": disabled, "name": "Disabled layer mask"})).unwrap();
    execute(session, "mask.toggle", &json!({"layer": disabled, "enabled": false})).unwrap();
    execute(session, "layer.select", &json!({"layers": [first.0, second, missing, disabled], "layer": first.0})).unwrap();
    let selected = session.selected_layers();
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path().to_path_buf();
    super::layer_row(&h, LAYER).focus();
    h.run_steps(3);
    assert!(super::layer_row(&h, LAYER).is_focused());
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::F10);
    h.run_steps(3);
    h.get_by_label("Export selected masks to folder...").click();
    h.run_steps(4);
    answer_folder(&mut h, &dir);
    assert_eq!(h.state().session.selected_layers(), selected);
    let entries = h.state().session.log.entries();
    assert!(entries.iter().any(|entry| entry.message == "Skipped Missing layer mask (Missing mask)"));
    assert!(entries.iter().any(|entry| entry.message == "Skipped Disabled layer mask (Disabled mask)"));
    assert_eq!(
        std::fs::read_dir(&dir).unwrap().filter(|entry| entry.as_ref().is_ok_and(|entry| entry.path().extension().is_some_and(|ext| ext == "png"))).count(),
        2
    );
    let _ = std::fs::remove_dir_all(dir);
}
