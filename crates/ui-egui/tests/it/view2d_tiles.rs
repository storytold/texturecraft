//! The 2D view of a UV tile project: the tile info button left of the view mode, and the one mesh wireframe switch of Display Settings

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::Session;
use texturecraft_engine::geom::primitives;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::ViewLayout;

const BUTTON: &str = "uvtile_info_menu_button";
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
    app_with(Session::new_project("Tiles", primitives::udim_plane(), "builtin:udim_plane", None, 128).unwrap())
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
    let rect = h.ctx.read_response(texturecraft_ui_egui::viewport::view_2d_id()).unwrap().rect;
    let label = format!("{name} - 1002 (256 × 256)");
    h.hover_at(rect.center() + egui::vec2(rect.height() * 0.1, 0.0));
    h.run_steps(2);
    assert!(h.query_by_label(&label).is_some());
    assert!(h.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "1002 (256 × 256)")));
    // Tile 1001 inherits the smaller size. Pick inside its top-left quarter in both layouts.
    let scale = texturecraft_render::uv_view_scale(rect.aspect_ratio(), h.state().ui.uv_zoom, (512, 256));
    h.hover_at(rect.center() - rect.size() * egui::vec2(0.375 * scale[0], 0.25 * scale[1]));
    h.run_steps(2);
    assert!(h.query_by_label(&format!("{name} - 1001")).is_some());
    h.state_mut().ui.uv_tile_info = false;
    h.run_steps(2);
    assert!(h.query_by_label(&format!("{name} - 1001")).is_none());
}

fn compact_tiles() -> Harness<'static, TextureCraftApp> {
    let mut h = tiled_app();
    texturecraft_engine::execute(&mut h.state_mut().session, "textureSet.tile.resolution", &serde_json::json!({"tile": 1002, "resolution": 256})).unwrap();
    h.state_mut().ui.layout = ViewLayout::Split;
    h.run_steps(SETTLE_FRAMES);
    let rect = h.ctx.read_response(texturecraft_ui_egui::viewport::view_2d_id()).unwrap().rect;
    let scale = texturecraft_render::uv_view_scale(rect.aspect_ratio(), 1.0, (512, 256));

    // Fit two 60-point blocks, too small for the size suffix in the number box
    h.state_mut().ui.uv_zoom = 120.0 / (rect.width() * scale[0]);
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
    let before = h.state().ui.uv_pan;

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

    assert_ne!(h.state().ui.uv_pan, before, "the number leaves the view's drag alone");
    h.state_mut().ui.uv_tile_info = false;
    h.run_steps(SETTLE_FRAMES);
    assert!(h.query_by_role_and_label(Role::Label, label).is_none());
}

#[test]
fn compact_tile_hover_keeps_the_resolution_visible_after_a_long_name() {
    let mut h = compact_tiles();
    let rect = h.ctx.read_response(texturecraft_ui_egui::viewport::view_2d_id()).unwrap().rect;
    for name in ["Material ".repeat((rect.width() / 35.0) as usize), "X".repeat(1024)] {
        h.state_mut().session.doc.project.texture_sets[0].name = name.clone();
        h.hover_at(rect.center() + egui::vec2(30.0, 0.0));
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
    assert!(plain.query_by_label(BUTTON).is_none(), "no UV tiles, no button");

    let mut harness = tiled_app();
    assert!(harness.state().ui.uv_tile_info, "numbers and label on to start with");
    harness.get_by_label(BUTTON).click();
    harness.run_steps(SETTLE_FRAMES);
    assert!(!harness.state().ui.uv_tile_info, "hidden after the click");
    harness.get_by_label(BUTTON).click();
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.state().ui.uv_tile_info, "shown again");
}

#[test]
fn the_tile_info_button_sits_left_of_the_view_mode_picker_and_has_no_tooltip() {
    let mut harness = tiled_app();
    let button = harness.get_by_label(BUTTON).rect();
    let combos: Vec<egui::Rect> =
        harness.get_all_by_role(Role::ComboBox).map(|node| node.rect()).filter(|rect| (rect.center().y - button.center().y).abs() < 6.0).collect();
    assert_eq!(combos.len(), 2, "the camera and the view mode picker share the row");
    let (camera, picker) =
        (combos.iter().min_by(|a, b| a.left().total_cmp(&b.left())).unwrap(), combos.iter().max_by(|a, b| a.left().total_cmp(&b.left())).unwrap());
    assert!(camera.right() <= button.left() + 0.5, "right of the camera picker: {camera:?} {button:?}");
    assert!(button.right() <= picker.left() + 0.5, "left of the view mode: {button:?} {picker:?}");
    assert!((button.center().y - picker.center().y).abs() < 4.0, "on the picker's row");

    harness.hover_at(button.center());
    harness.run_steps(8);
    assert!(harness.query_by_role(Role::Tooltip).is_none(), "no tooltip");

    // The same wait over a button that has a tooltip shows one, so the check above can fail
    let view = harness.state().viewport_rect;
    let pan =
        texturecraft_ui_egui::nav_buttons::button_rect(view, texturecraft_ui_egui::nav_buttons::NavView::Uv, texturecraft_ui_egui::nav_buttons::NavButton::Pan)
            .unwrap();
    harness.hover_at(pan.center());
    harness.run_steps(8);
    assert!(harness.query_by_role(Role::Tooltip).is_some(), "a tooltip shows for the pan button");
}

/// The app with Display Settings open from the rail
fn display_settings_app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(4);
    harness
        .get_all_by_role(Role::Button)
        .find(|b| b.accesskit_node().label().is_some_and(|l| l == "Display Settings" || l.starts_with("Display Settings (")))
        .unwrap()
        .click();
    harness.run_steps(SETTLE_FRAMES);
    harness
}

#[test]
fn display_settings_have_one_mesh_wireframe_switch_for_both_views() {
    let mut harness = display_settings_app();
    assert!(
        harness.query_by_label("Show wireframe in the 3D view").is_none() && harness.query_by_label("Show UV wireframe in the 2D view").is_none(),
        "the two checkboxes are gone"
    );

    harness.get_by_label("Show mesh wireframe").scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
    assert!(!harness.state().ui.mesh_wireframe, "off by default");
    harness.get_by_label("Show mesh wireframe").click();
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.state().ui.mesh_wireframe);
    harness.get_by_label("Show mesh wireframe").click();
    harness.run_steps(SETTLE_FRAMES);
    assert!(!harness.state().ui.mesh_wireframe);
}

#[test]
fn the_wireframe_opacity_slider_starts_at_40_and_the_color_is_greyed() {
    let mut harness = display_settings_app();
    harness.get_by_label("Wireframe opacity").scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
    assert_eq!(harness.state().ui.wireframe_opacity, 40.0);
    assert!(harness.query_by_label("Wireframe opacity").is_some() && harness.query_by_label("Wireframe color").is_some());

    // A function TextureCraft lacks says so on hover
    let color = harness.get_by_label("Wireframe color").rect();
    harness.hover_at(color.center());
    harness.run_steps(8);
    assert!(harness.query_by_label("Not available yet").is_some(), "the hint of a control without a function");
}
