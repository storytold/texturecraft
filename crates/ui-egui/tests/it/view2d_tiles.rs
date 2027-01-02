//! The 2D view of a UV tile project: the tile info toggle exists only there and flips the saved flag

use egui::Role;
use egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::Session;
use texturecraft_engine::geom::primitives;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::ViewLayout;

const BUTTON: &str = "UV tile info";
const SETTLE_FRAMES: usize = 3;

fn app_with(session: Session) -> Harness<'static, TextureCraftApp> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .with_pixels_per_point(1.0)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().ui.layout = ViewLayout::Only3D;
    harness.run_steps(4);

    // The 3D view then fills the rect the 2D view fills
    harness.state_mut().ui.layout = ViewLayout::Only2D;
    harness.run_steps(4);
    harness
}

fn tiled_app() -> Harness<'static, TextureCraftApp> {
    app_with(Session::new_project("Tiles", primitives::udim_plane().unwrap(), "builtin:udim_plane", None, 128).unwrap())
}

/// Whether the toggle reports itself on
fn toggled_on(harness: &Harness<'_, TextureCraftApp>) -> bool {
    harness.get_by_role_and_label(Role::Button, BUTTON).accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn accessible_tile_labels_inherit_the_rectangular_set_size() {
    let mut h = tiled_app();
    texturecraft_engine::execute(&mut h.state_mut().session, "textureSet.resolution", &serde_json::json!({"resolution": 256, "height": 128})).unwrap();
    h.event(egui::Event::PointerGone);
    h.run_steps(SETTLE_FRAMES);

    assert!(h.query_by_role_and_label(Role::Label, "1001 (256 × 128)").is_some());
}

#[test]
fn the_tile_label_includes_only_an_explicit_resolution_and_hides_with_tile_info() {
    let mut h = tiled_app();
    let session = &mut h.state_mut().session;
    texturecraft_engine::execute(session, "textureSet.tile.resolution", &serde_json::json!({"tile": 1002, "resolution": 256})).unwrap();
    let name = session.doc.project.texture_sets[0].name.clone();
    h.run_steps(SETTLE_FRAMES);
    let label = format!("{name} - 1002 (256 × 256)");
    hover_second_tile(&mut h);
    h.run_steps(2);
    assert!(h.query_by_label(&label).is_some());
    assert!(h.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "1002 (256 × 256)")));
    // Tile 1001 inherits the smaller size. Pick inside its top-left quarter in both layouts.
    let view = super::uv_view_on_screen(&h);
    h.hover_at(view.to_screen(craft::behavior::kurbo::Point::new(64.0, 64.0)));
    h.run_steps(2);
    assert!(h.query_by_label(&format!("{name} - 1001")).is_some());
    h.state_mut().ui.uv_tile_info = false;
    h.run_steps(2);
    assert!(h.query_by_label(&format!("{name} - 1001")).is_none());
}

/// Changing a tile's size doubles the atlas but leaves the view centered at the old texel.
fn hover_second_tile(h: &mut Harness<'_, TextureCraftApp>) {
    let view = super::uv_view_on_screen(h);
    let (width, height) = h.state().session.doc.project.texture_sets[0].size();
    let at = view.to_screen(craft::behavior::kurbo::Point::new(f64::from(width) * 0.625, f64::from(height) * 0.25));
    assert!(view.rect.contains(at));
    h.hover_at(at);
}

fn compact_tiles() -> Harness<'static, TextureCraftApp> {
    let mut h = tiled_app();
    texturecraft_engine::execute(&mut h.state_mut().session, "textureSet.tile.resolution", &serde_json::json!({"tile": 1002, "resolution": 256})).unwrap();
    h.state_mut().ui.layout = ViewLayout::Split;
    h.run_steps(SETTLE_FRAMES);
    let shown = super::uv_view_on_screen(&h).zoom * 512.0;
    h.state_mut().ui.uv_view.zoom *= 120.0 / shown;
    h.event(egui::Event::PointerGone);
    h.run_steps(SETTLE_FRAMES);
    assert!(h.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "1002")));
    h
}

#[test]
fn compact_tile_sizes_are_readable_without_a_pointer_and_allow_panning() {
    let mut h = compact_tiles();
    let label = "1002 (256 × 256)";
    let at = h.get_by_role_and_label(Role::Label, label).rect().center();
    assert!(h.query_by_role_and_label(Role::Label, "1001 (128 × 128)").is_some());
    let before = h.state().ui.uv_view.center;

    h.hover_at(at);
    h.run_steps(2);
    let middle = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Middle, pressed, modifiers: egui::Modifiers::NONE };
    h.event(middle(at, true));
    h.run_steps(2);
    let end = at + egui::vec2(35.0, 0.0);
    h.hover_at(end);
    h.run_steps(2);
    h.event(middle(end, false));
    h.run_steps(2);

    assert_ne!(h.state().ui.uv_view.center, before, "the number leaves the view's drag alone");
    h.state_mut().ui.uv_tile_info = false;
    h.run_steps(SETTLE_FRAMES);
    assert!(h.query_by_role_and_label(Role::Label, label).is_none());
}

#[test]
fn compact_tile_hover_keeps_the_resolution_visible_after_a_long_name() {
    let mut h = compact_tiles();
    let rect = super::uv_view_on_screen(&h).rect;
    for name in ["Material ".repeat((rect.width() / 35.0) as usize), "X".repeat(1024)] {
        h.state_mut().session.doc.project.texture_sets[0].name = name.clone();
        hover_second_tile(&mut h);
        h.run_steps(SETTLE_FRAMES);

        let full = format!("{name} - 1002 (256 × 256)");
        let bounds = h.get_by_role_and_label(Role::Label, &full).rect();
        assert!(rect.contains_rect(bounds));
        assert!(
            h.output().shapes.iter().any(|s| {
                let egui::Shape::Text(t) = &s.shape else { return false };
                let shown: String = t.galley.rows.iter().map(|row| row.text()).collect();
                shown.ends_with("1002 (256 × 256)") && !t.galley.elided && s.clip_rect.contains_rect(egui::Rect::from_min_size(t.pos, t.galley.size()))
            }),
            "the final glyphs fit in the viewport label"
        );
    }
}

#[test]
fn the_tile_info_button_exists_only_in_uv_tile_projects_and_toggles_the_numbers() {
    let plain = app_with(texturecraft_engine::sample_session(256, 64).unwrap());
    assert!(plain.query_by_role_and_label(Role::Button, BUTTON).is_none(), "no UV tiles, no button");

    let mut harness = tiled_app();
    assert!(harness.state().ui.uv_tile_info && toggled_on(&harness), "numbers and label on to start with");
    harness.get_by_role_and_label(Role::Button, BUTTON).click();
    harness.run_steps(SETTLE_FRAMES);
    assert!(!harness.state().ui.uv_tile_info && !toggled_on(&harness), "hidden after the click");
    harness.get_by_role_and_label(Role::Button, BUTTON).click();
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.state().ui.uv_tile_info && toggled_on(&harness), "shown again");
}
