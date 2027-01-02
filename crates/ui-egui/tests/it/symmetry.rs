//! Symmetry: the toolbar toggle, the settings popup and the 3D view's manipulator

use egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use serde_json::{Value, json};
use texturecraft_engine::Tool;
use texturecraft_engine::geom::glam::Vec3;
use texturecraft_ui_egui::TextureCraftApp;

/// How far along Y (world units) the test measures the arrow's direction on screen
const AXIS_PROBE: f32 = 0.05;

/// Points from the manipulator's center to grab the arrow (inside its length at the default size) and how far to drag it
const ON_THE_SHAFT: f32 = 40.0;
const DRAG_DISTANCE: f32 = 60.0;

/// Window wide enough that the top bar shows every paint control, Symmetry's included, with Properties at its least width
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1760.0, 960.0);

fn app_harness() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(1024, 256).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_pixels_per_point(1.0)
        .wgpu()
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    // Literal accessibility labels below need stable English across host locales.
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().session.tool.tool = Tool::Paint;
    harness.run_steps(4);
    harness
}

/// Hold a primary-button drag from `from` to `to` without releasing it
fn hold_drag(harness: &mut Harness<'_, TextureCraftApp>, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(2);

    for step in 1..=4 {
        harness.hover_at(from + (to - from) * (step as f32 / 4.0));
        harness.run_steps(1);
    }
}

fn click_at(harness: &mut Harness<'_, TextureCraftApp>, at: Pos2) {
    harness.hover_at(at);
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(1);
    release(harness, at);
}

fn release(harness: &mut Harness<'_, TextureCraftApp>, at: Pos2) {
    harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(2);
}

/// The brush settings as agents read them
fn brush(harness: &mut Harness<'_, TextureCraftApp>) -> Value {
    texturecraft_engine::execute(&mut harness.state_mut().session, "tool.brush", &json!({})).unwrap()
}

/// The number field of the slider field labelled `label`: the field carries its slider's name
fn number_field<'a>(harness: &'a Harness<'_, TextureCraftApp>, label: &'a str) -> egui_kittest::Node<'a> {
    harness.get(by().role(egui::accesskit::Role::SpinButton).label(label))
}

/// The settings button: the open popover carries the same name, so the button is found by its role
fn settings_button<'a>(harness: &'a Harness<'_, TextureCraftApp>) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(egui::accesskit::Role::Button, "Symmetry settings")
}

/// The frame recorded by the popup host for the settings button's anchored layer.
fn settings_popup_rect(harness: &Harness<'_, TextureCraftApp>) -> egui::Rect {
    let opener = settings_button(harness).rect().center();
    let popups = craft::ui::runtime::overlay::open_popups(&harness.ctx);
    let (_, _, rect) =
        popups.iter().find(|(_, anchor, _)| anchor.contains(opener)).unwrap_or_else(|| panic!("Symmetry settings has no popup at {opener:?}: {popups:?}"));
    *rect
}

fn settings_dialog_rect(harness: &Harness<'_, TextureCraftApp>) -> egui::Rect {
    harness.get_by_role_and_label(egui::accesskit::Role::Dialog, "Symmetry settings").rect()
}

/// Type a complete value in the number field beside a uniquely labelled slider
fn set_number(harness: &mut Harness<'_, TextureCraftApp>, label: &str, value: &str) {
    let length = number_field(harness, label).value().unwrap().len();
    number_field(harness, label).focus();
    harness.run_steps(2);
    harness.key_press(egui::Key::End);
    harness.run_steps(1);
    for _ in 0..length {
        harness.key_press(egui::Key::Backspace);
        harness.run_steps(1);
    }
    number_field(harness, label).type_text(value);
    harness.run_steps(1);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
}

/// Where world `point` is in the 3D view
fn on_screen(harness: &Harness<'_, TextureCraftApp>, point: Vec3) -> Pos2 {
    let rect = harness.state().viewport_rect;
    let ndc = harness.state().session.camera.project(point, rect.width() / rect.height()).unwrap();
    egui::pos2(rect.left() + (ndc.x * 0.5 + 0.5) * rect.width(), rect.top() + (0.5 - ndc.y * 0.5) * rect.height())
}

#[test]
fn the_toolbar_popup_and_manipulator_change_the_brush_symmetry() {
    let mut harness = app_harness();
    let revision = harness.state().session.revision;
    let history = harness.state().session.history_labels();

    harness.get_by_label("Symmetry").click();
    harness.run_steps(2);
    assert!(harness.state().session.revision > revision, "the toggle runs the brush command");
    assert_eq!(brush(&mut harness)["symmetry"], json!([true, false, false]), "the toggle mirrors on X");

    settings_button(&harness).click();
    harness.run_steps(2);
    harness.get_by_role_and_label(egui::accesskit::Role::CheckBox, "X").click();
    harness.run_steps(2);
    harness.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Y").click();
    harness.run_steps(2);
    assert_eq!(brush(&mut harness)["symmetry"], json!([false, true, false]), "mirror axes can be toggled independently");

    settings_button(&harness).click();
    harness.state_mut().ui.symmetry.show_manipulator = true;
    harness.run_steps(2);

    // Drag the arrow along Y, starting on its shaft
    let (lo, hi) = harness.state().session.mesh.bounds();
    let origin = (lo + hi) * 0.5;
    let center = on_screen(&harness, origin);
    let along = (on_screen(&harness, origin + Vec3::Y * AXIS_PROBE) - center).normalized();
    let from = center + along * ON_THE_SHAFT;
    let to = from + along * DRAG_DISTANCE;
    let revision = harness.state().session.revision;

    hold_drag(&mut harness, from, to);
    release(&mut harness, to);

    assert!(harness.state().session.revision > revision, "the manipulator runs the brush command");
    assert_eq!(harness.state().session.history_labels(), history, "symmetry settings do not add undo steps");
    let offset = brush(&mut harness)["symmetryOffset"].clone();
    assert!(offset[1].as_f64().unwrap() > 0.05, "the plane moved up: {offset}");
    assert_eq!((offset[0].as_f64(), offset[2].as_f64()), (Some(0.0), Some(0.0)), "only along Y: {offset}");

    harness.get_by_label("Symmetry").click();
    harness.run_steps(2);
    let settings = brush(&mut harness);
    assert_eq!(settings["symmetryOn"], json!(false), "the toggle turns it off");
    assert_eq!(settings["symmetry"], json!([false, true, false]), "and keeps the settings");
}

#[test]
fn radial_axis_edits_preserve_combined_symmetry() {
    let mut harness = app_harness();
    harness
        .state_mut()
        .run("tool.brush", json!({"symmetryX": true, "symmetryZ": true, "symmetryRadial": 5, "symmetryAxis": "y", "symmetryAngleSpan": 215}))
        .unwrap();
    settings_button(&harness).click();
    harness.run_steps(2);
    let revision = harness.state().session.revision;
    let history = harness.state().session.history_labels();

    harness.get_by_role_and_label(egui::accesskit::Role::RadioButton, "Z").click();
    harness.run_steps(2);

    let settings = brush(&mut harness);
    assert_eq!(settings["symmetry"], json!([true, false, true]), "editing radial symmetry must preserve every mirror axis");
    assert_eq!(settings["radialSymmetry"], json!({"copies": 5, "axis": "z"}));
    assert_eq!(settings["symmetryAngleSpan"], json!(215.0));
    assert!(harness.state().session.revision > revision, "the edit runs the brush command");
    assert_eq!(harness.state().session.history_labels(), history);
}

#[test]
fn the_symmetry_popup_keeps_its_visible_labels_and_large_radial_preview() {
    use egui::accesskit::Role;

    let mut harness = app_harness();
    harness.state_mut().run("tool.brush", json!({"symmetryX": true, "symmetryRadial": 6})).unwrap();
    harness.run_steps(2);
    let adjacent_pickers = |harness: &Harness<'_, TextureCraftApp>| harness.query_all_by_role_and_label(Role::Button, "Pick color").count();
    let before = adjacent_pickers(&harness);
    settings_button(&harness).click();
    harness.run_steps(2);

    let axis = harness.get_by_role_and_label(egui::accesskit::Role::Label, "Axis").rect();
    let first_radio = harness.get_by_role_and_label(egui::accesskit::Role::RadioButton, "X").rect();
    assert!(axis.right() <= first_radio.left() && first_radio.y_range().contains(axis.center().y), "Axis shares the radio buttons' row");

    let label = harness.get_by_role_and_label(egui::accesskit::Role::Label, "Symmetry color display");
    assert!(label.rect().is_positive(), "the color name is visible beside its swatch");
    let swatch = harness.get_by_role_and_label(egui::accesskit::Role::ColorWell, "Symmetry color display");
    assert!(swatch.rect().width() <= 48.0, "the color swatch keeps its compact 48-point size: {:?}", swatch.rect());
    assert_eq!(adjacent_pickers(&harness), before, "the compact swatch has no adjacent screen-pick button");
    let preview = harness.get_by_label("Radial copies");
    assert!(preview.rect().width() >= 90.0, "the radial preview retains its 96-point target size: {:?}", preview.rect());

    swatch.click();
    harness.run_steps(3);
    assert!(harness.query_by_role_and_label(Role::Button, "Sample color from the screen").is_some(), "the opened picker retains its screen-pick button");
}

#[test]
fn symmetry_center_buttons_are_disabled_for_inactive_axes() {
    let mut harness = app_harness();
    harness.state_mut().run("tool.brush", json!({"symmetryX": true})).unwrap();
    settings_button(&harness).click();
    harness.run_steps(2);

    assert!(!harness.get_by_role_and_label(egui::accesskit::Role::Button, "Center X").accesskit_node().is_disabled());
    for axis in ["Y", "Z"] {
        assert!(
            harness.get_by_role_and_label(egui::accesskit::Role::Button, &format!("Center {axis}")).accesskit_node().is_disabled(),
            "an inactive axis cannot be centered",
        );
    }
}

#[test]
fn the_popup_creates_and_edits_mirror_and_radial_copies_independently() {
    let mut harness = app_harness();
    harness.state_mut().run("tool.brush", json!({"symmetryOn": false})).unwrap();
    settings_button(&harness).click();
    harness.run_steps(2);
    let mirror = settings_popup_rect(&harness);
    let mirror_dialog = settings_dialog_rect(&harness);
    let history = harness.state().session.history_labels();

    for axis in ["X", "Z"] {
        harness.get_by_role_and_label(egui::accesskit::Role::CheckBox, axis).click();
        harness.run_steps(2);
    }
    harness.get_by_label("Radial symmetry").click();
    harness.run_steps(2);
    let radial = settings_popup_rect(&harness);
    let radial_dialog = settings_dialog_rect(&harness);
    assert!((mirror.width() - 340.0).abs() <= 2.0, "mirror mode keeps the reference popup width: {mirror:?}");
    assert!((radial.width() - mirror.width()).abs() <= 1.0, "radial controls do not grow the popup: {mirror:?} to {radial:?}");
    assert!((mirror_dialog.width() - mirror.width()).abs() <= 2.0, "the visible Mirror dialog fills its frame: {mirror_dialog:?} in {mirror:?}");
    assert!((radial_dialog.width() - radial.width()).abs() <= 2.0, "the visible Radial dialog fills its frame: {radial_dialog:?} in {radial:?}");
    let preview = harness.get_by_label("Radial copies").rect();
    assert!(preview.width() >= 90.0 && radial.contains_rect(preview), "the radial preview stays full size inside {radial:?}: {preview:?}");

    let settings = brush(&mut harness);
    assert_eq!(settings["symmetry"], json!([true, false, true]));
    assert_eq!(settings["radialSymmetry"], json!({"copies": 6, "axis": "y"}));
    assert_eq!(settings["symmetryOn"], json!(false), "editing settings preserves the master toggle");
    assert!(harness.query_by_label("Show plane").is_some());
    assert!(harness.query_by_label("Show axis").is_some());

    set_number(&mut harness, "Count", "9");
    set_number(&mut harness, "Angle span", "180");

    let settings = brush(&mut harness);
    assert_eq!(settings["symmetry"], json!([true, false, true]), "radial edits keep both mirror axes");
    assert_eq!(settings["radialSymmetry"], json!({"copies": 9, "axis": "y"}));
    assert_eq!(settings["symmetryAngleSpan"], json!(180.0));

    for axis in ["X", "Y", "Z"] {
        harness.get_by_role_and_label(egui::accesskit::Role::CheckBox, axis).click();
        harness.run_steps(2);
    }

    let settings = brush(&mut harness);
    assert_eq!(settings["symmetry"], json!([false, true, false]));
    assert_eq!(settings["radialSymmetry"], json!({"copies": 9, "axis": "y"}), "mirror edits keep the radial settings");
    assert_eq!(settings["symmetryAngleSpan"], json!(180.0));

    harness.get_by_label("Symmetry").click();
    harness.run_steps(2);
    let combined = harness.state().session.tool.brush.symmetry;
    assert!(combined.enabled);
    assert_eq!(combined.transforms().len(), 18, "the engine receives both symmetry settings");
    harness.get_by_label("Symmetry").click();
    harness.run_steps(2);
    assert_eq!(harness.state().session.tool.brush.symmetry, texturecraft_engine::paint::Symmetry { enabled: false, ..combined });

    settings_button(&harness).click();
    harness.run_steps(2);
    harness.get_by_label("Radial symmetry").click();
    harness.run_steps(2);

    let mirror_again = settings_dialog_rect(&harness);
    assert!((mirror_again.width() - mirror_dialog.width()).abs() <= 1.0, "closing radial settings keeps the visible Mirror width: {mirror_again:?}");

    let settings = brush(&mut harness);
    assert_eq!(settings["symmetry"], json!([false, true, false]), "disabling radial symmetry keeps the mirror");
    assert_eq!(settings["radialSymmetry"], json!({"copies": 0, "axis": "y"}));
    assert_eq!(harness.state().session.history_labels(), history);
}

#[test]
fn clicking_a_symmetry_handle_does_not_paint() {
    let mut harness = app_harness();
    harness.state_mut().run("tool.brush", json!({"symmetryY": true})).unwrap();
    harness.state_mut().ui.symmetry.show_manipulator = true;
    harness.run_steps(2);
    let (lo, hi) = harness.state().session.mesh.bounds();
    let center = on_screen(&harness, (lo + hi) * 0.5);
    let history = harness.state().session.history_labels();

    click_at(&mut harness, center);

    assert_eq!(harness.state().session.history_labels(), history, "clicking a handle must not add a paint dab");
    assert!(!harness.state().session.stroke_active());
}

#[test]
fn a_paint_stroke_can_cross_and_end_on_a_symmetry_handle() {
    let mut harness = app_harness();
    harness.state_mut().run("tool.brush", json!({"symmetryY": true})).unwrap();
    harness.state_mut().ui.symmetry.show_manipulator = true;
    harness.run_steps(2);
    let (lo, hi) = harness.state().session.mesh.bounds();
    let center = on_screen(&harness, (lo + hi) * 0.5);
    let from = center + egui::vec2(80.0, 0.0);
    let history = harness.state().session.history_labels().len();

    hold_drag(&mut harness, from, center);
    release(&mut harness, center);

    assert!(!harness.state().session.stroke_active(), "releasing over the handle must finish painting");
    assert_eq!(harness.state().session.history_labels().len(), history + 1);
    assert_eq!(harness.state().session.tool.brush.symmetry.offset, [0.0; 3]);
}

#[test]
fn ctrl_drag_on_a_symmetry_handle_only_adjusts_the_brush() {
    let mut harness = app_harness();
    harness.state_mut().run("tool.brush", json!({"symmetryY": true})).unwrap();
    harness.state_mut().ui.symmetry.show_manipulator = true;
    harness.run_steps(2);
    let (lo, hi) = harness.state().session.mesh.bounds();
    let from = on_screen(&harness, (lo + hi) * 0.5);
    let to = from + egui::vec2(-60.0, -40.0);
    let before = harness.state().session.tool.brush.clone();
    let history = harness.state().session.history_labels();

    harness.event(Event::ModifiersChanged(Modifiers::COMMAND));
    harness.hover_at(from);
    harness.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::COMMAND });
    harness.run_steps(2);
    for step in 1..=4 {
        harness.hover_at(from + (to - from) * (step as f32 / 4.0));
        harness.run_steps(1);
    }
    harness.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::COMMAND });
    harness.event(Event::ModifiersChanged(Modifiers::NONE));
    harness.run_steps(2);

    let after = &harness.state().session.tool.brush;
    assert!(after.flow < before.flow);
    assert_ne!(after.angle, before.angle);
    assert_eq!(after.symmetry, before.symmetry, "adjusting the brush must not also move symmetry");
    assert_eq!(harness.state().session.history_labels(), history);
}

/// A point in the 3D view that lies on the model, with the surface point there (the pointer is not at the mesh's center so the picked offset is non-trivial)
fn point_on_model(harness: &Harness<'_, TextureCraftApp>) -> (Pos2, Vec3) {
    let rect = harness.state().viewport_rect;
    let viewport = harness.state().session.viewport;
    let center = rect.center();
    for step in 0..40 {
        let at = center + egui::vec2(step as f32 * 7.0 - 100.0, step as f32 * 3.0 - 40.0);
        let local = texturecraft_engine::geom::glam::Vec2::new(at.x - rect.left(), at.y - rect.top());
        if let Some(hit) = harness.state().session.pick(local, viewport) {
            return (at, hit.pos);
        }
    }
    panic!("no model under the view");
}

fn model_center(harness: &Harness<'_, TextureCraftApp>) -> Vec3 {
    let (lo, hi) = harness.state().session.mesh.bounds();
    (lo + hi) * 0.5
}

#[test]
fn pick_point_puts_the_planes_through_the_clicked_point_without_painting() {
    let mut harness = app_harness();
    harness.state_mut().run("tool.brush", json!({"symmetryX": true, "symmetryY": true})).unwrap();
    settings_button(&harness).click();
    harness.run_steps(2);
    let history = harness.state().session.history_labels();
    harness.get_by_label("Pick point").click();
    harness.run_steps(2);
    assert!(harness.state().picking_symmetry_plane);

    let (at, hit) = point_on_model(&harness);
    let before = harness.state().session.tool.brush.symmetry.offset;
    hold_drag(&mut harness, at, at + egui::vec2(DRAG_DISTANCE, 0.0));
    assert!(harness.state().picking_symmetry_plane, "dragging leaves Pick point armed");
    assert_eq!(harness.state().session.tool.brush.symmetry.offset, before, "holding the drag does not place either plane");
    assert!(!harness.state().session.stroke_active(), "the held drag does not start painting");

    harness.hover_at(at);
    harness.run_steps(2);
    release(&mut harness, at);
    assert!(harness.state().picking_symmetry_plane, "returning to the press position does not turn a drag into a click");
    assert_eq!(harness.state().session.tool.brush.symmetry.offset, before, "releasing the drag does not place either plane");
    assert_eq!(harness.state().session.history_labels(), history, "the drag paints nothing");

    click_at(&mut harness, at);

    let center = model_center(&harness);
    let offset = harness.state().session.tool.brush.symmetry.offset;
    assert_eq!(offset[0], hit.x - center.x, "the X plane passes through the clicked point");
    assert_eq!(offset[1], hit.y - center.y, "the Y plane passes through the clicked point");
    assert_eq!(offset[2], 0.0, "Z has no plane, so it stays");
    assert!(!harness.state().picking_symmetry_plane, "one click ends picking");
    assert_eq!(harness.state().session.history_labels(), history, "the click paints nothing");
    assert!(!harness.state().session.stroke_active());
}

#[test]
fn the_rebound_tool_places_the_plane_and_the_camera_click_does_not() {
    let mut h = app_harness();
    h.state_mut().run("tool.brush", json!({"symmetryX": true})).unwrap();
    h.state_mut().ui.keymap.insert("mouse.rotate".into(), "LMB".into());
    h.state_mut().ui.keymap.insert("mouse.tool".into(), "Alt+LMB".into());
    h.state_mut().picking_symmetry_plane = true;
    h.run_steps(2);
    let (pos, hit) = point_on_model(&h);
    click_at(&mut h, pos);
    assert!(h.state().picking_symmetry_plane, "camera rotation owns the click");

    h.event(Event::ModifiersChanged(Modifiers::ALT));
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::ALT });
        h.run_steps(2);
    }
    assert!(!h.state().picking_symmetry_plane, "the tool owns Alt and the primary button");
    assert_eq!(h.state().session.tool.brush.symmetry.offset[0], hit.x - model_center(&h).x);
}

#[test]
fn pick_point_clears_when_the_last_movable_axis_is_removed() {
    let mut h = app_harness();
    h.state_mut().run("tool.brush", json!({"symmetryOn": true, "symmetryX": true, "symmetryY": true, "symmetryZ": false, "symmetryRadial": 0})).unwrap();
    settings_button(&h).click();
    h.run_steps(2);
    h.get_by_label("Pick point").click();
    h.run_steps(2);
    assert!(h.state().picking_symmetry_plane);

    h.state_mut().run("tool.brush", json!({"symmetryOn": false})).unwrap();
    h.run_steps(2);
    assert!(h.state().picking_symmetry_plane, "the master switch leaves the planes configured");
    h.state_mut().run("tool.brush", json!({"symmetryOn": true})).unwrap();
    h.run_steps(2);

    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "X").click();
    h.run_steps(2);
    assert!(h.state().picking_symmetry_plane, "Y is still movable");
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Y").click();
    h.run_steps(2);
    assert!(h.get_by_label("Pick point").accesskit_node().is_disabled());
    assert!(!h.state().picking_symmetry_plane, "removing Y ends the pick without a viewport click");

    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "X").click();
    h.run_steps(2);
    assert!(!h.state().picking_symmetry_plane, "adding a plane does not start a new pick");
    h.get_by_label("Pick point").click();
    h.run_steps(2);
    assert!(h.state().picking_symmetry_plane);
    settings_button(&h).click();
    h.run_steps(2);
    h.state_mut().run("tool.brush", json!({"symmetryX": false})).unwrap();
    h.run_steps(2);
    assert!(!h.state().picking_symmetry_plane, "command edits also end the pick with the popup closed");
}

#[test]
fn escape_cancels_picking_the_symmetry_point() {
    let mut harness = app_harness();
    harness.state_mut().run("tool.brush", json!({"symmetryX": true})).unwrap();
    settings_button(&harness).click();
    harness.run_steps(2);
    harness.get_by_label("Pick point").click();
    harness.run_steps(2);
    assert!(harness.state().picking_symmetry_plane);

    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);

    assert!(!harness.state().picking_symmetry_plane);
    assert_eq!(harness.state().session.tool.brush.symmetry.offset, [0.0; 3]);
}
