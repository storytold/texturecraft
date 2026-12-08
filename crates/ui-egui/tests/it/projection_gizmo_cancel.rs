//! The projection gizmo's drag ends three ways: Escape puts the frame back where the press found it, a window blur
//! keeps the drag so far as one undo step, and an Undo mid-drag keeps the undone state

use egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use serde_json::json;
use texturecraft_engine::compose::frame_placement::folded;
use texturecraft_engine::compose::pattern::decal_axes;
use texturecraft_engine::core::{LayerId, LayerKind, Projection};
use texturecraft_ui_egui::TextureCraftApp;

type AppHarness<'a> = Harness<'a, TextureCraftApp>;

/// A ball with a selected fill layer projected through a warp frame, the frame's handles shown in the 3D view
fn warp_app() -> (AppHarness<'static>, LayerId) {
    let session =
        texturecraft_engine::Session::new_project("Gizmo", texturecraft_engine::geom::primitives::sphere(1.0, 48, 24), "builtin:sphere", None, 128)
            .unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|context| TextureCraftApp::new(context, session));
    h.run_steps(4);
    let layer = h.state_mut().run("layer.add.fill", json!({})).unwrap()["layer"].as_u64().unwrap();
    h.state_mut().run("layer.fill.projection", json!({"layer": layer, "projection": "warp"})).unwrap();
    h.run_steps(2);
    (h, LayerId(layer))
}

fn projection(h: &AppHarness<'_>, layer: LayerId) -> Projection {
    match &h.state().session.doc.project.layer(layer).unwrap().kind {
        LayerKind::Fill(fill) => fill.projection.clone(),
        other => panic!("a fill layer: {other:?}"),
    }
}

/// The frame's centre square on screen: the projected frame origin, where a press slides the frame
fn centre(h: &AppHarness<'_>, layer: LayerId) -> Pos2 {
    let landed = folded(&projection(h, layer)).unwrap();
    let (origin, ..) = decal_axes(landed.frame().unwrap()).unwrap();
    let rect = h.state().viewport_rect;
    let ndc = h.state().session.camera.project(origin, rect.width() / rect.height().max(1.0)).unwrap();
    pos2(rect.left() + (ndc.x * 0.5 + 0.5) * rect.width(), rect.top() + (0.5 - ndc.y * 0.5) * rect.height())
}

/// Presses at `from` and moves to `to` over a few frames, the button still down
fn press_and_move(h: &mut AppHarness<'_>, from: Pos2, to: Pos2) {
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(2);
    for step in 1..=4 {
        h.event(Event::PointerMoved(from.lerp(to, step as f32 / 4.0)));
        h.run_steps(1);
    }
}

fn release(h: &mut AppHarness<'_>, at: Pos2) {
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

fn key(h: &mut AppHarness<'_>, key: Key, modifiers: Modifiers) {
    h.event(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
    h.run_steps(2);
}

#[test]
fn escape_mid_drag_puts_the_decal_frame_back_and_a_blur_keeps_the_drag() {
    let (mut h, layer) = warp_app();
    let start = projection(&h, layer);
    let from = centre(&h, layer);
    let to = from + vec2(40.0, 0.0);

    // Escape mid-drag: the frame is back where the press found it
    press_and_move(&mut h, from, to);
    let half_dragged = projection(&h, layer);
    assert_ne!(half_dragged, start, "the drag moves the frame live");
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(projection(&h, layer), start, "Escape puts the frame back");
    release(&mut h, to);
    assert_eq!(projection(&h, layer), start, "the release after Escape moves nothing");
    let steps = h.state().session.history_labels().len();
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_ne!(projection(&h, layer), half_dragged, "Undo never lands on the half-dragged frame");
    key(&mut h, Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(h.state().session.history_labels().len(), steps);
    assert_eq!(projection(&h, layer), start);

    // A window blur mid-drag ends the drag where it is, as a release does: one undo step
    let steps = h.state().session.history_labels().len();
    press_and_move(&mut h, from, to);
    let dragged = projection(&h, layer);
    h.event(Event::WindowFocused(false));
    h.run_steps(1);
    assert_eq!(projection(&h, layer), dragged, "the blur keeps the frame where the drag left it");
    assert_eq!(h.state().session.history_labels().len(), steps + 1, "as one undo step");
    for step in 1..=3 {
        h.event(Event::PointerMoved(to + vec2(20.0, 10.0) * step as f32));
        h.run_steps(1);
    }
    assert_eq!(projection(&h, layer), dragged, "moves after the blur leave the frame alone");
    release(&mut h, to);
    assert_eq!(h.state().session.history_labels().len(), steps + 1, "and the release adds no step");
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(projection(&h, layer), start, "one Undo returns the start");

    // An Undo mid-drag keeps the undone state: the drag's later moves do not bring the step back
    h.event(Event::WindowFocused(true));
    h.run_steps(1);
    press_and_move(&mut h, from, to);
    assert_ne!(projection(&h, layer), start);
    key(&mut h, Key::Z, Modifiers::COMMAND);
    let undone = projection(&h, layer);
    for step in 1..=3 {
        h.event(Event::PointerMoved(to + vec2(20.0, 0.0) * step as f32));
        h.run_steps(1);
    }
    release(&mut h, to + vec2(60.0, 0.0));
    assert_eq!(projection(&h, layer), undone, "the drag ended at the Undo");
}
