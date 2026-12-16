//! A library added in Settings > Libraries lists its pictures, environments and brushes from every subfolder under its own name, and a gone folder says so without losing what the project uses

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use texturecraft_engine::execute;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::LibraryLocation;

/// Every type picked: the shelf's no-type value, the type count before Fonts (crate-private)
const ALL_TYPES: usize = 8;
/// How long the folder reading (a thread) may take before a test gives up
const READ_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

fn png(value: u8) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([value, value, value, 255]))
        .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    bytes
}

/// An app whose only added library is `name` at `folder`, showing every type in that library
fn harness(session: texturecraft_engine::Session, name: &str, folder: &std::path::Path) -> Harness<'static, TextureCraftApp> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    let state = harness.state_mut();
    state.ui.prefs.libraries = vec![LibraryLocation { name: name.into(), path: folder.display().to_string() }];
    state.ui.shelf_tab = ALL_TYPES;
    state.ui.shelf_path = vec![format!("library:{name}")];
    harness
}

/// Step until `label` shows (the folders are read on a thread)
fn wait_for(harness: &mut Harness<'_, TextureCraftApp>, label: &str) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed() < READ_WAIT {
        harness.run_steps(2);
        if harness.query_by_label(label).is_some() {
            return true;
        }

        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    false
}

#[test]
fn an_added_library_lists_every_kind_from_its_subfolders_under_its_name() {
    let dir = super::temp_dir::TempDir::new("shelf-library-kinds");
    std::fs::create_dir_all(dir.join("stone/wet")).unwrap();
    std::fs::write(dir.join("stone/wet/rock.png"), png(90)).unwrap();
    std::fs::write(dir.join("sky.hdr"), b"not read for the listing").unwrap();
    std::fs::write(dir.join("soft.tcbrush"), b"{}").unwrap();
    std::fs::write(dir.join("notes.txt"), b"not an asset").unwrap();
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = harness(session, "plates", &dir);

    assert!(wait_for(&mut harness, "rock"), "a picture two folders down is listed");
    assert!(harness.query_by_label("sky").is_some(), "an HDR file is listed (as an environment)");
    assert!(harness.query_by_label("soft").is_some(), "a saved brush is listed");
    assert!(harness.query_by_label("notes").is_none(), "other files are not");
    assert!(harness.query_all_by_label("plates").next().is_some(), "the library shows by the name it was given");

    // Its subfolder narrows the list as a built-in folder does
    harness.state_mut().ui.shelf_path = vec!["library:plates".into(), "stone".into()];
    harness.run_steps(3);
    assert!(harness.query_by_label("rock").is_some());
    assert!(harness.query_by_label("sky").is_none(), "only what is inside stone");

    // A click imports the picture once and adds it as an image layer; a second click reuses that import
    let (layers, images) = (harness.state().session.doc.project.layers.len(), harness.state().session.doc.resources.len());
    let steps = harness.state().session.history_labels().len();
    harness.get_by_label("rock").click();
    harness.run_steps(3);
    assert_eq!(harness.state().session.history_labels().len(), steps + 1, "the import and the layer are one undo step");
    harness.state_mut().session.undo().unwrap();
    let undone = &harness.state().session.doc;
    assert_eq!((undone.project.layers.len(), undone.resources.len()), (layers, images), "which takes both back");
    harness.state_mut().session.redo().unwrap();
    harness.run_steps(2);
    harness.get_by_label("rock").click();
    harness.run_steps(3);
    let session = &harness.state().session;
    assert_eq!(session.doc.resources.len(), images + 1, "one import for both clicks");
    assert!(session.doc.project.layers.len() > layers, "the picture became a layer");
}

#[test]
fn a_gone_library_folder_is_marked_and_the_project_keeps_its_images() {
    let dir = super::temp_dir::TempDir::new("shelf-library-gone");
    let folder = dir.join("plates");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("rust.png"), png(120)).unwrap();
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let name =
        execute(&mut session, "resource.import", &json!({"path": folder.join("rust.png").display().to_string()})).unwrap()["name"].as_str().unwrap().to_owned();
    let layer = execute(&mut session, "layer.add.fill", &json!({})).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": "baseColor", "image": name})).unwrap();

    // The library's folder is gone before the panel first reads it
    std::fs::remove_dir_all(&folder).unwrap();
    let mut harness = harness(session, "plates", &folder);

    assert!(wait_for(&mut harness, "Folder not found"), "the gone library says so where its files would be");
    let crumb = harness.query_by_label("plates").expect("the path names the gone library by its plain name, not after the warning sign");
    assert_eq!(crumb.accesskit_node().description().as_deref(), Some("Folder not found"), "and tells screen readers its folder is gone");

    harness.state_mut().ui.shelf_path = vec!["project".into()];
    harness.run_steps(3);
    assert!(harness.query_by_label(&name).is_some(), "the project's copy of its picture is still listed");
    assert!(harness.state().session.doc.resources.contains_key(&name), "and still there for the fill that uses it");
}

/// A plain app showing every type
fn plain_harness() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1920.0, 1032.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = ALL_TYPES;
    harness.run_steps(4);
    harness
}

/// Whether the Assets list shows a tile whose name starts with `start` (tiles are buttons; the Layers panel's rows are list items)
fn tile_starting(harness: &Harness<'_, TextureCraftApp>, start: &str) -> bool {
    harness.get_all_by_role(egui::Role::Button).any(|tile| tile.accesskit_node().label().is_some_and(|label| label.starts_with(start)))
}

#[test]
fn the_fonts_type_lists_the_installed_fonts_as_tiles() {
    let faces = texturecraft_engine::formats::fonts::system_fonts();
    let Some(face) = faces.first() else {
        panic!("this computer has no installed fonts to list");
    };

    let mut harness = plain_harness();
    harness.state_mut().ui.shelf_filter = format!("\"{}\"", face.family);

    let start = std::time::Instant::now();
    while start.elapsed() < READ_WAIT && !tile_starting(&harness, &face.family) {
        harness.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(tile_starting(&harness, &face.family), "{} is listed once the fonts are read", face.family);

    harness.get_by_role_and_label(egui::Role::Button, "Fonts").click();
    harness.run_steps(3);
    harness.state_mut().ui.shelf_filter.clear();
    harness.run_steps(3);
    assert!(tile_starting(&harness, &face.family), "the Fonts type lists it");
    let first_material = texturecraft_engine::materials::MATERIALS[0].label;
    assert!(!tile_starting(&harness, first_material), "the Fonts type lists fonts alone");
}

#[test]
fn hidden_starter_assets_leave_the_assets_panel_until_shown_again() {
    let material = texturecraft_engine::materials::MATERIALS[0].label;
    let mut harness = plain_harness();
    harness.state_mut().ui.shelf_panes.filter_by_path = true;
    harness.run_steps(3);
    assert!(harness.query_all_by_role_and_label(egui::Role::Button, material).next().is_some(), "{material} is a starter asset");
    assert!(harness.query_by_label("Starter assets").is_some(), "Filter by path lists the starter assets");

    harness.state_mut().ui.prefs.hidden_libraries = vec!["starter".into()];
    harness.run_steps(3);
    assert!(harness.query_all_by_role_and_label(egui::Role::Button, material).next().is_none(), "hidden starter assets are not listed");
    assert!(harness.query_by_label("Starter assets").is_none(), "nor is their library in Filter by path");

    harness.state_mut().ui.prefs.hidden_libraries.clear();
    harness.run_steps(3);
    assert!(harness.query_all_by_role_and_label(egui::Role::Button, material).next().is_some(), "shown again");
}

#[test]
fn removing_a_library_releases_its_tile_pictures() {
    const PICTURES: usize = 6;

    let dir = super::temp_dir::TempDir::new("shelf-library-release");
    for index in 0..PICTURES {
        std::fs::write(dir.join(format!("plate{index}.png")), png(index as u8 * 40)).unwrap();
    }
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = harness(session, "plates", &dir);
    let pictures = |harness: &Harness<'_, TextureCraftApp>| {
        harness.ctx.tex_manager().read().allocated().filter(|(_, texture)| texture.name.starts_with("thumb_saved-library-file:")).count()
    };
    assert!(wait_for(&mut harness, "plate0"));
    let start = std::time::Instant::now();
    while pictures(&harness) < PICTURES && start.elapsed() < READ_WAIT {
        harness.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(pictures(&harness), PICTURES, "every tile's picture loaded");

    harness.state_mut().ui.prefs.libraries.clear();
    let start = std::time::Instant::now();
    while harness.query_by_label("plate0").is_some() && start.elapsed() < READ_WAIT {
        harness.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    harness.run_steps(2);

    assert!(harness.query_by_label("plate0").is_none(), "the library left the panel");
    assert_eq!(pictures(&harness), 0, "its tile pictures were released");
}
