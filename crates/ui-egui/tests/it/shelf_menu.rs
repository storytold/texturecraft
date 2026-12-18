//! An asset tile's right-click menu: the info block says what the asset is, and its rows act on it

use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use texturecraft_engine::materials::MATERIALS;
use texturecraft_ui_egui::TextureCraftApp;

/// The types' positions in the shelf's type row (its table is crate-private)
const MATERIALS_TYPE: usize = 0;
const MASKS_TYPE: usize = 2;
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

fn right_click(harness: &mut Harness<'_, TextureCraftApp>, label: &str) {
    crate::shelf_tile(harness, label).click_secondary();
    harness.run_steps(3);
}

/// Answers the file pick the app is waiting for with `files`, as a user choosing them in the dialog
fn answer_pick(harness: &mut Harness<'_, TextureCraftApp>, files: &[std::path::PathBuf]) {
    let ctx = harness.ctx.clone();
    texturecraft_ui_egui::control::handle(harness.state_mut(), &ctx, "ui.pick", &json!({"files": files}));
    harness.run_steps(4);
}

#[test]
fn export_resource_writes_the_image_as_imported() {
    let mut harness = shelf(TEXTURES_TYPE);
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([180, 90, 40, 255])).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
    let name = harness.state_mut().session.import_resource_bytes("plate.png", bytes.clone()).unwrap();
    harness.run_steps(3);
    let dir = super::temp_dir::TempDir::new("shelf-export-resource");
    let target = dir.join("exported.png");

    right_click(&mut harness, &name);
    harness.get_by_label("Export resource...").click();
    harness.run_steps(4);
    answer_pick(&mut harness, std::slice::from_ref(&target));

    assert_eq!(std::fs::read(&target).unwrap(), bytes, "the exported file is the resource's own bytes");
}

fn preset_names(harness: &Harness<'_, TextureCraftApp>) -> Vec<String> {
    harness.state().session.brush_presets.list.iter().map(|preset| preset.name.clone()).collect()
}

/// Selects the menu's Name field text and types `text`
fn type_name(harness: &mut Harness<'_, TextureCraftApp>, text: &str) {
    harness.get_by_role_and_label(egui::Role::TextInput, "Name").click();
    harness.run_steps(3);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.event(egui::Event::Text(text.into()));
    harness.run_steps(3);
}

#[test]
fn a_saved_brush_name_field_renames_on_enter_and_not_on_escape() {
    let dir = super::temp_dir::TempDir::new("shelf-rename-brush");
    let mut harness = shelf(BRUSHES_TYPE);
    harness.state_mut().session.brush_presets.dir = Some(dir.to_path_buf());

    // Keep the saved brush in view at the beginning of the sorted grid
    texturecraft_engine::execute(&mut harness.state_mut().session, "brush.preset.store", &json!({"name": "Aa ink"})).unwrap();
    harness.run_steps(3);

    right_click(&mut harness, "Aa ink");
    type_name(&mut harness, "Never applied");
    harness.key_press(Key::Escape);
    harness.run_steps(3);

    assert_eq!(preset_names(&harness), ["Aa ink"], "Escape keeps the name");

    right_click(&mut harness, "Aa ink");
    type_name(&mut harness, "Aa pen");
    harness.key_press(Key::Enter);
    harness.run_steps(3);

    assert_eq!(preset_names(&harness), ["Aa pen"], "Enter renames the brush");
}

#[test]
fn a_project_image_menu_renames_it_keeping_its_star_and_greys_reload_without_a_file() {
    let mut harness = shelf(TEXTURES_TYPE);
    let mut bytes = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([180, 90, 40, 255])).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
    let name = harness.state_mut().session.import_resource_bytes("plate.png", bytes).unwrap();
    harness.run_steps(3);
    pick_from_menu(&mut harness, &name, "Add to favorites");

    right_click(&mut harness, &name);
    assert!(harness.get_by_label("Reload").accesskit_node().is_disabled(), "an image not imported from a file can't reload");
    type_name(&mut harness, "stone");
    harness.key_press(Key::Enter);
    harness.run_steps(3);

    let resources = &harness.state().session.doc.resources;
    assert!(resources.contains_key("stone.png") && !resources.contains_key(&name), "Enter renames the image, keeping its extension");
    let favorites: Vec<&str> = harness.state().ui.shelf_favorites.iter().map(|favorite| favorite.id.as_str()).collect();
    assert_eq!(favorites, ["stone.png"], "the star follows the rename");
}

/// Whether the tile `first` comes before the tile `second` in the grid (rows top to bottom, each left to right)
fn comes_before(harness: &Harness<'_, TextureCraftApp>, first: &str, second: &str) -> bool {
    let place = |label: &str| {
        let rect = crate::shelf_tile(harness, label).rect();
        (rect.top(), rect.left())
    };
    place(first) < place(second)
}

fn pick_from_menu(harness: &mut Harness<'_, TextureCraftApp>, tile: &str, row: &str) {
    right_click(harness, tile);
    harness.get_by_label(row).click();
    harness.run_steps(3);
}

#[test]
fn favorites_come_first_newest_first_with_a_star_until_removed() {
    let mut plain: Vec<_> = MATERIALS.iter().filter(|material| !material.smart).collect();
    plain.sort_by_key(|material| material.label.to_lowercase());
    let (first, second, third) = (plain[0].label, plain[1].label, plain[2].label);
    let mut harness = shelf(MATERIALS_TYPE);

    pick_from_menu(&mut harness, third, "Add to favorites");
    pick_from_menu(&mut harness, second, "Add to favorites");

    assert!(comes_before(&harness, second, third) && comes_before(&harness, third, first), "favorites first, the newest first");
    let names = |label: &str| crate::shelf_tile(&harness, label).accesskit_node().label().unwrap_or_default();
    assert!(names(second).contains("Favorite"), "the star is announced with the tile's name");
    assert!(!names(first).contains("Favorite"));

    pick_from_menu(&mut harness, second, "Remove from favorites");

    assert!(comes_before(&harness, first, second), "a removed favorite goes back to its place by name");
    assert!(comes_before(&harness, third, first), "the other favorite stays first");
}

#[test]
fn set_custom_preview_shows_a_picked_picture_until_removed() {
    let material = MATERIALS.iter().filter(|material| !material.smart).min_by_key(|material| material.label.to_lowercase()).unwrap();
    let mut harness = shelf(MATERIALS_TYPE);
    let dir = super::temp_dir::TempDir::new("shelf-custom-preview");
    let picture = dir.join("preview.png");
    image::RgbaImage::from_pixel(8, 4, image::Rgba([40, 160, 90, 255])).save(&picture).unwrap();
    let not_a_picture = dir.join("notes.png");
    std::fs::write(&not_a_picture, b"not a picture").unwrap();
    let picked =
        |harness: &Harness<'_, TextureCraftApp>| harness.state().ui.shelf_custom_previews.iter().map(|preview| preview.file.clone()).collect::<Vec<_>>();

    pick_from_menu(&mut harness, material.label, "Set custom preview...");
    answer_pick(&mut harness, std::slice::from_ref(&picture));

    assert_eq!(picked(&harness), std::slice::from_ref(&picture), "the tile shows the picked picture");

    pick_from_menu(&mut harness, material.label, "Set custom preview...");
    answer_pick(&mut harness, &[not_a_picture]);

    assert_eq!(picked(&harness), [picture], "a file that isn't a picture leaves the preview as it was");

    pick_from_menu(&mut harness, material.label, "Remove custom preview");

    assert!(picked(&harness).is_empty(), "the tile shows its own thumbnail again");
    right_click(&mut harness, material.label);
    assert!(harness.query_by_label("Remove custom preview").is_none(), "only a tile with a custom preview offers to remove it");
}

#[test]
fn custom_preview_textures_live_until_their_last_tile_releases_them() {
    let mut materials: Vec<_> = MATERIALS.iter().filter(|material| !material.smart).collect();
    materials.sort_by_key(|material| material.label.to_lowercase());
    let (first, second) = (materials[0].label, materials[1].label);
    let directory = super::temp_dir::TempDir::new("shared-shelf-preview");
    let shared = directory.join("shared.png");
    let replacement = directory.join("replacement.png");
    let last = directory.join("last.png");
    let background = directory.join("background.png");
    for path in [&shared, &replacement, &last, &background] {
        image::RgbaImage::from_pixel(164, 164, image::Rgba([40, 160, 90, 255])).save(path).unwrap();
    }

    // Keep unrelated material thumbnails stable and shared, so the counts below describe only the preview files
    // added and released by this test.
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = MATERIALS_TYPE;
    harness.state_mut().ui.shelf_custom_previews = MATERIALS
        .iter()
        .filter(|material| material.label != first && material.label != second)
        .map(|material| texturecraft_ui_egui::shelf_custom_preview::ShelfCustomPreview {
            kind: "material".into(),
            id: material.id.into(),
            file: background.clone(),
        })
        .collect();
    harness.run_steps(12);

    // Each tile's delayed hover tip has its own material preview texture. Prime both before the
    // allocation baseline, since the menu interactions below hover these tiles too.
    for label in [first, second] {
        let at = harness.get_by_role_and_label(egui::accesskit::Role::ListItem, label).rect().center();
        harness.hover_at(at);
        harness.run_steps(60);
    }
    harness.hover_at(egui::pos2(-100.0, -100.0));
    harness.run_steps(3);

    let allocated = |harness: &Harness<'_, TextureCraftApp>| {
        harness
            .ctx
            .tex_manager()
            .read()
            .allocated()
            .filter(|(_, texture)| texture.name.starts_with("thumbs:pictures/"))
            .fold((0, 0), |(count, bytes), (_, texture)| (count + 1, bytes + texture.size[0] * texture.size[1] * texture.bytes_per_pixel))
    };

    // The shared background preview is decoded on the thumbnail worker. Establish the baseline
    // only after its texture, and any other visible thumbnail work, has settled.
    let mut previous = allocated(&harness);
    let mut stable_frames = 0;
    for _ in 0..120 {
        harness.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(2));
        let current = allocated(&harness);
        if current == previous {
            stable_frames += 1;
            if stable_frames == 6 {
                break;
            }
        } else {
            previous = current;
            stable_frames = 0;
        }
    }
    assert_eq!(stable_frames, 6, "the preview fixture settles before measuring allocations");

    // The final cleared state also accounts for ordinary thumbnails loaded during the interaction.
    let mut answers = vec![shared.clone(), shared, replacement, last].into_iter();

    pick_from_menu(&mut harness, first, "Set custom preview...");
    let path = answers.next().unwrap();
    answer_pick(&mut harness, std::slice::from_ref(&path));
    pick_from_menu(&mut harness, second, "Set custom preview...");
    let path = answers.next().unwrap();
    answer_pick(&mut harness, std::slice::from_ref(&path));
    let shared = allocated(&harness);
    pick_from_menu(&mut harness, first, "Set custom preview...");
    let path = answers.next().unwrap();
    answer_pick(&mut harness, std::slice::from_ref(&path));
    let separate = allocated(&harness);
    pick_from_menu(&mut harness, second, "Remove custom preview");
    let remaining = allocated(&harness);
    pick_from_menu(&mut harness, first, "Set custom preview...");
    let path = answers.next().unwrap();
    answer_pick(&mut harness, std::slice::from_ref(&path));
    let replaced_last = allocated(&harness);
    pick_from_menu(&mut harness, first, "Remove custom preview");
    let cleared = allocated(&harness);

    println!(
        "Custom preview (textures, bytes): shared {shared:?}, replaced {separate:?}, removed {remaining:?}, replaced last {replaced_last:?}, cleared {cleared:?}"
    );
    let shared_size = shared.1 - cleared.1;
    assert_eq!(shared.0 - cleared.0, 1, "two tiles sharing a custom preview allocate one texture");
    assert!(shared_size > 0);
    assert_eq!((separate.0 - cleared.0, separate.1 - cleared.1), (2, 2 * shared_size));
    assert_eq!((remaining.0 - cleared.0, remaining.1 - cleared.1), (1, shared_size));
    assert_eq!((replaced_last.0 - cleared.0, replaced_last.1 - cleared.1), (1, shared_size));
    assert!(harness.state().ui.shelf_custom_previews.iter().all(|preview| preview.file == background), "the last custom references are removed");
}

#[test]
fn the_shelf_uploads_only_the_project_thumbnails_in_view() {
    const RESOURCE_COUNT: usize = 100;
    let mut harness = shelf(TEXTURES_TYPE);
    harness.state_mut().ui.shelf_filter = "visible-tile".into();
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(64, 64, image::Rgba([80, 140, 40, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    for index in 0..RESOURCE_COUNT {
        harness.state_mut().session.import_resource_bytes(&format!("visible-tile-{index:03}.png"), png.clone()).unwrap();
    }

    harness.run_steps(3);

    let allocated = harness
        .ctx
        .tex_manager()
        .read()
        .allocated()
        .filter(|(_, texture)| texture.name.starts_with("thumbs:pictures/"))
        .fold((0, 0), |(count, bytes), (_, texture)| (count + 1, bytes + texture.size[0] * texture.size[1] * texture.bytes_per_pixel));
    println!("Shelf of {RESOURCE_COUNT} textures: {} uploads retained, {} bytes", allocated.0, allocated.1);
    assert!(allocated.0 > 0 && allocated.0 < RESOURCE_COUNT);
}

#[test]
fn a_focused_smart_mask_can_append_without_replacing_the_existing_mask() {
    let mut harness = shelf(MASKS_TYPE);
    let mask = texturecraft_engine::smart_masks::SMART_MASKS.iter().min_by_key(|mask| mask.label.to_lowercase()).unwrap();
    let layer = harness.state().session.selected_layer().unwrap();
    texturecraft_engine::execute(&mut harness.state_mut().session, "mask.smart.apply", &json!({"name": mask.id, "layer": layer.0})).unwrap();
    harness.run_steps(3);
    let before = harness.state().session.doc.project.layer(layer).unwrap().mask.clone().unwrap();
    let history = harness.state().session.history_labels().len();

    harness.get_all_by_label(mask.label).next().unwrap().focus();
    harness.run_steps(2);
    assert!(harness.get_all_by_label(mask.label).next().unwrap().is_focused());
    harness.key_press_modifiers(Modifiers::SHIFT, Key::F10);
    harness.run_steps(3);
    assert!(harness.get_by_label("Append to mask").is_focused());
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    assert!(harness.get_all_by_label(mask.label).next().unwrap().is_focused(), "keyboard focus returns to the tile after appending");

    let after = harness.state().session.doc.project.layer(layer).unwrap().mask.as_ref().unwrap().effects.clone();
    assert!(after.len() > before.effects.len());
    assert_eq!(&after[..before.effects.len()], &before.effects);
    assert_eq!(harness.state().session.history_labels().len(), history + 1);
    texturecraft_engine::execute(&mut harness.state_mut().session, "edit.undo", &json!({})).unwrap();
    assert_eq!(harness.state().session.doc.project.layer(layer).unwrap().mask.as_ref(), Some(&before));
}
