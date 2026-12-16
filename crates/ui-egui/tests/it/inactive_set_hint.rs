//! A brush stroke that starts on a texture set that is not the active one paints nothing and says why, once per stroke

use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use texturecraft_engine::Tool;
use texturecraft_engine::geom::glam::Vec2;
use texturecraft_ui_egui::TextureCraftApp;

/// Distance between the view points searched for a set
const SEARCH_STEP: f32 = 8.0;

/// The sample project (the ball is set 0, the base set 1) with the Ball active and the paint tool, at 1600 x 960
fn sample_app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(4);
    assert_eq!(harness.state().session.ts(), 0);
    assert_eq!(harness.state().session.tool.tool, Tool::Paint);
    harness
}

/// How far around a point `set` must still show, so a drag that starts there stays on the set
const MARGIN: f32 = 32.0;

/// The first point of the 3D view with texture set `set` all around it
fn point_over(harness: &Harness<'_, TextureCraftApp>, set: usize) -> Pos2 {
    let app = harness.state();
    let rect = app.viewport_rect;
    let steps = |length: f32| (1..(length / SEARCH_STEP) as usize).map(|step| step as f32 * SEARCH_STEP);

    steps(rect.height())
        .flat_map(|y| steps(rect.width()).map(move |x| (x, y)))
        .find(|&(x, y)| {
            [(0.0, 0.0), (MARGIN, 0.0), (-MARGIN, 0.0), (0.0, MARGIN), (0.0, -MARGIN)]
                .iter()
                .all(|(dx, dy)| app.session.texture_set_at(Vec2::new(x + dx, y + dy), app.session.viewport) == Some(set))
        })
        .map(|(x, y)| rect.min + vec2(x, y))
        .unwrap()
}

/// Press at `from`, move by `by` in a few steps and release
fn drag(harness: &mut Harness<'_, TextureCraftApp>, from: Pos2, by: egui::Vec2) {
    harness.hover_at(from);
    harness.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(2);
    for step in 1..=6 {
        harness.hover_at(from + by * (step as f32 / 6.0));
        harness.run_steps(1);
    }
    harness.event(Event::PointerButton { pos: from + by, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(3);
}

/// The text of the toast that says the sample project's second set is not active
fn hint_text(harness: &Harness<'_, TextureCraftApp>) -> String {
    let name = &harness.state().session.doc.project.texture_sets[1].name;
    let (shortcut, _) =
        texturecraft_ui_egui::keymap::fixed_gestures().into_iter().find(|(_, action)| action == "Select the texture set under the cursor").unwrap();
    format!("Texture set '{name}' is not active for painting. Use {shortcut} over the model or select it in the Texture Sets list.")
}

/// How many toasts say that the sample project's second set is not active
fn hint_count(harness: &Harness<'_, TextureCraftApp>) -> usize {
    let hint = hint_text(harness);
    harness.state().toasts.iter().filter(|toast| toast.text == hint).count()
}

#[test]
fn a_stroke_starting_on_another_set_shows_the_hint_once_and_paints_nothing() {
    let mut harness = sample_app();
    let history = harness.state().session.history_labels().len();

    let base = point_over(&harness, 1);
    drag(&mut harness, base, vec2(24.0, 0.0));

    assert_eq!(hint_count(&harness), 1, "one toast for the whole drag, not one per frame");
    assert_eq!(harness.state().session.history_labels().len(), history, "nothing was painted");
    assert_eq!(harness.state().session.ts(), 0, "the stroke does not switch the active set");

    // A second stroke on that set says it again (the first toast may have expired by then)
    let hint = hint_text(&harness);
    let first_until = harness.state().toasts.iter().filter(|toast| toast.text == hint).map(|toast| toast.until).fold(f64::MIN, f64::max);
    drag(&mut harness, base + vec2(0.0, 12.0), vec2(24.0, 0.0));
    assert!(
        harness.state().toasts.iter().any(|toast| toast.text == hint && toast.until > first_until),
        "the second stroke shows a new inactive-set hint, not just any toast"
    );
}

#[test]
fn a_stroke_on_the_active_set_shows_no_hint_and_paints() {
    let mut harness = sample_app();
    let history = harness.state().session.history_labels().len();

    let ball = point_over(&harness, 0);
    drag(&mut harness, ball, vec2(24.0, 0.0));

    assert!(harness.state().toasts.iter().all(|toast| !toast.text.contains("is not active for painting")));
    assert_eq!(harness.state().session.history_labels().len(), history + 1, "the stroke painted");
}

#[test]
fn the_color_picker_shows_no_hint_on_another_set() {
    let mut harness = sample_app();
    harness.state_mut().session.tool.tool = Tool::ColorPicker;
    harness.run_steps(2);

    let base = point_over(&harness, 1);
    drag(&mut harness, base, vec2(24.0, 0.0));

    assert_eq!(hint_count(&harness), 0, "the color picker reads any set, so it needs no hint");
}

#[test]
fn the_inactive_set_hint_tracks_the_configured_gesture_and_an_unbound_action() {
    let mut h = sample_app();
    let base = point_over(&h, 1);
    let name = h.state().session.doc.project.texture_sets[1].name.clone();
    for (binding, instruction) in [("F8+RMB", "Use F8 + RMB over the model or select"), ("", "Select")] {
        h.state_mut().ui.keymap.insert("mouse.textureSet".into(), binding.into());
        h.run_steps(2);
        drag(&mut h, base, vec2(16.0, 0.0));
        let expected = format!("Texture set '{name}' is not active for painting. {instruction} it in the Texture Sets list.");
        assert_eq!(h.state().toasts.last().unwrap().text, expected);
    }
}

fn label_in(h: &Harness<'_, TextureCraftApp>, rect: egui::Rect, label: &str) -> Option<egui::Rect> {
    use egui_kittest::kittest::Queryable;
    h.query_all_by_label(label).map(|node| node.rect()).find(|bounds| rect.contains(bounds.center()))
}

#[test]
fn inherited_mask_labels_name_the_source_but_geometry_stays_on_the_instance() {
    use serde_json::json;
    use texturecraft_engine::execute;
    use texturecraft_ui_egui::viewport::{view_2d_id, view_3d_id};

    let mut h = sample_app();
    h.state_mut().ui.layout = texturecraft_ui_egui::state::ViewLayout::Split;
    let session = &mut h.state_mut().session;
    let source = execute(session, "layer.add.paint", &json!({"name":"Source"})).unwrap()["layer"].clone();
    execute(session, "mask.add.black", &json!({})).unwrap();
    let effect = execute(session, "effect.add.paint", &json!({"target":"mask"})).unwrap()["effect"].clone();
    let copy = execute(session, "layer.instance", &json!({"layer":source})).unwrap()["layer"].clone();
    execute(session, "layer.rename", &json!({"layer":copy,"name":"Copy"})).unwrap();

    for target in [json!("mask"), effect] {
        execute(&mut h.state_mut().session, "layer.select", &json!({"layer":copy,"target":target})).unwrap();
        for (tool, label) in [(Tool::Paint, "Mask: Source"), (Tool::GeometryMask, "Geometry mask: Copy")] {
            h.state_mut().session.tool.tool = tool;
            h.run_steps(3);
            for view in [view_2d_id(), view_3d_id()] {
                assert!(label_in(&h, h.ctx.read_response(view).unwrap().rect, label).is_some(), "{target}: {label}");
            }
        }
    }
}

#[test]
fn quick_mask_redirects_the_brush_but_geometry_stays_on_the_layer_in_both_views() {
    use serde_json::json;
    use texturecraft_engine::execute;
    use texturecraft_ui_egui::viewport::{view_2d_id, view_3d_id};

    let mut h = sample_app();
    h.state_mut().ui.layout = texturecraft_ui_egui::state::ViewLayout::Split;
    let session = &mut h.state_mut().session;
    execute(session, "layer.add.paint", &json!({"name":"Trim"})).unwrap();
    execute(session, "mask.add.black", &json!({})).unwrap();
    execute(session, "viewport.quickMask", &json!({"enabled":true})).unwrap();
    execute(session, "viewport.quickMask.edit", &json!({"editing":true})).unwrap();

    for (command, geometry) in [("tool.geometryMask", true), ("tool.paint", false)] {
        execute(&mut h.state_mut().session, command, &json!({})).unwrap();
        h.run_steps(3);

        assert!(h.state().session.quick_mask.editing);
        for view in [view_2d_id(), view_3d_id()] {
            let rect = h.ctx.read_response(view).unwrap().rect;
            assert_eq!(label_in(&h, rect, "Geometry mask: Trim").is_some(), geometry);
            assert!(label_in(&h, rect, "Mask: Trim").is_none());
        }
    }
}

#[test]
fn both_views_identify_the_mask_target_without_covering_the_axes() {
    use texturecraft_engine::{StackTarget, execute};
    use texturecraft_ui_egui::viewport::{view_2d_id, view_3d_id};
    let mut h = sample_app();
    h.state_mut().ui.layout = texturecraft_ui_egui::state::ViewLayout::Split;
    h.state_mut().ui.prefs.show_world_axes = true;
    let session = &mut h.state_mut().session;
    execute(session, "mask.add.black", &serde_json::Value::Null).unwrap();
    let id = session.selected_layer().unwrap();
    let name = session.doc.project.layers[&id].name.clone();
    session.target = StackTarget::Mask;
    h.run_steps(3);

    let scene = h.ctx.read_response(view_3d_id()).unwrap().rect;
    let uv = h.ctx.read_response(view_2d_id()).unwrap().rect;
    for (tool, target) in [(Tool::Paint, "Mask"), (Tool::GeometryMask, "Geometry mask")] {
        h.state_mut().session.tool.tool = tool;
        h.run_steps(1);
        let label = format!("{target}: {name}");
        let left = label_in(&h, scene, &label).expect("3D target");
        let right = label_in(&h, uv, &label).expect("2D target");
        assert!(left.left() > scene.left() + 55.0);
        assert!(right.right() < uv.right() - 55.0);
    }
    h.state_mut().session.tool.tool = Tool::Paint;
    h.state_mut().session.target = StackTarget::Content;
    h.run_steps(1);
    for rect in [scene, uv] {
        assert!(label_in(&h, rect, &format!("Mask: {name}")).is_none());
        assert!(label_in(&h, rect, &format!("Geometry mask: {name}")).is_none());
    }
}

#[test]
fn the_scene_label_follows_the_pointer_without_switching_the_active_set() {
    let mut h = sample_app();
    for set in [1, 0] {
        let point = point_over(&h, set);
        h.hover_at(point);
        h.run_steps(1);
        let scene = h.state().viewport_rect;
        let sets = &h.state().session.doc.project.texture_sets;
        assert!(label_in(&h, scene, &sets[set].name).is_some());
        assert!(label_in(&h, scene, &sets[1 - set].name).is_none());
        assert_eq!(h.state().session.ts(), 0);
    }
}
