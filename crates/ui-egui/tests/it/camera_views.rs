//! F5 and F6 switch the projection, bound shortcuts go to fixed views, and Alt+Shift+drag orbits
//! in 90° steps.

use std::f32::consts::FRAC_PI_2;

use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::zoom_axis::ZoomAxis;

fn harness() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.run_steps(4);
    h
}

fn press(h: &mut Harness<'_, TextureCraftApp>, key: Key) {
    h.event(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

/// Drag with the left button and `modifiers` from `from` by `by` in a few moves.
fn drag(h: &mut Harness<'_, TextureCraftApp>, from: Pos2, by: egui::Vec2, modifiers: Modifiers) {
    h.event(Event::ModifiersChanged(modifiers));
    h.hover_at(from);
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers });
    h.run_steps(2);
    for k in 1..=4 {
        h.hover_at(from + by * (k as f32 / 4.0));
        h.run_steps(1);
    }
    h.event(Event::PointerButton { pos: from + by, button: PointerButton::Primary, pressed: false, modifiers });
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(3);
}

#[test]
fn a_bound_front_view_shortcut_keeps_orbit_working_afterwards() {
    let mut h = harness();
    h.state_mut().run("camera.set", json!({"yaw": 70, "pitch": 30, "ortho": true}));
    h.run_steps(2);
    h.state_mut().ui.keymap.insert("camera.view.front".into(), "F12".into());
    h.key_press(Key::F12);

    // The UI glides there over about a third of a second
    h.run_steps(6);
    let camera = h.state().session.camera;
    let looking_from = (camera.eye() - camera.target).normalize();
    assert!(looking_from.z > 0.999, "the eye is in front of the mesh: {looking_from}");
    assert!(camera.ortho, "the projection stays");

    let center = h.state().viewport_rect.center();
    drag(&mut h, center, vec2(60.0, 30.0), Modifiers::ALT);
    let orbited = h.state().session.camera;
    assert!(orbited.yaw != camera.yaw && orbited.pitch != camera.pitch, "Alt+drag still orbits");
}

#[test]
fn alt_shift_drag_orbits_in_quarter_turns() {
    let mut h = harness();
    h.state_mut().run("camera.set", json!({"yaw": 17, "pitch": 11}));
    h.run_steps(2);
    let center = h.state().viewport_rect.center();
    let at_step = |angle: f32, steps: f32| (angle - steps * FRAC_PI_2).abs() < 1e-5;

    // A short drag stays at the nearest quarter turn: straight on, level
    drag(&mut h, center, vec2(10.0, 5.0), Modifiers::ALT | Modifiers::SHIFT);
    let camera = h.state().session.camera;
    assert!(at_step(camera.yaw, 0.0) && at_step(camera.pitch, 0.0), "yaw {} pitch {}", camera.yaw.to_degrees(), camera.pitch.to_degrees());

    // A long drag to the left turns a quarter: the eye moves to the right side
    drag(&mut h, center, vec2(-200.0, 0.0), Modifiers::ALT | Modifiers::SHIFT);
    let camera = h.state().session.camera;
    assert!(at_step(camera.yaw, 1.0) && at_step(camera.pitch, 0.0), "yaw {} pitch {}", camera.yaw.to_degrees(), camera.pitch.to_degrees());

    // Dragging down far enough looks from above, at the orbit's 89° limit
    drag(&mut h, center, vec2(0.0, 200.0), Modifiers::ALT | Modifiers::SHIFT);
    let camera = h.state().session.camera;
    assert!(at_step(camera.yaw, 1.0) && (camera.pitch - 89f32.to_radians()).abs() < 1e-5, "pitch {}", camera.pitch.to_degrees());
}

/// A harness whose frames are 10 ms apart, so a 0.35 s glide spans about 35 frames and a drag fits inside it.
fn slow_glide_harness() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_step_dt(0.01)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.run_steps(4);
    h
}

/// Start the glide to the front view from a turned camera.
fn start_front_glide(h: &mut Harness<'_, TextureCraftApp>) {
    h.state_mut().run("camera.set", json!({"yaw": 70, "pitch": 30}));
    h.run_steps(2);
    h.state_mut().run("camera.view.front", json!({}));
    h.run_steps(2);
}

#[test]
fn f6_during_a_glide_keeps_the_orthographic_projection_when_the_glide_ends() {
    let mut h = slow_glide_harness();
    start_front_glide(&mut h);
    assert!(!h.state().session.camera.ortho);
    press(&mut h, Key::F6);
    h.run_steps(60);
    let camera = h.state().session.camera;
    let looking_from = (camera.eye() - camera.target).normalize();
    assert!(looking_from.z > 0.999, "the glide still reaches the front view: {looking_from}");
    assert!(camera.ortho, "F6 pressed during the glide is not undone when it ends");

    // And back: F5 during a glide to a view of an orthographic camera
    start_front_glide(&mut h);
    press(&mut h, Key::F5);
    h.run_steps(60);
    assert!(!h.state().session.camera.ortho, "F5 pressed during the glide is not undone either");
}

#[test]
fn a_view_that_returns_to_the_starting_camera_cancels_the_glide_of_the_earlier_view() {
    let mut h = slow_glide_harness();
    start_front_glide(&mut h);
    h.run_steps(60);

    // Back, then Front again before a frame runs: the camera is already at the front
    h.state_mut().run("camera.view.back", json!({}));
    h.state_mut().run("camera.view.front", json!({}));
    h.run_steps(60);
    let camera = h.state().session.camera;
    let looking_from = (camera.eye() - camera.target).normalize();
    assert!(looking_from.z > 0.999, "the camera stays at the front instead of gliding to the back: {looking_from}");
}

#[test]
fn a_camera_command_from_the_control_channel_during_a_glide_is_not_overwritten_by_it() {
    let mut h = slow_glide_harness();
    start_front_glide(&mut h);
    let context = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &context, "command.run", &json!({"id": "camera.set", "params": {"yaw": 20, "pitch": 10}}));
    assert_eq!(reply["ok"], true, "{reply}");
    h.run_steps(60);
    let camera = h.state().session.camera;
    assert!(
        (camera.yaw.to_degrees() - 20.0).abs() < 1e-3 && (camera.pitch.to_degrees() - 10.0).abs() < 1e-3,
        "yaw {} pitch {}",
        camera.yaw.to_degrees(),
        camera.pitch.to_degrees()
    );
}

#[test]
fn a_control_command_that_leaves_the_camera_alone_does_not_stop_the_glide() {
    let mut h = slow_glide_harness();
    start_front_glide(&mut h);
    let context = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &context, "command.run", &json!({"id": "camera.get", "params": {}}));
    assert_eq!(reply["ok"], true, "{reply}");
    h.run_steps(60);
    let camera = h.state().session.camera;
    let looking_from = (camera.eye() - camera.target).normalize();
    assert!(looking_from.z > 0.999, "the glide still reaches the front view: {looking_from}");
}

#[test]
fn a_control_view_command_naming_the_current_camera_ends_a_glide_started_in_the_same_frame() {
    let mut h = slow_glide_harness();
    start_front_glide(&mut h);
    h.run_steps(60);

    // At the front: the UI starts a glide to the back, then a script asks for the front before a frame runs
    h.state_mut().run("camera.view.back", json!({}));
    let context = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &context, "command.run", &json!({"id": "camera.view.front", "params": {}}));
    assert_eq!(reply["ok"], true, "{reply}");
    h.run_steps(60);
    let camera = h.state().session.camera;
    let looking_from = (camera.eye() - camera.target).normalize();
    assert!(looking_from.z > 0.999, "the explicit front view wins over the pending glide to the back: {looking_from}");
}

#[test]
fn f_during_a_glide_frames_the_mesh_and_the_glide_does_not_take_it_back() {
    let mut h = slow_glide_harness();
    start_front_glide(&mut h);
    press(&mut h, Key::F);
    let framed = h.state().session.camera;
    h.run_steps(60);
    assert_eq!(h.state().session.camera, framed, "Show entire mesh pressed during the glide keeps its view");
}

#[test]
fn a_projection_switch_from_the_control_channel_during_a_glide_lets_the_glide_finish() {
    let mut h = slow_glide_harness();
    start_front_glide(&mut h);
    let context = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &context, "command.run", &json!({"id": "camera.orthographic", "params": {}}));
    assert_eq!(reply["ok"], true, "{reply}");
    h.run_steps(60);
    let camera = h.state().session.camera;
    let looking_from = (camera.eye() - camera.target).normalize();
    assert!(looking_from.z > 0.999, "the glide still reaches the front view: {looking_from}");
    assert!(camera.ortho, "and keeps the orthographic projection");
}

#[test]
fn alt_shift_drag_during_a_glide_is_not_overwritten_by_it() {
    let mut h = slow_glide_harness();
    start_front_glide(&mut h);
    let center = h.state().viewport_rect.center();
    drag(&mut h, center, vec2(-100.0, 0.0), Modifiers::ALT | Modifiers::SHIFT);
    h.run_steps(60);
    let camera = h.state().session.camera;
    assert!(
        (camera.yaw - FRAC_PI_2).abs() < 1e-5 && camera.pitch.abs() < 1e-5,
        "the snapped orbit stays: yaw {} pitch {}",
        camera.yaw.to_degrees(),
        camera.pitch.to_degrees()
    );
}

#[test]
fn alt_drag_during_a_glide_is_not_overwritten_by_it() {
    let mut h = slow_glide_harness();
    start_front_glide(&mut h);
    let center = h.state().viewport_rect.center();
    drag(&mut h, center, vec2(-200.0, 0.0), Modifiers::ALT);
    h.run_steps(60);
    let camera = h.state().session.camera;

    // The glide ends at yaw 0 and pitch 0; the drag turned the camera away from the front by far more than a degree
    assert!(camera.yaw.abs() > 0.1, "the orbit stays: yaw {}", camera.yaw.to_degrees());
}

#[test]
fn a_horizontal_zoom_button_drag_survives_a_camera_glide() {
    let mut harness = slow_glide_harness();
    harness.state_mut().ui.prefs.zoom_axis = ZoomAxis::Horizontal;
    start_front_glide(&mut harness);
    let distance = harness.state().session.camera.distance;
    let zoom_button = harness
        .query_all_by(|node| node.role() == egui::Role::Button && node.label().is_some_and(|label| label.starts_with("Zoom:")))
        .map(|node| node.rect())
        .next()
        .expect("the Zoom button is shown");

    drag(&mut harness, zoom_button.center(), vec2(40.0, 0.0), Modifiers::NONE);
    harness.run_steps(60);

    assert!(harness.state().session.camera.distance < distance, "the glide must not undo the zoom");
}

#[test]
fn the_wheel_during_a_glide_is_not_overwritten_by_it() {
    let end_distance = |scroll: f32| {
        let mut h = slow_glide_harness();
        start_front_glide(&mut h);
        let center = h.state().viewport_rect.center();
        h.hover_at(center);
        h.run_steps(1);
        if scroll != 0.0 {
            h.event(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, scroll),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            });
        }
        h.run_steps(80);
        h.state().session.camera.distance
    };
    assert!(end_distance(100.0) != end_distance(0.0), "the wheel zoom stays");
}

#[test]
fn the_rotation_dropdown_switches_to_free_rotation_and_alt_drag_turns_the_model_over() {
    let mut h = harness();
    assert!(!h.state().session.camera.free);

    // The top bar scrolls when its members are wider than the window: bring the button into view as a user would
    h.get_by_label("Constrained rotation").scroll_to_me();
    h.run_steps(2);
    h.get_by_label("Constrained rotation").click();
    h.run_steps(2);
    h.get_by_label_contains("Free rotation").click();
    h.run_steps(2);
    assert!(h.state().session.camera.free, "the dropdown picks free rotation");

    // A long vertical drag goes over the pole: the horizon is no longer level
    let center = h.state().viewport_rect.center();
    drag(&mut h, center, vec2(0.0, 300.0), Modifiers::ALT);
    let camera = h.state().session.camera;
    assert!(camera.up().y < 0.0, "the model is turned over: {}", camera.up());
}

#[test]
fn constrained_rotation_keeps_the_horizon_on_the_same_drag() {
    let mut h = harness();
    let center = h.state().viewport_rect.center();
    drag(&mut h, center, vec2(0.0, 300.0), Modifiers::ALT);
    let camera = h.state().session.camera;
    assert!(camera.up().y == 1.0 && camera.pitch <= 89f32.to_radians() + 1e-6);
}

#[test]
fn snap_rotate_and_next_camera_are_bindable_and_a_bound_key_runs_them() {
    let ids = ["camera.snapRotate.right", "camera.next", "camera.previous", "camera.rotation.free", "camera.rotation.constrained"];
    for id in ids {
        assert!(texturecraft_ui_egui::keymap::bindings().iter().any(|binding| binding.id == id), "{id} can be bound");
    }
    let mut h = harness();
    h.state_mut().run("camera.set", json!({"yaw": 0, "pitch": 0}));
    h.state_mut().ui.keymap.insert("camera.snapRotate.right".into(), "F12".into());
    h.run_steps(2);
    press(&mut h, Key::F12);
    h.run_steps(30);
    let camera = h.state().session.camera;
    assert!((camera.yaw - FRAC_PI_2).abs() < 1e-3, "one step to the right: {}", camera.yaw);
}

fn preset_panel() -> Harness<'static, TextureCraftApp> {
    open_preset_panel(harness())
}

fn open_preset_panel(mut h: Harness<'static, TextureCraftApp>) -> Harness<'static, TextureCraftApp> {
    h.state_mut().ui.prefs.language = "en".into();
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, "ui.view.display");
    h.state_mut().run("camera.set", json!({"fov": 20, "yaw": 40})).unwrap();
    h.state_mut().run("camera.add", json!({"name": "A long camera name that should never push Restore outside the panel"})).unwrap();
    h.state_mut().run("display.set", json!({"fov": 60})).unwrap();
    h.state_mut().run("camera.select", json!({"index": 0})).unwrap();
    h.run_steps(30);
    h.get_by_role_and_label(egui::Role::Tab, "Camera settings").click();
    h.run_steps(30);
    h
}

#[test]
fn restoring_the_same_preset_clears_the_previous_fov_draft() {
    let mut h = preset_panel();
    h.state_mut().run("camera.options", json!({"fov": 35})).unwrap();
    h.run_steps(3);
    h.get_by_role_and_label(egui::Role::SpinButton, "Field of view (deg)").focus();
    h.run_steps(2);
    assert!(h.get_by_role_and_label(egui::Role::SpinButton, "Field of view (deg)").is_focused());

    let context = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &context, "command.run", &json!({"id": "camera.restore", "params": {}}));
    assert_eq!(reply["ok"], true, "{reply}");
    h.run_steps(3);
    h.key_press(Key::Enter);
    h.run_steps(3);

    assert_eq!(h.state().session.camera.fov, 20.0);
    assert_eq!(h.state().session.doc.project.cameras[0].edited_fov, None);

    // Re-reading an unchanged lens must leave an unfinished draft alone
    h.get_by_role_and_label(egui::Role::SpinButton, "Field of view (deg)").focus();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text("42".into()));
    h.run_steps(3);
    assert_eq!(h.state().session.camera.fov, 20.0);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().session.camera.fov, 42.0);
}

#[test]
fn changing_presets_while_a_field_is_focused_does_not_edit_the_next_camera() {
    for label in ["Field of view (deg)", "Outside frame opacity"] {
        let mut h = preset_panel();
        let app = h.state_mut();
        app.run("camera.add", json!({"name": "Second"})).unwrap();
        let cameras = &mut app.session.doc.project.cameras;
        cameras[0].frame_aspect = Some(1.5);
        cameras[1].frame_aspect = Some(1.5);
        cameras[0].frame_opacity = 0.1;
        cameras[1].frame_opacity = 0.7;
        cameras[1].fov = 60.0;
        app.session.camera.frame_aspect = cameras[0].frame_aspect;
        h.run_steps(3);

        h.get_by_role_and_label(egui::Role::SpinButton, label).focus();
        h.run_steps(2);
        assert!(h.get_by_role_and_label(egui::Role::SpinButton, label).is_focused(), "{label}");
        let context = h.ctx.clone();
        let request = json!({"id": "camera.select", "params": {"index": 1}});
        let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &context, "command.run", &request);
        assert_eq!(reply["ok"], true, "{reply}");
        h.run_steps(3);
        h.get_by_role_and_label(egui::Role::Button, "Restore").focus();
        h.run_steps(3);

        let session = &h.state().session;
        assert_eq!(session.camera.fov, 60.0, "{label}");
        assert_eq!(session.doc.project.cameras[1].edited_fov, None, "{label}");
        assert_eq!(session.doc.project.cameras[1].frame_opacity, 0.7, "{label}");
    }
}

#[test]
fn a_guarded_update_waits_for_the_selected_camera_glide_to_end() {
    let mut h = open_preset_panel(slow_glide_harness());
    let saved = h.state().session.camera;
    let app = h.state_mut();
    app.run("camera.select", json!({})).unwrap();
    app.run("camera.set", json!({"fov": 60, "yaw": 10})).unwrap();
    let selected = app.run("camera.select", json!({"index": 0})).unwrap();
    let params = json!({"expectedSelection": selected["selectionToken"]});
    let request = json!({"id": "camera.update", "params": params});
    h.run_steps(3);

    assert_ne!(h.state().session.camera.yaw, saved.yaw);
    assert!(h.get_by_role_and_label(egui::Role::Button, "Update camera").accesskit_node().is_disabled());
    let context = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &context, "command.run", &request);
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(h.state_mut().run("camera.update", params).is_none());
    let preset = &h.state().session.doc.project.cameras[0];
    assert_eq!(preset.yaw, saved.yaw);
    assert_eq!(preset.fov, saved.fov);

    h.run_steps(60);
    assert_eq!(h.state().session.camera.fov, saved.fov);
    h.state_mut().run("camera.options", json!({"fov": 42})).unwrap();
    h.run_steps(3);
    assert!(!h.get_by_role_and_label(egui::Role::Button, "Update camera").accesskit_node().is_disabled());
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &context, "command.run", &request);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(h.state().session.doc.project.cameras[0].fov, 42.0);
}

#[test]
fn adding_a_camera_waits_for_the_selected_camera_glide_to_end() {
    let mut h = open_preset_panel(slow_glide_harness());
    let app = h.state_mut();
    app.run("camera.select", json!({})).unwrap();
    app.run("camera.set", json!({"fov": 60, "yaw": 10})).unwrap();
    let destination = &mut app.session.doc.project.cameras[0];
    destination.film_height_mm = 18.0;
    destination.frame_opacity = 0.3;
    destination.frame_aspect = Some(1.5);
    app.run("camera.select", json!({"index": 0})).unwrap();
    h.run_steps(3);

    let context = h.ctx.clone();
    let request = json!({"id": "camera.add", "params": {}});
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &context, "command.run", &request);
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(h.state_mut().run("camera.add", json!({})).is_none());
    assert!(h.get_by_label_contains("Save view as camera").accesskit_node().is_disabled());
    assert_eq!(h.state().session.doc.project.cameras.len(), 1);

    h.run_steps(60);
    let save = h.get_by_label_contains("Save view as camera");
    assert!(!save.accesskit_node().is_disabled());
    save.scroll_to_me();
    save.focus();
    h.run_steps(3);
    h.key_press(Key::Enter);
    h.run_steps(3);
    let cameras = &h.state().session.doc.project.cameras;
    assert_eq!(cameras.len(), 2);
    assert_eq!(cameras[1].yaw, cameras[0].yaw);
    assert_eq!(cameras[1].fov, cameras[0].fov);
    assert_eq!(cameras[1].film_height_mm, cameras[0].film_height_mm);
    assert_eq!(cameras[1].frame_aspect, cameras[0].frame_aspect);
    assert_eq!(cameras[1].frame_opacity, cameras[0].frame_opacity);
}

#[test]
fn removing_the_selected_camera_before_the_first_glide_step_drops_its_frame() {
    for (command, params, retained) in
        [("camera.remove", json!({"index": 1}), false), ("edit.undo", json!({}), false), ("camera.remove", json!({"index": 0}), true)]
    {
        let mut h = slow_glide_harness();
        let context = h.ctx.clone();
        let app = h.state_mut();
        app.run("camera.add", json!({"name": "Other"})).unwrap();
        app.run("camera.add", json!({"name": "Framed"})).unwrap();
        let destination = app.session.camera;
        app.session.doc.project.cameras[1].frame_aspect = Some(1.5);
        app.run("camera.set", json!({"yaw": 40})).unwrap();
        let start = app.session.camera;
        app.run("camera.select", json!({"index": 1})).unwrap();
        let request = json!({"id": command, "params": params});
        let reply = texturecraft_ui_egui::control::handle(app, &context, "command.run", &request);
        assert_eq!(reply["ok"], true, "{reply}");
        h.run_steps(60);

        let session = &h.state().session;
        if retained {
            assert_eq!(session.camera.frame_aspect, Some(1.5));
            assert_eq!(session.camera.yaw, destination.yaw);
        } else {
            assert_eq!(session.camera, start, "{request}");
        }
    }
}

#[test]
fn removing_the_selected_preset_leaves_a_fixed_view_glide_running() {
    let mut h = slow_glide_harness();
    let app = h.state_mut();
    app.run("camera.add", json!({"name": "Framed"})).unwrap();
    app.session.doc.project.cameras[0].frame_aspect = Some(1.5);
    texturecraft_engine::execute(&mut app.session, "camera.select", &json!({"index": 0})).unwrap();
    start_front_glide(&mut h);
    let context = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &context, "command.run", &json!({"id": "camera.remove", "params": {"index": 0}}));
    assert_eq!(reply["ok"], true, "{reply}");
    h.run_steps(60);
    let camera = h.state().session.camera;
    let looking_from = (camera.eye() - camera.target).normalize();
    assert!(looking_from.z > 0.999, "the glide still reaches the front view: {looking_from}");
    assert_eq!(camera.frame_aspect, None, "the removed preset's frame does not come back");
}

#[test]
fn history_redirects_a_glide_when_the_selected_camera_changes_pose() {
    let mut h = slow_glide_harness();
    let context = h.ctx.clone();
    let app = h.state_mut();
    app.run("camera.set", json!({"yaw": 20})).unwrap();
    app.run("camera.add", json!({"name": "Shot"})).unwrap();
    app.session.doc.project.cameras[0].frame_aspect = Some(1.5);
    texturecraft_engine::execute(&mut app.session, "camera.select", &json!({"index": 0})).unwrap();
    app.run("camera.set", json!({"yaw": 70})).unwrap();
    app.run("camera.update", json!({})).unwrap();

    for (command, yaw) in [("edit.undo", 20.0), ("edit.redo", 70.0)] {
        let app = h.state_mut();
        app.run("camera.set", json!({"yaw": -30})).unwrap();
        let selected = app.run("camera.select", json!({"index": 0})).unwrap();
        h.run_steps(4);
        let app = h.state_mut();
        let moving = app.session.camera;
        if command == "edit.undo" {
            app.run(command, json!({})).unwrap();
        } else {
            app.run("camera.orthographic", json!({})).unwrap();
            let reply = texturecraft_ui_egui::control::handle(app, &context, "command.run", &json!({"id": command}));
            assert_eq!(reply["ok"], true, "{reply}");
        }

        assert_eq!(app.session.camera.yaw, moving.yaw);
        assert_eq!(app.run("camera.list", json!({})).unwrap()["selectionToken"], selected["selectionToken"]);
        h.run_steps(60);
        let camera = h.state().session.camera;
        assert!((camera.yaw.to_degrees() - yaw).abs() < 0.001, "{command}: {camera:?}");
        assert_eq!(camera.ortho, command == "edit.redo");
    }

    // The same preset stays selected during a move to a fixed view
    let app = h.state_mut();
    app.run("camera.view.front", json!({})).unwrap();
    app.run("edit.undo", json!({})).unwrap();
    h.run_steps(60);
    assert!(h.state().session.camera.yaw.abs() < 0.001);
}

#[test]
fn history_keeps_a_framed_preset_glide_before_its_first_step() {
    let mut h = slow_glide_harness();
    let context = h.ctx.clone();
    let app = h.state_mut();
    app.run("camera.set", json!({"yaw": 50})).unwrap();
    app.run("camera.add", json!({"name": "Framed"})).unwrap();
    app.session.doc.project.cameras[0].frame_aspect = Some(1.5);
    app.run("layer.add.fill", json!({})).unwrap();

    for command in ["edit.undo", "edit.redo"] {
        let app = h.state_mut();
        texturecraft_engine::execute(&mut app.session, "camera.select", &json!({})).unwrap();
        app.run("camera.set", json!({"yaw": -20})).unwrap();
        app.run("camera.bookmark1", json!({})).unwrap();
        assert_eq!(app.session.camera.frame_aspect, None);
        if command == "edit.undo" {
            let reply = texturecraft_ui_egui::control::handle(app, &context, "command.run", &json!({"id": command}));
            assert_eq!(reply["ok"], true, "{reply}");
        } else {
            app.run(command, json!({})).unwrap();
        }

        h.run_steps(60);
        let camera = h.state().session.camera;
        assert_eq!(camera.frame_aspect, Some(1.5));
        assert!((camera.yaw.to_degrees() - 50.0).abs() < 0.001, "{command}: {camera:?}");
    }
}

#[test]
fn explicitly_keeping_the_live_lens_overrides_the_pending_glide_lens() {
    for (command, control) in [("display.set", true), ("camera.options", false), ("camera.options", true)] {
        let mut h = slow_glide_harness();
        let app = h.state_mut();
        app.run("camera.set", json!({"fov": 20, "yaw": 40})).unwrap();
        app.run("camera.add", json!({"name": "Shot"})).unwrap();
        app.run("camera.set", json!({"fov": 60, "yaw": 10})).unwrap();
        app.run("camera.select", json!({"index": 0})).unwrap();
        if control {
            let context = h.ctx.clone();
            let request = json!({"id": command, "params": {"fov": 60}});
            let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &context, "command.run", &request);
            assert_eq!(reply["ok"], true, "{reply}");
        } else {
            app.run("camera.options", json!({"fov": 60})).unwrap();
        }
        h.run_steps(60);
        let camera = h.state().session.camera;
        assert_eq!(camera.fov, 60.0);
        assert!((camera.yaw.to_degrees() - 40.0).abs() < 0.001);

        h.state_mut().run("camera.restore", json!({})).unwrap();
        h.state_mut().run("camera.select", json!({})).unwrap();
        h.run_steps(60);
        h.state_mut().run("camera.select", json!({"index": 0})).unwrap();
        h.state_mut().run("camera.options", json!({"locked": true, "frameOpacity": 0.25})).unwrap();
        h.run_steps(60);
        assert_eq!(h.state().session.camera.fov, 20.0);
    }
}

#[test]
fn preset_restore_returns_to_the_chosen_pose_after_an_orbit() {
    let mut h = preset_panel();
    let before = h.state().session.camera;
    h.state_mut().run("camera.orbit", json!({"dx": 45})).unwrap();
    h.run_steps(4);
    assert_ne!(h.state().session.camera.yaw, before.yaw);
    for label in ["View changed", "View changed · Restore camera"] {
        assert_eq!(h.get_by_label(label).accesskit_node().live(), egui::accesskit::Live::Polite, "{label}");
    }
    h.get_by_role_and_label(egui::Role::Button, "Restore").click();
    h.run_steps(30);
    assert!((h.state().session.camera.yaw - before.yaw).abs() < 0.0001);
    assert_eq!(h.state().session.camera.fov, 20.0);
    h.state_mut().run("camera.orbit", json!({"dx": 35})).unwrap();
    h.run_steps(4);
    let orbited = h.state().session.camera.yaw;
    // A click outside the open Display Settings panel only closes the panel, like any light-dismissed flyout
    h.get_by_label("View changed · Restore camera").click();
    h.run_steps(5);
    assert!(h.query_by_role_and_label(egui::Role::Tab, "Camera settings").is_none(), "the first click closes the panel");
    assert_eq!(h.state().session.camera.yaw, orbited);
    // With the panel closed, the view's Restore returns to the chosen pose
    h.get_by_label("View changed · Restore camera").click();
    h.run_steps(5);
    assert!((h.state().session.camera.yaw - before.yaw).abs() < 0.0001);
}

#[test]
fn preset_lens_matches_the_view_and_restore_stays_inside_the_panel() {
    let h = preset_panel();
    let restore = h.get_by_role_and_label(egui::Role::Button, "Restore").rect();
    let label = h.get_by_role_and_label(egui::Role::Slider, "Field of view (deg)").rect();
    assert!(restore.right() <= h.ctx.content_rect().right() && restore.left() >= label.left() - 1.0, "{restore:?} {label:?}");
    let field = h.get_by_role_and_label(egui::Role::SpinButton, "Field of view (deg)");
    assert_eq!(field.accesskit_node().value().unwrap().parse::<f32>().unwrap(), 20.0);
    assert_eq!(h.state().session.doc.project.display.fov, 60.0);
    assert!(h.query_by_role_and_label(egui::Role::SpinButton, "Focal length (mm)").is_some());
}

#[test]
fn next_and_previous_camera_commands_move_between_saved_cameras() {
    let mut h = harness();
    for (name, yaw) in [("A", 20), ("B", 50)] {
        h.state_mut().run("camera.set", json!({"yaw": yaw}));
        h.state_mut().run("camera.add", json!({"name": name}));
    }
    h.state_mut().run("camera.select", json!({}));
    h.run_steps(2);
    h.state_mut().run("camera.next", json!({}));
    h.run_steps(30);
    assert!((h.state().session.camera.yaw.to_degrees() - 20.0).abs() < 0.5);
    h.state_mut().run("camera.next", json!({}));
    h.run_steps(30);
    assert!((h.state().session.camera.yaw.to_degrees() - 50.0).abs() < 0.5);
    h.state_mut().run("camera.previous", json!({}));
    h.run_steps(30);
    assert!((h.state().session.camera.yaw.to_degrees() - 20.0).abs() < 0.5);
}

#[test]
fn next_camera_advances_from_the_destination_before_the_glide_ends() {
    let mut harness = slow_glide_harness();
    for (name, yaw) in [("Near", 20), ("Far", 50)] {
        let app = harness.state_mut();
        app.run("camera.set", json!({"yaw": yaw})).unwrap();
        app.run("camera.add", json!({"name": name})).unwrap();
    }
    let app = harness.state_mut();
    app.run("camera.set", json!({"yaw": 0})).unwrap();
    app.run("camera.next", json!({})).unwrap();
    app.run("camera.next", json!({})).unwrap();
    assert!(app.session.camera.yaw.abs() < 1e-3, "the glide starts at the displayed view");

    harness.run_steps(60);

    assert!((harness.state().session.camera.yaw.to_degrees() - 50.0).abs() < 0.5, "two presses reach the second camera");
}
