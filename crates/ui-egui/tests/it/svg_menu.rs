//! An SVG image's right-click menu changes how it is drawn: the kept file is drawn again

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_ui_egui::TextureCraftApp;

/// The Textures type's position in the shelf's type row (its table is crate-private)
const TEXTURES_TYPE: usize = 6;

const DRAWING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect x="10" y="10" width="30" height="30" fill="#ff0000"/></svg>"##;

#[test]
fn the_menu_of_an_svg_image_crops_it_to_the_drawing() {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = TEXTURES_TYPE;
    let (name, _) = harness.state_mut().session.import_svg_bytes("badge.svg", DRAWING.as_bytes().to_vec(), Default::default()).unwrap();
    harness.run_steps(4);
    let page = harness.state().session.images[&name].width as f32 / harness.state().session.images[&name].height as f32;

    harness.get_all_by_label(&name).next().unwrap_or_else(|| panic!("no tile {name}")).click_secondary();
    harness.run_steps(3);
    harness.get_by_label_contains("Cropped to the drawing").click();
    harness.run_steps(3);

    let image = &harness.state().session.images[&name];
    assert!(page > 1.5, "the page is twice as wide as it is high");
    assert_eq!(image.width, image.height, "cropped to the square it draws");
}

/// A red square on the left and a blue one on the right: two parts
const TWO_PARTS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect class="r" x="10" y="10" width="30" height="30" fill="#ff0000"/><rect class="b" x="60" y="10" width="30" height="30" fill="#0000ff"/></svg>"##;

#[test]
fn the_parts_window_lists_the_parts_its_search_finds_and_a_pick_draws_it_alone() {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = TEXTURES_TYPE;
    let (name, _) = harness.state_mut().session.import_svg_bytes("a-parts.svg", TWO_PARTS.as_bytes().to_vec(), Default::default()).unwrap();
    harness.run_steps(4);
    let red_before = red_texels(&harness, &name);

    harness.get_all_by_label(&name).next().unwrap_or_else(|| panic!("no tile {name}")).click_secondary();
    harness.run_steps(3);
    harness.get_by_label_contains("Choose a part of the drawing").click();
    harness.run_steps(3);
    harness.get_by_label("Search parts").click();
    harness.run_steps(1);
    harness.event(egui::Event::Text("b".into()));
    harness.run_steps(3);
    assert!(harness.query_by_label_contains("Part 1").is_none(), "the search leaves out the red part");

    harness.get_by_label_contains("Part 2").click();
    harness.run_steps(3);
    assert!(red_before > 0 && red_texels(&harness, &name) == 0, "the picked blue part is drawn alone");

    harness.get_by_label("The whole drawing").click();
    harness.run_steps(3);
    assert!(red_texels(&harness, &name) > 0, "the whole drawing again");
}

/// Texels of image `name` that are mostly red
fn red_texels(harness: &Harness<'_, TextureCraftApp>, name: &str) -> usize {
    harness.state().session.images[name].rgba.iter().filter(|texel| texel[0] > 0.5 && texel[2] < 0.5 && texel[3] > 0.5).count()
}

#[test]
fn the_parts_window_takes_the_keyboard_and_escape_closes_it() {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = TEXTURES_TYPE;
    let (name, _) = harness.state_mut().session.import_svg_bytes("a-parts.svg", TWO_PARTS.as_bytes().to_vec(), Default::default()).unwrap();
    harness.run_steps(4);

    harness.get_all_by_label(&name).next().unwrap_or_else(|| panic!("no tile {name}")).click_secondary();
    harness.run_steps(3);
    harness.get_by_label_contains("Choose a part of the drawing").click();
    harness.run_steps(3);
    assert!(harness.get_by_label("Search parts").is_focused(), "the search has the keyboard when the window opens");

    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_by_label("Search parts").is_none(), "Escape closed the window");
    assert!(harness.get_all_by_label(&name).any(|node| node.is_focused()), "the keyboard is back on the tile the window was opened from");
}
