//! Saved smart materials and smart masks: tiles in the grid like the built-in ones; their right-click menu renames, deletes with Undo and stars

use egui::{Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_ui_egui::TextureCraftApp;

/// The Smart materials type's position in the shelf's type row (its table is crate-private)
const SMART_TYPE: usize = 1;
/// The Smart masks type's position
const MASK_TYPE: usize = 2;
/// How long a saved asset's ball may take to draw on a busy machine before a test gives up
const BALL_DRAW_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(180);

/// The sample project with the shelf on Smart materials and `dir` added as a library location
fn shelf(dir: &std::path::Path) -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    let app = harness.state_mut();
    app.ui.shelf_tab = SMART_TYPE;
    let location = texturecraft_ui_egui::state::LibraryLocation { name: "test".into(), path: dir.display().to_string() };
    app.ui.prefs.libraries.push(location);
    app.library = None;
    harness.run_steps(4);
    harness
}

/// Opens the menu of the saved tile whose label ends with `name`
fn right_click(harness: &mut Harness<'_, TextureCraftApp>, name: &str) {
    harness.get_by(|node| node.role() == Role::Button && node.label().is_some_and(|label| label.ends_with(name))).click_secondary();
    harness.run_steps(3);
}

fn row_shown(harness: &Harness<'_, TextureCraftApp>, name: &str) -> bool {
    harness.query_by(|node| node.role() == Role::Button && node.label().is_some_and(|label| label.ends_with(name))).is_some()
}

#[test]
fn a_saved_smart_material_menu_renames_and_deletes_it_with_undo() {
    let dir = super::temp_dir::TempDir::new("shelf-saved-material");
    std::fs::write(dir.join("Zz rust.tcmat"), b"saved").unwrap();
    let mut harness = shelf(&dir);
    assert!(row_shown(&harness, "Zz rust"));

    right_click(&mut harness, "Zz rust");
    harness.get_by_role_and_label(Role::TextInput, "Name").click();
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.event(egui::Event::Text("Zz moss".into()));
    harness.key_press(Key::Enter);
    harness.run_steps(4);

    assert!(dir.join("Zz moss.tcmat").exists() && !dir.join("Zz rust.tcmat").exists(), "Enter renames the file");
    assert!(row_shown(&harness, "Zz moss"), "the list shows the new name");

    right_click(&mut harness, "Zz moss");
    harness.get_by_label("Delete").click();
    harness.run_steps(4);

    assert!(!dir.join("Zz moss.tcmat").exists());
    assert!(!row_shown(&harness, "Zz moss"), "the row goes with its file");
    assert!(harness.query_by_label("Deleted Zz moss").is_some(), "the strip names the deleted file");

    harness.get_by_role_and_label(Role::Link, "Undo").click();
    harness.run_steps(4);

    assert_eq!(std::fs::read(dir.join("Zz moss.tcmat")).unwrap(), b"saved", "Undo writes the file back");
    assert!(row_shown(&harness, "Zz moss"), "and lists it again");
}

#[test]
fn a_starred_saved_smart_material_shows_under_favorites_first() {
    let dir = super::temp_dir::TempDir::new("shelf-saved-favorite");
    std::fs::write(dir.join("Aa first.tcmat"), b"a").unwrap();
    std::fs::write(dir.join("Zz last.tcmat"), b"z").unwrap();
    let mut harness = shelf(&dir);

    right_click(&mut harness, "Zz last");
    harness.get_by_label("Add to favorites").click();
    harness.run_steps(3);

    // Reading order: a row above, or further left on the same row
    let place = |harness: &Harness<'_, TextureCraftApp>, name: &str| {
        let rect = harness.get_by(|node| node.role() == Role::Button && node.label().is_some_and(|label| label.ends_with(name))).rect();
        (rect.top(), rect.left())
    };
    let (favorite, other) = (place(&harness, "Zz last"), place(&harness, "Aa first"));
    assert!(favorite.0 < other.0 || (favorite.0 == other.0 && favorite.1 < other.1), "the favorite comes first");

    harness.state_mut().ui.shelf_favorites_only = true;
    harness.run_steps(3);

    assert!(row_shown(&harness, "Zz last"), "Favorites lists the starred file");
    assert!(!row_shown(&harness, "Aa first"));
}

/// The rect of the tile labelled exactly `name`
fn tile_rect(harness: &Harness<'_, TextureCraftApp>, name: &str) -> egui::Rect {
    harness.get_by(|node| node.role() == Role::Button && node.label().as_deref() == Some(name)).rect()
}

#[test]
fn saved_smart_materials_and_masks_are_tiles_among_the_built_in_ones_found_by_search() {
    let dir = super::temp_dir::TempDir::new("shelf-saved-tiles");
    std::fs::write(dir.join("Zz rust.tcmat"), b"saved").unwrap();
    std::fs::write(dir.join("Zz grime.tcmask"), b"saved").unwrap();
    let mut harness = shelf(&dir);
    let built_in = texturecraft_engine::materials::MATERIALS.iter().find(|material| material.smart).expect("a built-in smart material").label;

    let (saved, starter) = (tile_rect(&harness, "Zz rust"), tile_rect(&harness, built_in));
    assert!((saved.size() - starter.size()).length() < 0.5, "the saved file is a tile of the built-in tiles' size, not a row");
    assert!(harness.query_by_label("My smart materials").is_none(), "no separate list of saved files");

    // On Smart masks the saved mask is a tile too
    harness.state_mut().ui.shelf_tab = MASK_TYPE;
    harness.run_steps(3);
    assert!((tile_rect(&harness, "Zz grime").size() - starter.size()).length() < 0.5, "a saved smart mask is a tile as well");
    assert!(harness.query_by_label("My smart masks").is_none());

    // The search finds the saved tile and leaves the built-in one out
    harness.state_mut().ui.shelf_tab = SMART_TYPE;
    harness.state_mut().ui.shelf_filter = "rust zz".into();
    harness.run_steps(3);
    assert!(row_shown(&harness, "Zz rust"));
    assert!(harness.query_by(|node| node.role() == Role::Button && node.label().as_deref() == Some(built_in)).is_none());
}

/// Whether the tile named `name` draws a picture (a texture other than the font's) inside its rect
fn pictured(harness: &Harness<'_, TextureCraftApp>, name: &str) -> bool {
    let tile = tile_rect(harness, name);
    harness
        .output()
        .shapes
        .iter()
        .any(|clipped| clipped.shape.texture_id() != egui::TextureId::default() && tile.contains_rect(clipped.shape.visual_bounding_rect()))
}

/// Steps until `name`'s tile draws a picture; false if the worker has not drawn it within a generous time
fn run_until_pictured(harness: &mut Harness<'_, TextureCraftApp>, name: &str) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed() < BALL_DRAW_TIMEOUT {
        harness.run_steps(1);
        if pictured(harness, name) {
            return true;
        }

        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    false
}

#[test]
fn saved_smart_materials_and_masks_draw_their_ball_from_the_file_and_a_broken_file_keeps_its_glyph() {
    let dir = super::temp_dir::TempDir::new("shelf-saved-previews");
    let mut source = texturecraft_engine::sample_session(256, 64).unwrap();
    let run = |session: &mut texturecraft_engine::Session, id: &str, params: serde_json::Value| texturecraft_engine::execute(session, id, &params).unwrap();
    let fill = run(&mut source, "layer.add.fill", serde_json::json!({"color": [0.9, 0.1, 0.1]}))["layer"].clone();
    run(&mut source, "material.save", serde_json::json!({"layer": fill, "path": dir.join("Zz red.tcmat").display().to_string()}));
    run(&mut source, "mask.smart.apply", serde_json::json!({"name": "edges_sharp", "layer": fill}));
    run(&mut source, "mask.smart.create", serde_json::json!({"layer": fill, "path": dir.join("Zz edges.tcmask").display().to_string()}));
    // Sorts first, so the worker answers it before the good file
    std::fs::write(dir.join("Zz broken.tcmat"), b"not a smart material").unwrap();

    // The search keeps only these tiles in view: a tile out of view draws nothing
    let mut harness = shelf(&dir);
    harness.state_mut().ui.shelf_filter = "zz".into();
    assert!(run_until_pictured(&mut harness, "Zz red"), "the saved smart material's tile draws its ball");
    assert!(!pictured(&harness, "Zz broken"), "a file that does not read keeps its glyph card");

    harness.state_mut().ui.shelf_tab = MASK_TYPE;
    assert!(run_until_pictured(&mut harness, "Zz edges"), "the saved smart mask's tile draws its ball");
}
