//! The view-mode select: "Other..." with its image picker, and the fall back to the material when the shown image goes.

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use texturecraft_engine::ViewMode;
use texturecraft_ui_egui::TextureCraftApp;

fn harness() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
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

/// Clicks the entry `label` of the open list (a long list scrolls inside the viewport's height)
fn pick(h: &mut Harness<'_, TextureCraftApp>, label: &str) {
    if h.query_by_label(label).is_none() {
        let shown: Vec<_> = h
            .get_all_by_role(Role::ListBoxOption)
            .chain(h.get_all_by_role(Role::MenuItem))
            .map(|node| (node.accesskit_node().label(), node.rect()))
            .collect();
        eprintln!(
            "DIAG other_opens_an_image_picker_and_shows_the_chosen_image: no {label}; popup open {} entries {shown:?}",
            egui::Popup::is_any_open(&h.ctx)
        );
    }
    h.get_by_label(label).scroll_to_me();
    h.run_steps(12);
    h.get_by_label(label).click();
    h.run_steps(3);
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
    pick(&mut h, "Other...");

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
