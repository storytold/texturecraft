//! Paint Properties previews consume their gestures without editing the project.

use egui::{Color32, Event, Key, Modifiers, PointerButton, Pos2, Rect, Role, Shape, TextureId, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use texturecraft_engine::execute;
use texturecraft_ui_egui::TextureCraftApp;

use crate::{BAKE_RESOLUTION, SETTLE_FRAMES, STARTUP_FRAMES, TEXTURE_RESOLUTION};

fn harness() -> Harness<'static, TextureCraftApp> {
    let mut session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    execute(&mut session, "tool.select", &json!({"tool": "paint"})).unwrap();
    let mut harness = Harness::builder()
        .with_size(vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

fn button(harness: &mut Harness<'_, TextureCraftApp>, pos: Pos2, button: PointerButton, pressed: bool) {
    harness.hover_at(pos);
    harness.event(Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE });
    harness.step();
}

fn drag(harness: &mut Harness<'_, TextureCraftApp>, points: &[Pos2]) {
    let first = points[0];
    let last = *points.last().unwrap();
    button(harness, first, PointerButton::Primary, true);
    for point in &points[1..] {
        harness.hover_at(*point);
        harness.step();
    }
    button(harness, last, PointerButton::Primary, false);
    harness.run_steps(SETTLE_FRAMES);
}

fn stroke_texture(harness: &Harness<'_, TextureCraftApp>, rect: Rect) -> TextureId {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Mesh(mesh) if rect.expand(0.01).contains_rect(mesh.calc_bounds()) && mesh.texture_id != TextureId::default() => Some(mesh.texture_id),
            _ => None,
        })
        .expect("the stroke canvas draws a picture")
}

fn sphere(harness: &Harness<'_, TextureCraftApp>, rect: Rect) -> Vec<(Pos2, Color32)> {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Mesh(mesh) if rect.expand(0.01).contains_rect(mesh.calc_bounds()) => {
                Some(mesh.vertices.iter().map(|vertex| (vertex.pos, vertex.color)).collect())
            }
            _ => None,
        })
        .expect("the preview draws a sphere mesh")
}

#[test]
fn a_test_stroke_changes_the_preview_without_painting_the_model() {
    let mut h = harness();
    let stroke = h.get_by_role_and_label(Role::Image, "Test stroke").rect();
    let initial_texture = stroke_texture(&h, stroke);

    let project = h.state().session.doc.project.clone();
    let material = h.state().session.tool.clone();
    let history = h.state().session.history_labels();
    let endpoint = h.state().last_paint_point.and_then(|point| point.position_for(&h.state().session));
    drag(&mut h, &[stroke.center(), stroke.center_top() + vec2(20.0, 10.0), stroke.left_bottom() + vec2(-20.0, 0.0)]);

    assert_ne!(stroke_texture(&h, stroke), initial_texture, "the preview draws the test stroke");
    assert_eq!(h.state().session.doc.project, project);
    assert_eq!(h.state().session.tool, material);
    assert_eq!(h.state().session.history_labels(), history);
    assert_eq!(h.state().last_paint_point.and_then(|point| point.position_for(&h.state().session)), endpoint);
    assert!(!h.state().session.stroke_active(), "releasing outside the popup cannot start a viewport stroke");
}

#[test]
fn a_test_stroke_keeps_a_round_trip_within_one_input_frame() {
    let mut h = harness();
    let stroke = h.get_by_role_and_label(Role::Image, "Test stroke").rect();
    let start = stroke.center() - vec2(stroke.width() * 0.3, 0.0);
    let turn = stroke.center() + vec2(stroke.width() * 0.3, 0.0);
    let project = h.state().session.doc.project.clone();
    let history = h.state().session.history_labels();

    button(&mut h, start, PointerButton::Primary, true);
    let first_texture = stroke_texture(&h, stroke);
    h.input_mut().events.extend([Event::PointerMoved(turn), Event::PointerMoved(start)]);
    h.step();

    assert_ne!(stroke_texture(&h, stroke), first_texture, "intermediate points change the preview even though the pointer returns to the start");
    button(&mut h, start, PointerButton::Primary, false);
    assert_eq!(h.state().session.doc.project, project);
    assert_eq!(h.state().session.history_labels(), history);
    assert!(!h.state().session.stroke_active());
}

#[test]
fn preview_light_uses_the_last_move_batched_with_release() {
    let mut h = harness();
    let control = h.get_by_role_and_label(Role::Button, "Preview light").rect();
    let start = control.center();
    let middle = start + vec2(20.0, 0.0);
    let end = middle + vec2(20.0, 0.0);
    let project = h.state().session.doc.project.clone();
    let history = h.state().session.history_labels();

    button(&mut h, start, PointerButton::Primary, true);
    h.hover_at(middle);
    h.step();
    let before_release = sphere(&h, control);

    let release = Event::PointerButton { pos: end, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE };
    h.input_mut().events.extend([Event::PointerMoved(end), release]);
    h.step();

    let released = sphere(&h, control);
    assert_ne!(released, before_release, "the final movement turns the light before ending the drag");
    h.hover_at(start);
    h.step();
    assert_eq!(sphere(&h, control), released, "hover after release leaves the light in place");
    assert_eq!(h.state().session.doc.project, project);
    assert_eq!(h.state().session.history_labels(), history);
}

#[test]
fn preview_light_counts_the_same_drag_with_hover_or_small_moves_batched_differently() {
    let mut expected = None;
    for (batch_hover, move_before_drag) in [(false, false), (true, false), (false, true)] {
        let mut h = harness();
        let light = |h: &Harness<'_, TextureCraftApp>| h.get_by_role_and_label(Role::Button, "Preview light").value().unwrap();
        let start = h.get_by_role_and_label(Role::Button, "Preview light").rect().center();
        let end = start + vec2(24.0, 0.0);
        let initial = light(&h);
        let project = h.state().session.doc.project.clone();
        let history = h.state().session.history_labels();

        if batch_hover {
            h.hover_at(start - vec2(20.0, 0.0));
            h.step();
            h.input_mut().events.extend([
                Event::PointerMoved(start),
                Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
                Event::PointerMoved(end),
            ]);
            h.step();
        } else {
            button(&mut h, start, PointerButton::Primary, true);
            if move_before_drag {
                h.hover_at(start + vec2(3.0, 0.0));
                h.step();
                assert_eq!(light(&h), initial, "the move is still within the click slop");
            }
            h.hover_at(end);
            h.step();
        }
        button(&mut h, end, PointerButton::Primary, false);

        let turned = light(&h);
        assert_ne!(turned, initial, "the primary drag turns the light");
        assert_eq!(expected.get_or_insert_with(|| turned.clone()).as_str(), turned.as_str(), "the same drag turns the light by the same amount");
        assert_eq!(h.state().session.doc.project, project);
        assert_eq!(h.state().session.history_labels(), history);
    }
}

#[test]
fn pointer_and_keyboard_turn_the_preview_light_and_reset_reuses_the_original_light() {
    let mut h = harness();
    let control = h.get_by_role_and_label(Role::Button, "Preview light").rect();
    let initial = sphere(&h, control);
    let initial_orientation = h.get_by_role_and_label(Role::Button, "Preview light").value().expect("the light reports its orientation");
    let project = h.state().session.doc.project.clone();
    let material = h.state().session.tool.clone();
    drag(&mut h, &[control.center(), control.center() + vec2(24.0, 10.0)]);
    let turned = sphere(&h, control);

    assert!(turned.iter().map(|(pos, _)| pos).eq(initial.iter().map(|(pos, _)| pos)), "the sphere itself does not turn or move");
    assert_ne!(turned, initial, "dragging changes the light");
    assert!(h.get_by_role_and_label(Role::Button, "Preview light").is_focused(), "the drag focuses the light control");
    let turned_orientation = h.get_by_role_and_label(Role::Button, "Preview light").value().expect("the light reports its orientation after dragging");
    assert_ne!(turned_orientation, initial_orientation, "dragging updates the accessible light orientation");

    button(&mut h, control.center(), PointerButton::Primary, true);
    button(&mut h, control.center(), PointerButton::Primary, false);
    assert_eq!(sphere(&h, control), turned, "a primary click leaves the light unchanged");
    let clicked_light = h.get_by_role_and_label(Role::Button, "Preview light");
    assert!(clicked_light.is_focused(), "the click keeps focus on the light control");
    assert_eq!(clicked_light.value().as_deref(), Some(turned_orientation.as_str()), "a primary click leaves the accessible orientation unchanged");

    h.key_press(Key::ArrowUp);
    h.step();
    assert_ne!(sphere(&h, control), turned, "the focused light moves with the arrow keys");
    let keyboard_orientation = h.get_by_role_and_label(Role::Button, "Preview light").value().expect("the light reports its orientation after a key press");
    assert_ne!(keyboard_orientation, turned_orientation, "an arrow key updates the accessible light orientation");
    h.key_press(Key::Enter);
    h.step();
    assert_eq!(sphere(&h, control), initial, "the keyboard can reset the light");
    let reset_orientation = h.get_by_role_and_label(Role::Button, "Preview light").value();
    assert_eq!(reset_orientation.as_deref(), Some(initial_orientation.as_str()), "reset restores the accessible orientation");
    assert_eq!(h.state().session.doc.project, project);
    assert_eq!(h.state().session.tool, material);
}

fn window_focus(harness: &mut Harness<'_, TextureCraftApp>, focused: bool) {
    harness.input_mut().focused = focused;
    harness.event(Event::WindowFocused(focused));
    harness.step();
}

#[test]
fn interrupted_preview_gestures_require_a_fresh_press() {
    check_interrupted_gestures(|h| {
        window_focus(h, false);
        window_focus(h, true);
    });
}

#[test]
fn losing_and_regaining_focus_in_one_frame_still_ends_both_gestures() {
    check_interrupted_gestures(|h| {
        // The harness steps queued events separately, so put both in the same raw input
        let input = h.input_mut();
        input.focused = true;
        input.events.extend([Event::WindowFocused(false), Event::WindowFocused(true)]);
        h.step();
    });
}

fn check_interrupted_gestures(interrupt: impl Fn(&mut Harness<'_, TextureCraftApp>)) {
    let mut h = harness();
    let stroke = h.get_by_role_and_label(Role::Image, "Test stroke").rect();
    let light = h.get_by_role_and_label(Role::Button, "Preview light").rect();

    button(&mut h, stroke.center(), PointerButton::Primary, true);
    h.hover_at(stroke.center() + vec2(20.0, -12.0));
    h.step();
    let drawn = stroke_texture(&h, stroke);

    // Alt+Tab can leave egui's primary button down. Return and move before it sees a release
    interrupt(&mut h);
    h.hover_at(stroke.center() + vec2(-24.0, 14.0));
    h.step();
    assert_eq!(stroke_texture(&h, stroke), drawn, "the interrupted stroke does not resume");
    button(&mut h, stroke.center() + vec2(-24.0, 14.0), PointerButton::Primary, false);
    assert_eq!(stroke_texture(&h, stroke), drawn, "a late release does not extend the stroke");
    drag(&mut h, &[stroke.center(), stroke.center() + vec2(-24.0, 14.0)]);
    assert_ne!(stroke_texture(&h, stroke), drawn, "the next press draws a new stroke");

    button(&mut h, light.center(), PointerButton::Primary, true);
    h.hover_at(light.center() + vec2(20.0, 10.0));
    h.step();
    let turned = sphere(&h, light);

    interrupt(&mut h);
    h.hover_at(light.center() + vec2(-20.0, -10.0));
    h.step();
    assert_eq!(sphere(&h, light), turned, "the interrupted light drag does not resume");
    button(&mut h, light.center() + vec2(-20.0, -10.0), PointerButton::Primary, false);
    assert_eq!(sphere(&h, light), turned, "a late release does not turn the light");
    drag(&mut h, &[light.center(), light.center() + vec2(-20.0, -10.0)]);
    assert_ne!(sphere(&h, light), turned, "the next press can turn the light");
}

#[test]
fn a_release_and_a_new_press_on_the_light_do_not_restart_the_stroke() {
    let mut h = harness();
    let stroke = h.get_by_role_and_label(Role::Image, "Test stroke").rect();
    let light = h.get_by_role_and_label(Role::Button, "Preview light").rect();
    let initial_light = sphere(&h, light);

    button(&mut h, stroke.center(), PointerButton::Primary, true);
    let drawn = stroke_texture(&h, stroke);

    // Egui reports the old click even though the frame ends with a new press on the light.
    h.input_mut().events.extend([
        Event::PointerButton { pos: stroke.center(), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
        Event::PointerMoved(light.center()),
        Event::PointerButton { pos: light.center(), button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
    ]);
    h.step();
    assert_eq!(stroke_texture(&h, stroke), drawn);

    let end = light.center() + vec2(20.0, 10.0);
    h.hover_at(end);
    h.step();
    button(&mut h, end, PointerButton::Primary, false);
    assert_ne!(sphere(&h, light), initial_light, "the new press still turns the light");
}
