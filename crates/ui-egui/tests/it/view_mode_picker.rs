//! The view-mode select: "Other..." with its image picker, and the fall back to the material when the shown image goes.

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use texturecraft_engine::ViewMode;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::{Mode, ViewLayout};

fn harness() -> Harness<'static, TextureCraftApp> {
    sized_harness(egui::vec2(1600.0, 960.0))
}

fn sized_harness(window: egui::Vec2) -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(window)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);
    h
}

/// The view picker of a view header, which shows `value`
fn picker<'a>(h: &'a Harness<'_, TextureCraftApp>, value: &str) -> egui_kittest::Node<'a> {
    h.get_all_by_role(Role::ComboBox).find(|node| node.value().as_deref() == Some(value)).unwrap_or_else(|| panic!("a view picker showing {value}"))
}

/// Picks the open list's last entry from the keyboard: the long list shows only the rows in its scrolled window, so
/// End brings the last one in and makes it active, and Enter picks it
fn pick_last(h: &mut Harness<'_, TextureCraftApp>) {
    for key in [egui::Key::End, egui::Key::Enter] {
        h.key_press(key);
        h.run_steps(3);
    }
}

fn open(h: &mut Harness<'_, TextureCraftApp>, value: &str) {
    picker(h, value).click();
    h.run_steps(3);
}

fn png() -> Vec<u8> {
    let mut png = Vec::new();
    let image = image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 40, 40, 255]));
    image::DynamicImage::ImageRgba8(image).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    png
}

#[test]
fn other_opens_an_image_picker_and_shows_the_chosen_image() {
    let mut h = harness();
    let name = h.state_mut().session.import_resource_bytes("stone.png", png()).unwrap();
    h.run_steps(3);
    open(&mut h, "Material");
    // "Other..." is the list's last entry
    pick_last(&mut h);

    h.get_by_label(&name).click();
    h.run_steps(3);

    assert_eq!(h.state().session.view, ViewMode::Image);
    assert_eq!(h.state().session.view_image.as_deref(), Some(name.as_str()));
    picker(&h, &name);
}

#[test]
fn removing_the_shown_image_brings_the_material_back() {
    let mut h = harness();
    let name = h.state_mut().session.import_resource_bytes("stone.png", png()).unwrap();
    h.state_mut().run("viewport.view", serde_json::json!({"mode": "image", "image": name}));
    h.run_steps(3);
    h.state_mut().run("resource.remove", serde_json::json!({"name": name}));
    h.run_steps(3);
    assert_eq!(h.state().session.view, ViewMode::Material);
    picker(&h, "Material");
}

/// The shown header selects named `name`, as (value, rect), from left to right
fn header_selects(h: &Harness<'_, TextureCraftApp>, name: &str) -> Vec<(String, egui::Rect)> {
    let mut found: Vec<_> = h
        .query_all_by(|node| node.role() == Role::ComboBox)
        .filter(|node| node.accesskit_node().label().as_deref() == Some(name) && node.rect().is_positive())
        .map(|node| (node.value().unwrap_or_default(), node.rect()))
        .collect();
    found.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
    found
}

#[test]
fn both_views_keep_the_camera_and_view_mode_pickers_in_a_1280_by_720_window() {
    for mode in [Mode::Painting, Mode::Baking] {
        let mut h = sized_harness(egui::vec2(1280.0, 720.0));
        h.state_mut().ui.layout = ViewLayout::Split;
        h.state_mut().ui.mode = mode;
        h.run_steps(4);

        let (cameras, modes) = (header_selects(&h, "View camera"), header_selects(&h, "View mode"));
        assert_eq!((cameras.len(), modes.len()), (2, 2), "{mode:?}: one of each above each view: {cameras:?} {modes:?}");
        for ((_, camera), (_, view_mode)) in cameras.iter().zip(&modes) {
            assert!(camera.right() < view_mode.left(), "{mode:?}: {camera:?} and {view_mode:?} sit side by side");
        }
    }

    // A channel is chosen in the narrowed picker, whose longest names do not push it out again
    let mut h = sized_harness(egui::vec2(1280.0, 720.0));
    h.state_mut().ui.layout = ViewLayout::Split;
    h.run_steps(4);
    open(&mut h, "Material");
    h.get_by_label("Specular roughness").click();
    h.run_steps(4);
    assert_eq!(h.state().session.view, ViewMode::Channel(texturecraft_engine::core::Channel::Roughness));
    let shown: Vec<String> = header_selects(&h, "View mode").into_iter().map(|(value, _)| value).collect();
    assert_eq!(shown, ["Specular roughness", "Specular roughness"]);
}
