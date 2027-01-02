//! File > Make Smart Materials From Textures: a texture library becomes smart materials in the shelf. This is
//! its own test binary because the data folder it fills is fixed once for the whole process.

use std::path::Path;
use std::time::{Duration, Instant};

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_ui_egui::TextureCraftApp;

/// The Smart materials type's position in the shelf's type row (its table is crate-private)
const SMART_MATERIALS_TYPE: usize = 1;

fn write_set(library: &Path, name: &str, color: [u8; 3]) {
    let folder = library.join(name);
    std::fs::create_dir_all(&folder).unwrap();
    for (map, color) in [("basecolor", color), ("roughness", [150; 3]), ("normal_gl", [128, 128, 255])] {
        image::RgbImage::from_pixel(8, 8, image::Rgb(color)).save(folder.join(format!("{name}_{map}_1k.png"))).unwrap();
    }
}

fn run_until(harness: &mut Harness<'_, TextureCraftApp>, what: &str, done: impl Fn(&Harness<'_, TextureCraftApp>) -> bool) {
    let started = Instant::now();
    while !done(harness) {
        assert!(started.elapsed() < Duration::from_secs(60), "{what}");
        harness.step();
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_texture_library_becomes_smart_materials_the_shelf_lists_and_loads() {
    let root = tempfile::tempdir().unwrap();
    texturecraft_ui_egui::set_data_root(root.path().join("data"));
    let library = root.path().join("My textures");
    write_set(&library, "oak_planks_01", [140, 90, 50]);
    write_set(&library, "granite_01", [110, 110, 115]);
    // Enough work to be seen in the status bar
    for number in 1..=38 {
        write_set(&library, &format!("slate_{number:02}"), [60, 65, 70]);
    }

    let session = texturecraft_engine::sample_session(128, 32).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1920.0, 1032.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|context| TextureCraftApp::new(context, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().ui.shelf_path = vec!["user".into()];
    harness.state_mut().ui.shelf_tab = SMART_MATERIALS_TYPE;
    harness.run_steps(3);
    let layers = harness.state().session.doc.project.layers.len();
    let modified = harness.state().session.modified;

    harness.state_mut().make_smart_materials(library);
    run_until(&mut harness, "the status bar does not show the work", |harness| {
        harness.query_all_by_label_contains("Making smart materials from My textures").next().is_some()
    });
    run_until(&mut harness, "the materials were not made", |harness| harness.state().material_library_job.is_none());
    harness.run_steps(3);

    assert_eq!(harness.state().session.doc.project.layers.len(), layers, "the open project does not change");
    assert_eq!(harness.state().session.modified, modified);
    assert!(harness.query_by_label_contains("Smart materials made from My textures: 40").is_some(), "the result is announced");
    assert!(harness.query_by_role_and_label(Role::ListItem, "Granite 01").is_some());

    // The shelf's tile, not its picture, which carries the same name
    harness.get_by_role_and_label(Role::ListItem, "Oak Planks 01").click();
    harness.run_steps(3);
    assert!(harness.state().session.doc.project.layers.values().any(|layer| layer.name == "Oak Planks 01"), "a click adds the material");
}
