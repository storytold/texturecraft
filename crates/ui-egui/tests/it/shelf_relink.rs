//! A project image whose file moved: its tile and menu say so, and Find the file... follows it to its new place with every use kept

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use texturecraft_engine::execute;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::file_dialogs::Answer;

/// The Textures type's position in the shelf's type row (its table is crate-private)
const TEXTURES_TYPE: usize = 6;

fn png(value: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([value, value, value, 255]))
        .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    bytes
}

#[test]
fn find_the_file_follows_a_moved_image_and_keeps_its_uses() {
    let dir = super::temp_dir::TempDir::new("shelf-relink");
    let first = dir.join("plate.png");
    std::fs::write(&first, png(40)).unwrap();
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let name = execute(&mut session, "resource.import", &json!({"path": first.display().to_string()})).unwrap()["name"].as_str().unwrap().to_owned();
    let layer = execute(&mut session, "layer.add.fill", &json!({})).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": "baseColor", "image": name})).unwrap();

    // The file moves away before the panel first looks at it
    let moved = dir.join("moved.png");
    std::fs::rename(&first, &moved).unwrap();
    std::fs::write(&moved, png(200)).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = TEXTURES_TYPE;
    harness.run_steps(4);

    harness.get_all_by_label(&name).next().unwrap().click_secondary();
    harness.run_steps(3);

    assert!(harness.query_by_label("Reload").is_none(), "a missing file can't be reloaded");
    let file_row = format!("File {} File not found", first.display());
    assert!(harness.query_by_label(&file_row).is_some(), "the File row says it is gone");

    let answer = moved.clone();
    harness.state_mut().file_dialogs.set_override(Some(Box::new(move |_| Answer::Paths(vec![answer.clone()]))));
    harness.get_by_label("Find the file...").click();
    harness.run_steps(4);

    let session = &harness.state().session;
    let source = &session.doc.project.resource_sources[&name];
    assert_eq!(std::path::Path::new(&source.path), moved, "the image follows the file to its new place");
    assert_eq!(**session.doc.resources.get(&name).unwrap(), png(200), "under the same name, so every fill using it reads the file found");
}

#[test]
fn a_starred_tile_whose_file_is_gone_reads_out_both() {
    let dir = super::temp_dir::TempDir::new("shelf-relink-badges");
    let file = dir.join("plate.png");
    std::fs::write(&file, png(40)).unwrap();
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let name = execute(&mut session, "resource.import", &json!({"path": file.display().to_string()})).unwrap()["name"].as_str().unwrap().to_owned();
    std::fs::remove_file(&file).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = TEXTURES_TYPE;
    harness.run_steps(4);

    harness.get_all_by_label(&name).next().unwrap().click_secondary();
    harness.run_steps(3);
    harness.get_by_label("Add to favorites").click();
    harness.run_steps(4);

    let description = harness.get_all_by_label(&name).next().unwrap().accesskit_node().description().unwrap_or_default().to_owned();
    assert!(description.contains("File not found") && description.contains("Favorite"), "both badges are read out: {description}");
}
