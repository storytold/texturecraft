//! Polygon fill in the views: a click fills one target and a box drag fills what the box selects, each as one undo step

use egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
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
    // The first column of the plane must be inside the scene canvas regardless of the split view's aspect.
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
    let screen = view.min + canvas;
    assert!(view.contains(screen), "quad point ({x}, {z}) projects to {screen:?} outside {view:?}");
    let scene = harness.ctx.read_response(texturecraft_ui_egui::viewport::view_3d_id()).unwrap();
    assert!(scene.interact_rect.contains(screen), "quad point ({x}, {z}) is clipped from the scene widget");
    let local = texturecraft_engine::geom::glam::Vec2::new(canvas.x, canvas.y);
    assert!(app.session.pick(local, size).is_some(), "quad point ({x}, {z}) misses the mesh");
    screen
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

#[test]
fn a_partial_loop_announces_the_number_of_polygons_during_the_drag() {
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
    let count = harness.get_by_role_and_label(egui::Role::Label, "3 polygons");
    assert_eq!(count.accesskit_node().live(), egui::accesskit::Live::Polite);
    assert_eq!(history(&harness).len(), before);

    harness.event(Event::PointerButton { pos: end, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(1);
    assert_eq!(history(&harness).len(), before + 1);
    assert!(harness.query_by_label("3 polygons").is_none());
}

fn open_toolbar_fill_picker(harness: &mut Harness<'_, TextureCraftApp>) {
    let swatch = harness.query_all_by_role_and_label(egui::Role::Button, "Fill color").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap();
    swatch.click();
    harness.run_steps(3);
    assert!(egui::Popup::is_any_open(&harness.ctx), "the toolbar's color popup opened");
    harness.get_by_label("Copy RGB values");
}

#[test]
fn a_toolbar_srgb_color_is_painted_as_linear_base_color() {
    use texturecraft_engine::geom::glam::Vec2;
    use texturecraft_engine::texel::from_u16;

    let mut harness = quad_loop_app();
    open_toolbar_fill_picker(&mut harness);

    let copy = harness.get_by_label("Copy RGB values").rect();
    let mut fields: Vec<_> = harness
        .get_all_by_role(egui::Role::SpinButton)
        .filter(|field| copy.y_range().contains(field.rect().center().y) && field.rect().right() < copy.left())
        .collect();
    fields.sort_by(|a, b| b.rect().right().total_cmp(&a.rect().right()));
    assert!(fields.len() >= 3, "the picker has three RGB fields");
    for (field, byte) in fields.into_iter().take(3).zip([192.0, 128.0, 64.0]) {
        field.set_value_accesskit(byte);
    }
    harness.run_steps(2);

    // sRGB bytes 64, 128 and 192 decoded independently with the standard transfer function.
    let expected = [0.051_269_46, 0.215_860_5, 0.527_115_1];
    let selected = harness.state().session.tool.values[&Channel::BaseColor];
    for (value, expected) in selected.into_iter().zip(expected) {
        assert!((value - expected).abs() < 1e-5, "picker stored {selected:?}");
    }

    let before = history(&harness).len();
    let point = quad_point(&harness, 0.45, 0.75);
    click(&mut harness, point);
    assert_eq!(history(&harness).len(), before, "closing the picker does not paint");
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    let swatch = harness.query_all_by_role_and_label(egui::Role::Button, "Fill color").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap();
    assert_eq!(swatch.accesskit_node().value().as_deref(), Some("4080C0"));
    click(&mut harness, point);
    assert_eq!(history(&harness).len(), before + 1);

    let app = harness.state();
    let session = &app.session;
    let local = point - app.viewport_rect.min;
    let hit = session.pick(Vec2::new(local.x, local.y), session.viewport).unwrap();
    let image = session.doc.pixels.layer(session.selected_layer().unwrap(), Channel::BaseColor).unwrap();
    let x = (hit.uv.x * image.width() as f32) as u32;
    let y = (hit.uv.y * image.height() as f32) as u32;
    let [r, g, b, alpha] = image.get(x, y);
    assert_eq!(alpha, u16::MAX);
    for (value, expected) in [r, g, b].map(from_u16).into_iter().zip(expected) {
        assert!((value - expected).abs() < 1e-4, "painted sample at ({x}, {y}) was {r}, {g}, {b}");
    }
}

#[test]
fn dismissing_the_toolbar_fill_picker_leaves_the_mesh_alone() {
    let mut harness = quad_loop_app();
    open_toolbar_fill_picker(&mut harness);
    let before = history(&harness).len();
    let point = quad_point(&harness, 0.45, 0.75);
    harness.hover_at(point);
    harness.run_steps(1);

    for pressed in [true, false] {
        harness.event(Event::PointerButton { pos: point, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        harness.run_steps(1);
        assert_eq!(history(&harness).len(), before, "the dismissing pointer gesture does not paint");
        assert_eq!(painted_tiles(&harness), 0);
    }
    assert!(!egui::Popup::is_any_open(&harness.ctx));

    // A distinct press on the very next frame can paint.
    for pressed in [true, false] {
        harness.event(Event::PointerButton { pos: point, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        harness.run_steps(1);
    }
    assert_eq!(history(&harness).len(), before + 1);
    assert!(painted_tiles(&harness) > 0);
}

#[test]
fn interrupting_a_loop_never_reuses_the_press_for_a_rectangle() {
    let mut harness = quad_loop_app();
    harness.state_mut().session.tool.polygon_fill.selection = FillSelection::PartialLoop;
    let start = quad_point(&harness, -0.92, -0.7);
    let end = quad_point(&harness, 0.06, -0.7);
    let other = quad_point(&harness, 0.65, 0.65);
    let before = history(&harness).len();

    harness.hover_at(start);
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(1);
    harness.hover_at(end);
    harness.run_steps(2);
    assert!(harness.query_by_label("3 polygons").is_some());

    harness.state_mut().session.tool.tool = Tool::Paint;
    harness.run_steps(1);
    assert_eq!(history(&harness).len(), before + 1, "the interrupted loop commits once");
    assert!(harness.query_by_label("3 polygons").is_none());
    harness.state_mut().session.tool.polygon_fill.selection = FillSelection::Rectangle;
    harness.state_mut().session.tool.tool = Tool::PolygonFill;
    harness.hover_at(other);
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: other, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(1);
    assert_eq!(history(&harness).len(), before + 1, "resuming tool input does not start a box from the interrupted press");
}

#[test]
fn an_alt_navigation_press_never_becomes_a_polygon_fill() {
    for shape in [FillSelection::Rectangle, FillSelection::WholeLoop, FillSelection::PartialLoop] {
        let mut harness = quad_loop_app();
        harness.state_mut().session.tool.polygon_fill.selection = shape;
        let start = quad_point(&harness, -0.7, -0.7);
        let camera = harness.state().session.camera;
        let before = history(&harness).len();

        harness.event(Event::ModifiersChanged(Modifiers::ALT));
        harness.hover_at(start);
        harness.run_steps(1);
        // A popup at press time leaves the gesture to the viewport's modifier fallback.
        let popup = egui::Id::unique("navigation_press_while_popup_open");
        egui::Popup::open_id(&harness.ctx, popup);
        harness.event(Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::ALT });
        harness.run_steps(1);
        egui::Popup::close_id(&harness.ctx, popup);
        harness.hover_at(start + vec2(16.0, 2.0));
        harness.run_steps(2);
        assert_ne!(harness.state().session.camera, camera, "the Alt drag navigates");

        harness.event(Event::ModifiersChanged(Modifiers::NONE));
        let end = quad_point(&harness, 0.06, -0.6);
        harness.hover_at(end);
        harness.run_steps(2);
        harness.event(Event::PointerButton { pos: end, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        harness.run_steps(2);
        assert_eq!(painted_tiles(&harness), 0, "{shape:?}");
        assert_eq!(history(&harness).len(), before, "{shape:?}");

        harness.state_mut().session.tool.polygon_fill.selection = FillSelection::Rectangle;
        let point = quad_point(&harness, 0.45, 0.75);
        click(&mut harness, point);
        assert_eq!(history(&harness).len(), before + 1, "a fresh press fills after {shape:?}");
    }
}

#[test]
fn losing_window_focus_finishes_a_fill_and_blocks_the_old_press() {
    for (shape, uv_view) in
        [(FillSelection::Rectangle, false), (FillSelection::PartialLoop, false), (FillSelection::WholeLoop, false), (FillSelection::Rectangle, true)]
    {
        let mut harness = quad_loop_app();
        harness.state_mut().session.tool.polygon_fill.selection = shape;
        let (start, end, other) = if uv_view {
            harness.state_mut().ui.layout = texturecraft_ui_egui::state::ViewLayout::Only2D;
            harness.run_steps(4);
            let view = harness.ctx.read_response(texturecraft_ui_egui::viewport::view_2d_id()).unwrap().interact_rect;
            let center = view.center();
            let radius = view.width().min(view.height()) * 0.2;
            (center - vec2(radius, radius), center - vec2(radius * 0.2, radius * 0.2), center + vec2(radius, radius))
        } else {
            let end = if shape == FillSelection::Rectangle { quad_point(&harness, 0.06, -0.08) } else { quad_point(&harness, 0.06, -0.7) };
            (quad_point(&harness, -0.92, -0.7), end, quad_point(&harness, 0.65, 0.65))
        };
        let paint = |harness: &Harness<'_, TextureCraftApp>| {
            let session = &harness.state().session;
            session.doc.pixels.layer(session.selected_layer().unwrap(), Channel::BaseColor).cloned().unwrap()
        };
        let steps = history(&harness).len();

        harness.hover_at(start);
        harness.run_steps(1);
        harness.event(Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        harness.run_steps(1);
        harness.hover_at(end);
        harness.run_steps(2);
        assert_eq!(history(&harness).len(), steps, "{shape:?}");
        let preview = paint(&harness);

        harness.event(Event::WindowFocused(false));
        harness.run_steps(1);
        assert_eq!(history(&harness).len(), steps + 1, "{shape:?}");
        assert_eq!(paint(&harness), preview);

        harness.event(Event::WindowFocused(true));
        harness.hover_at(other);
        harness.run_steps(2);
        harness.event(Event::PointerButton { pos: other, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        harness.run_steps(1);
        assert_eq!(history(&harness).len(), steps + 1, "stale {shape:?} press");
        assert_eq!(paint(&harness), preview);

        harness.state_mut().session.tool.polygon_fill.selection = FillSelection::Rectangle;
        click(&mut harness, other);
        assert_eq!(history(&harness).len(), steps + 2, "a new press can fill after {shape:?}");
    }
}

#[test]
fn shift_at_press_applies_only_to_one_fill_even_when_released_before_the_pointer() {
    let mut harness = quad_loop_app();
    let start = quad_point(&harness, -0.92, -0.7);
    let before = history(&harness).len();

    harness.hover_at(start);
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::SHIFT });
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(2);

    assert_eq!(history(&harness).len(), before + 1);
    assert_eq!(harness.state().session.tool.polygon_fill.selection, FillSelection::Rectangle);
    let target = harness.state().session.selected_layer().unwrap();
    let painted = |h: &Harness<'_, TextureCraftApp>, eighths| {
        h.state()
            .session
            .doc
            .pixels
            .layer(target, Channel::BaseColor)
            .is_some_and(|pixels| pixels.get(pixels.width() * eighths / 8, pixels.height() / 8)[3] > 0)
    };
    assert!(painted(&harness, 7), "the far end of the quad row was part of the temporary loop");
    harness.state_mut().session.undo().unwrap();
    click(&mut harness, start);
    assert_eq!(history(&harness).len(), before + 1);
    assert!(painted(&harness, 1), "the next plain click fills the polygon under the pointer");
    assert!(!painted(&harness, 7), "the next plain click is back to one polygon");
}

#[test]
fn the_top_bar_eyedropper_samples_the_selected_mask_without_painting() {
    let mut harness = quad_loop_app();
    harness.state_mut().run("mask.add.white", json!({}));
    harness.state_mut().run("tool.material", json!({"target": "polygonFill", "maskValue": 0.25}));
    harness.run_steps(3);
    assert!(harness.query_all_by_label("Fill gray").next().is_some());
    let picker = harness.get_all_by_label("Pick fill gray").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap();
    picker.click();
    harness.run_steps(2);
    assert!(harness.state().picking_color.is_some());
    let before = history(&harness).len();

    let point = quad_point(&harness, -0.25, -0.25);
    click(&mut harness, point);
    assert!(harness.state().session.tool.polygon_fill.mask_value > 0.95);
    assert!(harness.state().picking_color.is_none());
    assert_eq!(history(&harness).len(), before, "a pick does not make a paint action");

    let shared = harness.state().session.tool.mask_value;
    let ctx = harness.ctx.clone();
    texturecraft_ui_egui::menus::invoke(harness.state_mut(), &ctx, "tool.swapMaskValue");
    assert!(harness.state().session.tool.polygon_fill.mask_value < 0.05, "the menu inverts the picked gray");
    assert_eq!(harness.state().session.tool.mask_value, shared);
    assert_eq!(history(&harness).len(), before, "the inversion changes only the tool");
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
#[ignore = "requires an offscreen GPU adapter and TC_UI_SNAPSHOTS"]
fn polygon_fill_snapshots() {
    let Some(directory) = std::env::var_os("TC_UI_SNAPSHOTS").map(std::path::PathBuf::from) else { return };

    std::fs::create_dir_all(&directory).unwrap();
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(vec2(1600.0, 960.0))
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|context| TextureCraftApp::new(context, session));
    let adapter = harness.state().render_state.as_ref().unwrap().adapter.get_info();
    eprintln!("Offscreen adapter: {} ({:?}), driver {} {}", adapter.name, adapter.backend, adapter.driver, adapter.driver_info);
    harness.state_mut().session.tool.tool = Tool::PolygonFill;
    harness.run_steps(6);
    harness.render().unwrap().save(directory.join("polygon-fill-properties.png")).unwrap();

    let center = harness.state().viewport_rect.center();
    let origin = center - vec2(85.0, 70.0);
    let opposite = center + vec2(85.0, 70.0);
    harness.hover_at(origin);
    harness.event(Event::PointerButton { pos: origin, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(1);
    harness.hover_at(opposite);
    harness.run_steps(6);
    harness.render().unwrap().save(directory.join("polygon-fill-drag-3d.png")).unwrap();
    harness.event(Event::PointerButton { pos: opposite, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(6);
    harness.render().unwrap().save(directory.join("polygon-fill-complete-3d.png")).unwrap();

    texturecraft_engine::execute(&mut harness.state_mut().session, "mask.add.black", &serde_json::Value::Null).unwrap();
    let view = harness.state().viewport_rect;
    let center = pos2(view.right() + view.width() * 0.5, view.center().y);
    drag(&mut harness, center - vec2(80.0, 20.0), center + vec2(80.0, 20.0));
    harness.run_steps(6);
    harness.render().unwrap().save(directory.join("polygon-fill-mask-2d.png")).unwrap();
}
