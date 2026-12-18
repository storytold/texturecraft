//! Polygon fill in the views: a click fills one target and a box drag fills what the box selects, each as one undo step

use egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_engine::core::Channel;
use texturecraft_engine::geom::glam::Vec3;
use texturecraft_engine::{FillSelection, Session, Tool};
use texturecraft_ui_egui::TextureCraftApp;

/// The sample project in the default split layout at 1600 x 960 with the polygon fill tool
fn polygon_fill_app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().session.tool.tool = Tool::PolygonFill;
    harness.run_steps(4);
    harness
}

/// A grid of quads in the 3D-only view, used to exercise Polygon Fill's loop selections.
fn quad_loop_app() -> Harness<'static, TextureCraftApp> {
    let mesh = texturecraft_engine::geom::primitives::plane(2.0, 4);
    let mut session = Session::new_project("Quad loops", mesh, "test", None, 128).unwrap();
    session.camera.set_angles(0.0, 1.55);
    session.camera.ortho = true;
    session.tool.tool = Tool::PolygonFill;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.layout = texturecraft_ui_egui::state::ViewLayout::Only3D;
    harness.run_steps(4);
    harness
}

fn quad_point(harness: &Harness<'_, TextureCraftApp>, x: f32, z: f32) -> Pos2 {
    let app = harness.state();
    let view = app.viewport_rect;
    let size = app.session.viewport;
    let point = app.session.camera.view_proj(size.x / size.y).project_point3(Vec3::new(x, 0.0, z));
    let canvas = egui::vec2((point.x + 1.0) * 0.5 * size.x, (1.0 - point.y) * 0.5 * size.y);
    view.min + canvas
}

/// Drag the primary button from `from` to `to` in a few moves
fn drag(harness: &mut Harness<'_, TextureCraftApp>, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(2);

    for step in 1..=4 {
        harness.hover_at(from + (to - from) * (step as f32 / 4.0));
        harness.run_steps(1);
    }

    // Only the release frame runs, so the release itself must finish the drag
    harness.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(1);
}

/// Press and release the primary button at `at`
fn click(harness: &mut Harness<'_, TextureCraftApp>, at: Pos2) {
    harness.hover_at(at);
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(3);
}

/// Allocated tiles in the selected layer's base color
fn painted_tiles(harness: &Harness<'_, TextureCraftApp>) -> usize {
    let session = &harness.state().session;
    let layer = session.selected_layer().expect("a selected layer");
    session.doc.pixels.layer(layer, Channel::BaseColor).map_or(0, |image| image.allocated_count())
}

/// The undo steps recorded so far
fn history(harness: &Harness<'_, TextureCraftApp>) -> Vec<String> {
    harness.state().session.history_labels()
}

#[test]
fn a_box_drag_in_the_3d_view_is_one_fill_over_more_than_a_click() {
    let mut clicked = polygon_fill_app();
    let center = clicked.state().viewport_rect.center();
    let before = history(&clicked).len();
    click(&mut clicked, center);

    assert_eq!(history(&clicked).len(), before + 1, "a click fills one triangle");

    let mut boxed = polygon_fill_app();
    drag(&mut boxed, center - vec2(120.0, 120.0), center + vec2(120.0, 120.0));

    assert_eq!(history(&boxed).len(), before + 1);
    assert_eq!(history(&boxed).last().map(String::as_str), Some("Polygon fill"));
    assert!(
        painted_tiles(&boxed) > painted_tiles(&clicked),
        "the box fills every triangle in it: {} tiles vs {}",
        painted_tiles(&boxed),
        painted_tiles(&clicked)
    );
}

#[test]
fn a_box_drag_in_the_2d_view_is_one_fill() {
    let mut harness = polygon_fill_app();
    let view_3d = harness.state().viewport_rect;
    let center = pos2(view_3d.right() + view_3d.width() * 0.5, view_3d.center().y);
    let before = history(&harness).len();

    drag(&mut harness, center - vec2(80.0, 20.0), center + vec2(80.0, 20.0));

    assert_eq!(history(&harness).len(), before + 1);
    assert_eq!(history(&harness).last().map(String::as_str), Some("Polygon fill"));
}

#[test]
fn a_new_press_after_release_does_not_resume_the_previous_box() {
    let mut harness = polygon_fill_app();
    let center = harness.state().viewport_rect.center();
    drag(&mut harness, center - vec2(40.0, 40.0), center + vec2(40.0, 40.0));
    let history_after_drag = history(&harness);
    let tiles_after_drag = painted_tiles(&harness);

    // Start the next gesture on the frame immediately after release
    let point = center - vec2(80.0, 80.0);
    harness
        .input_mut()
        .events
        .extend([Event::PointerMoved(point), Event::PointerButton { pos: point, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
    harness.run_steps(1);

    assert_eq!(painted_tiles(&harness), tiles_after_drag, "a press alone must not refill the old rectangle");

    harness.event(Event::PointerButton { pos: point, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(1);

    assert_eq!(history(&harness).len(), history_after_drag.len() + 1, "only the new click records a step");
}

#[test]
fn the_symmetry_toggle_is_offered_for_polygon_fill_and_a_symmetric_click_is_one_step() {
    use egui_kittest::kittest::Queryable;

    let mut harness = polygon_fill_app();
    harness.get_by_label("Symmetry settings");
    harness.get_by_label("Symmetry").click();
    harness.run_steps(2);

    assert!(harness.state().session.tool.brush.symmetry.any(), "the toggle turns mirroring on for the fill");

    let center = harness.state().viewport_rect.center();
    let before = history(&harness).len();
    click(&mut harness, center);

    assert_eq!(history(&harness).len(), before + 1, "the fill and its mirror copies are one undo step");
    assert_eq!(history(&harness).last().map(String::as_str), Some("Polygon fill"));
}

#[test]
fn polygon_fill_settings_remain_independent_of_the_brush_tool_state() {
    use egui_kittest::kittest::Queryable;

    let mut harness = polygon_fill_app();
    let brush_channels = harness.state().session.tool.enabled.clone();
    let brush_opacity = harness.state().session.tool.brush.opacity;

    let properties_start = harness.state().viewport_rect.right();
    harness
        .query_all_by_label("Mesh fill")
        .find(|node| node.rect().left() > properties_start)
        .unwrap_or_else(|| panic!("the Mesh fill control in Properties"))
        .click();
    harness.run_steps(2);
    assert_eq!(harness.state().session.tool.polygon_fill.mode, texturecraft_engine::FillMode::Mesh);

    harness.get_by_label("Whole polygon loop").click();
    harness.run_steps(2);
    assert_eq!(harness.state().session.tool.polygon_fill.selection, FillSelection::WholeLoop);

    harness.get_by_label("Metal").click();
    harness.run_steps(2);
    assert!(harness.state().session.tool.polygon_fill.enabled.contains(&Channel::Metallic));
    assert_eq!(harness.state().session.tool.enabled, brush_channels);
    assert_eq!(harness.state().session.tool.brush.opacity, brush_opacity);
}

#[test]
fn a_partial_loop_shows_its_count_and_commits_once_on_release() {
    let mut harness = quad_loop_app();
    harness.state_mut().session.tool.polygon_fill.selection = FillSelection::PartialLoop;
    let start = quad_point(&harness, -0.92, -0.7);
    let end = quad_point(&harness, 0.06, -0.7);
    let before = history(&harness).len();

    harness.hover_at(start);
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(1);
    harness.hover_at(end);
    harness.run_steps(2);
    assert_eq!(harness.query_all_by_label("3 polygons").count(), 1);
    assert_eq!(history(&harness).len(), before);

    harness.event(Event::PointerButton { pos: end, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(1);
    assert_eq!(history(&harness).len(), before + 1);
    assert_eq!(harness.query_all_by_label("3 polygons").count(), 0);
}
