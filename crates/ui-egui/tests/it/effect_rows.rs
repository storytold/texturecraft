//! Effect rows in the layer stack: dragging one or its menu's Move items reorder its stack, its cross removes it, its blend mode and opacity sit at its right, and its menu holds the Blending options

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use texturecraft_engine::core::LayerId;
use texturecraft_engine::execute;
use texturecraft_ui_egui::TextureCraftApp;

use super::layers_panel::click_selected_content_thumbnail;

fn id(v: Value, key: &str) -> u64 {
    v[key].as_u64().unwrap()
}

/// The blending the rows show and set: the displayed channel's (base color by default)
fn base_color_blend(effect: &texturecraft_engine::core::Effect) -> texturecraft_engine::core::ChannelBlend {
    effect.blend_of(Some(texturecraft_engine::core::Channel::BaseColor))
}

/// Drag the row labelled `from` onto the upper (`below` false) or lower half of the row `to`.
fn drag(harness: &mut Harness<'_, TextureCraftApp>, from: &str, to: &str, below: bool) {
    let start = harness.get_by_label(from).rect().center();
    let row_rect = harness.get_by_label(to).rect();
    let end = egui::pos2(row_rect.center().x, if below { row_rect.bottom() - 4.0 } else { row_rect.top() + 4.0 });
    harness.drag_at(start);
    harness.run_steps(2);
    harness.hover_at(end);
    harness.run_steps(2);
    harness.drop_at(end);
    harness.run_steps(3);
}

fn effect_rows() -> (Harness<'static, TextureCraftApp>, LayerId, [u64; 3]) {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let layer = LayerId(id(execute(&mut session, "layer.add.fill", &Value::Null).unwrap(), "layer"));
    let mut add =
        |name: &str| id(execute(&mut session, "effect.add.filter", &json!({"target": "content", "filter": "invert", "name": name})).unwrap(), "effect");
    let (a, b, c) = (add("Effect A"), add("Effect B"), add("Effect C"));
    execute(&mut session, "layer.select", &json!({"layer": layer.0})).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|creation_context| TextureCraftApp::new(creation_context, session));
    harness.run_steps(4);
    click_selected_content_thumbnail(&mut harness);
    (harness, layer, [a, b, c])
}

#[test]
fn only_a_plain_double_click_renames_an_effect() {
    use super::layer_multi_select::click;
    use egui::{Event, Modifiers, PointerButton};

    for modifiers in [Modifiers::COMMAND, Modifiers::SHIFT, Modifiers::NONE] {
        let (mut h, _, [a, b, c]) = effect_rows();
        click(&mut h, "Effect C", Modifiers::NONE);

        // Keep the first selection outside the double-click interval
        h.run_steps(25);
        let pos = h.get_by_label("Effect A").rect().center();
        h.event(Event::ModifiersChanged(modifiers));
        h.hover_at(pos);
        h.run_steps(1);
        for pressed in [true, false, true, false] {
            h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers });
            h.run_steps(1);
        }

        assert_eq!(h.state().ui.rename.is_some(), modifiers.is_none());
        let selected = h.state().session.selected_effects().into_iter().map(|effect| effect.0).collect::<Vec<_>>();
        let expected = if modifiers.command {
            vec![c]
        } else if modifiers.shift {
            vec![a, b, c]
        } else {
            vec![a]
        };
        assert_eq!(selected, expected);
    }
}

#[test]
fn remove_on_a_selected_effect_row_only_removes_the_named_effect() {
    use super::layer_multi_select::click;
    let (mut h, layer, [a, _, c]) = effect_rows();
    click(&mut h, "Effect A", egui::Modifiers::NONE);
    click(&mut h, "Effect B", egui::Modifiers::COMMAND);
    assert_eq!(h.state().session.selected_effects().len(), 2);

    let depth = h.state().session.history_labels().len();
    let at = h.get_by_label("Remove effect Effect B").rect().center();
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(3);

    let s = &h.state().session;
    assert_eq!(s.doc.project.layers[&layer].content_effects.iter().map(|e| e.id.0).collect::<Vec<_>>(), [a, c]);
    assert_eq!(s.history_labels().len(), depth + 1);
}

#[test]
fn toolbar_trash_removes_only_the_selected_effect() {
    let (mut h, layer, [a, _, c]) = effect_rows();
    super::layer_multi_select::click(&mut h, "Effect B", egui::Modifiers::NONE);
    let depth = h.state().session.history_labels().len();
    h.get_by(|node| node.label().is_some_and(|label| label.starts_with("Remove ") && !label.starts_with("Remove effect Effect") && label.contains("Del")))
        .click();
    h.run_steps(3);
    let s = &h.state().session;
    assert_eq!(s.doc.project.layers[&layer].content_effects.iter().map(|e| e.id.0).collect::<Vec<_>>(), [a, c]);
    assert_eq!(s.history_labels().len(), depth + 1);
}

#[test]
fn effect_selection_drag_menu_copy_paste_and_delete_keep_stack_order() {
    use super::layer_multi_select::{click, highlighted, row_menu};
    use egui::{Event, Key, Modifiers};
    let (mut h, layer, _) = effect_rows();
    let names =
        |h: &Harness<'_, TextureCraftApp>| h.state().session.doc.project.layers[&layer].content_effects.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    let depth = h.state().session.history_labels().len();
    click(&mut h, "Effect C", Modifiers::NONE);
    click(&mut h, "Effect A", Modifiers::COMMAND);
    assert!(highlighted(&h, "Effect C") && highlighted(&h, "Effect A") && !highlighted(&h, "Effect B"));
    drag(&mut h, "Effect C", "Effect B", false);
    assert_eq!(names(&h), ["Effect B", "Effect A", "Effect C"]);
    row_menu(&mut h, "Effect C", "Copy effect");
    h.event(Event::Paste("Effect".into()));
    h.run_steps(3);
    assert_eq!(names(&h), ["Effect B", "Effect A", "Effect C", "Effect A", "Effect C"]);
    h.key_press(Key::Delete);
    h.run_steps(3);
    assert_eq!(names(&h), ["Effect B", "Effect A", "Effect C"]);
    click(&mut h, "Effect B", Modifiers::NONE);
    click(&mut h, "Effect C", Modifiers::SHIFT);
    assert!(highlighted(&h, "Effect A"));
    h.key_press(Key::Delete);
    h.run_steps(3);
    assert!(names(&h).is_empty());
    assert_eq!(h.state().session.history_labels().len(), depth + 4);
}

#[test]
fn a_drop_on_a_selected_effect_lifts_the_destination_too() {
    use super::layer_multi_select::click;
    for (target, to_top) in [("Effect C", true), ("Effect A", false)] {
        let (mut h, layer, [a, b, c]) = effect_rows();
        click(&mut h, "Effect C", egui::Modifiers::NONE);
        click(&mut h, "Effect A", egui::Modifiers::COMMAND);

        let depth = h.state().session.history_labels().len();
        drag(&mut h, "Effect C", target, false);
        let order = h.state().session.doc.project.layers[&layer].content_effects.iter().map(|e| e.id.0).collect::<Vec<_>>();
        assert_eq!(order, if to_top { [b, a, c] } else { [a, c, b] });
        assert_eq!(h.state().session.history_labels().len(), depth + 1);

        // Both sides of the target now leave the contiguous block in place
        drag(&mut h, "Effect C", target, true);
        assert_eq!(h.state().session.history_labels().len(), depth + 1);
    }
}

#[test]
fn dragging_an_effect_row_reorders_its_stack() {
    let (mut harness, layer, [a, b, c]) = effect_rows();
    let order =
        |harness: &Harness<'_, TextureCraftApp>| harness.state().session.doc.project.layers[&layer].content_effects.iter().map(|e| e.id.0).collect::<Vec<_>>();
    assert_eq!(order(&harness), [a, b, c]);

    // Rows show C, B, A; dropping A above C moves it to the top
    drag(&mut harness, "Effect A", "Effect C", false);

    assert_eq!(order(&harness), [b, c, a]);

    // Dropping A below B returns it to the bottom
    drag(&mut harness, "Effect A", "Effect B", true);

    assert_eq!(order(&harness), [a, b, c]);

    // Dropping C above A places it between A and B
    drag(&mut harness, "Effect C", "Effect A", false);

    assert_eq!(order(&harness), [a, c, b]);
}

/// An effect row's menu moves it one step or to an end of its stack; a move past an end is greyed
#[test]
fn an_effect_rows_menu_moves_it_within_its_stack() {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let layer = LayerId(id(execute(&mut session, "layer.add.fill", &Value::Null).unwrap(), "layer"));
    let mut add =
        |name: &str| id(execute(&mut session, "effect.add.filter", &json!({"target": "content", "filter": "invert", "name": name})).unwrap(), "effect");
    let (a, b, c) = (add("Effect A"), add("Effect B"), add("Effect C"));
    execute(&mut session, "layer.select", &json!({"layer": layer.0})).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|creation_context| TextureCraftApp::new(creation_context, session));
    harness.run_steps(4);
    click_selected_content_thumbnail(&mut harness);
    let order =
        |harness: &Harness<'_, TextureCraftApp>| harness.state().session.doc.project.layers[&layer].content_effects.iter().map(|e| e.id.0).collect::<Vec<_>>();
    let menu_item = |harness: &mut Harness<'_, TextureCraftApp>, row: &str, item: &str| {
        harness.get_by_label(row).click_secondary();
        harness.run_steps(3);
        harness.get_by_label(item).click();
        harness.run_steps(3);
    };

    menu_item(&mut harness, "Effect A", "Move up");
    assert_eq!(order(&harness), [b, a, c]);
    menu_item(&mut harness, "Effect A", "Move to top");
    assert_eq!(order(&harness), [b, c, a]);
    menu_item(&mut harness, "Effect C", "Move down");
    assert_eq!(order(&harness), [c, b, a]);
    menu_item(&mut harness, "Effect A", "Move to bottom");
    assert_eq!(order(&harness), [a, c, b]);

    harness.get_by_label("Effect A").click_secondary();
    harness.run_steps(3);
    assert!(harness.get_by_label("Move down").accesskit_node().is_disabled(), "the bottom effect can't go lower");
    assert!(!harness.get_by_label("Move up").accesskit_node().is_disabled());
}

/// Alt+Up and Alt+Down move the selected effect one place in its stack; at its end it stays
#[test]
fn alt_up_and_down_move_the_selected_effect() {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let layer = LayerId(id(execute(&mut session, "layer.add.fill", &Value::Null).unwrap(), "layer"));
    let mut add =
        |name: &str| id(execute(&mut session, "effect.add.filter", &json!({"target": "content", "filter": "invert", "name": name})).unwrap(), "effect");
    let (a, b, c) = (add("Effect A"), add("Effect B"), add("Effect C"));
    execute(&mut session, "layer.select", &json!({"layer": layer.0})).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|creation_context| TextureCraftApp::new(creation_context, session));
    harness.run_steps(4);
    click_selected_content_thumbnail(&mut harness);
    let order =
        |harness: &Harness<'_, TextureCraftApp>| harness.state().session.doc.project.layers[&layer].content_effects.iter().map(|e| e.id.0).collect::<Vec<_>>();
    let press = |harness: &mut Harness<'_, TextureCraftApp>, key: egui::Key| {
        harness.key_press_modifiers(egui::Modifiers::ALT, key);
        harness.run_steps(3);
    };
    harness.get_by_label("Effect A").click();
    harness.run_steps(3);

    harness.state_mut().ui.keymap.insert("effect.moveUp".into(), "Alt+Up".into());
    harness.state_mut().ui.keymap.insert("effect.moveDown".into(), "Alt+Down".into());
    harness.run_steps(2);
    press(&mut harness, egui::Key::ArrowUp);
    assert_eq!(order(&harness), [b, a, c]);
    press(&mut harness, egui::Key::ArrowUp);
    assert_eq!(order(&harness), [b, c, a]);
    press(&mut harness, egui::Key::ArrowUp);
    assert_eq!(order(&harness), [b, c, a], "the top effect stays");
    press(&mut harness, egui::Key::ArrowDown);
    assert_eq!(order(&harness), [b, a, c]);
}

/// The cross at an effect row's right end removes that effect alone, in one undo step
#[test]
fn an_effect_rows_cross_removes_it() {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let layer = LayerId(id(execute(&mut session, "layer.add.fill", &Value::Null).unwrap(), "layer"));
    let mut add =
        |name: &str| id(execute(&mut session, "effect.add.filter", &json!({"target": "content", "filter": "invert", "name": name})).unwrap(), "effect");
    let a = add("Effect A");
    add("Effect B");
    execute(&mut session, "layer.select", &json!({"layer": layer.0})).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|creation_context| TextureCraftApp::new(creation_context, session));
    harness.run_steps(4);
    click_selected_content_thumbnail(&mut harness);
    let undo_steps = harness.state().session.history_labels().len();

    let at = harness.get_by_label("Remove effect Effect B").rect().center();
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run_steps(3);

    let remaining = harness.state().session.doc.project.layers[&layer].content_effects.iter().map(|e| e.id.0).collect::<Vec<_>>();
    assert_eq!(remaining, [a]);
    assert_eq!(harness.state().session.history_labels().len(), undo_steps + 1);
}

/// An effect row's blend mode menu and opacity field sit at its right and set the displayed channel's blending, as on layer rows
#[test]
fn an_effect_row_sets_its_blend_mode_and_opacity() {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let layer = LayerId(id(execute(&mut session, "layer.add.fill", &Value::Null).unwrap(), "layer"));
    let effect = id(execute(&mut session, "effect.add.filter", &json!({"target": "content", "filter": "invert", "name": "Effect A"})).unwrap(), "effect");
    execute(&mut session, "layer.select", &json!({"layer": layer.0})).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|creation_context| TextureCraftApp::new(creation_context, session));
    harness.run_steps(4);
    click_selected_content_thumbnail(&mut harness);
    let effect_of = |harness: &Harness<'_, TextureCraftApp>| harness.state().session.doc.project.layers[&layer].content_effects[0].clone();

    assert_eq!(effect, effect_of(&harness).id.0);

    harness.state_mut().ui.layer_material_view = false;
    harness.run_steps(2);

    // Left of the remove cross: a 4-point gap, then the 82-point pair of mode menu and opacity field
    let row = harness.get_by_label("Effect A").rect();
    let pair_right = harness.get_by_label("Remove effect Effect A").rect().left() - 4.0;
    let pair_left = pair_right - 82.0;
    let mode_at = egui::pos2(pair_left + 20.0, row.center().y);
    harness.drag_at(mode_at);
    harness.drop_at(mode_at);
    harness.run_steps(2);
    harness.get_by_label("Multiply").click();
    harness.run_steps(3);

    assert_eq!(base_color_blend(&effect_of(&harness)).mode, texturecraft_engine::core::BlendMode::Multiply, "the row sets the displayed channel's");

    let roughness = effect_of(&harness).blend_of(Some(texturecraft_engine::core::Channel::Roughness)).mode;
    assert_eq!(roughness, texturecraft_engine::core::BlendMode::Normal, "the other channels keep theirs");

    let history = harness.state().session.history_labels().len();
    let opacity_at = egui::pos2(pair_right - 20.0, row.center().y);
    harness.drag_at(opacity_at);
    harness.run_steps(2);
    harness.hover_at(opacity_at - egui::vec2(100.0, 0.0));
    harness.run_steps(2);
    harness.drop_at(opacity_at - egui::vec2(100.0, 0.0));
    harness.run_steps(3);
    let opacity = base_color_blend(&effect_of(&harness)).opacity;
    assert!(opacity < 0.9, "dragging the field to the left lowers the opacity: {opacity}");
    assert_eq!(harness.state().session.history_labels().len(), history + 1, "the whole drag is one undo step");
}

/// A drag whose first frame leaves the opacity unchanged still starts its own undo step: undo keeps the blend mode set before it
#[test]
fn an_opacity_drag_starting_without_a_change_is_its_own_undo_step() {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let layer = LayerId(id(execute(&mut session, "layer.add.fill", &Value::Null).unwrap(), "layer"));
    let effect = id(execute(&mut session, "effect.add.filter", &json!({"target": "content", "filter": "invert", "name": "Effect A"})).unwrap(), "effect");
    execute(&mut session, "effect.set", &json!({"effect": effect, "blend": "Multiply"})).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": layer.0})).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|creation_context| TextureCraftApp::new(creation_context, session));
    harness.run_steps(4);
    click_selected_content_thumbnail(&mut harness);
    let effect_of = |harness: &Harness<'_, TextureCraftApp>| harness.state().session.doc.project.layers[&layer].content_effects[0].clone();

    let history = harness.state().session.history_labels().len();
    let opacity_at = harness.get_by_label("Opacity of Effect A").rect().center();

    // Equal right and down movement adds nothing to the value: the drag starts without a change
    harness.drag_at(opacity_at);
    harness.run_steps(2);
    harness.hover_at(opacity_at + egui::vec2(8.0, 8.0));
    harness.run_steps(2);

    assert_eq!(base_color_blend(&effect_of(&harness)).opacity, 1.0, "the drag started without changing the opacity");

    harness.hover_at(opacity_at - egui::vec2(100.0, 0.0));
    harness.run_steps(2);
    harness.drop_at(opacity_at - egui::vec2(100.0, 0.0));
    harness.run_steps(3);
    let opacity = base_color_blend(&effect_of(&harness)).opacity;
    assert!(opacity < 0.9, "the drag lowered the opacity: {opacity}");
    assert_eq!(harness.state().session.history_labels().len(), history + 1, "the drag is one new undo step");

    harness.state_mut().session.undo().unwrap();

    assert_eq!(base_color_blend(&effect_of(&harness)).opacity, 1.0);
    assert_eq!(base_color_blend(&effect_of(&harness)).mode, texturecraft_engine::core::BlendMode::Multiply, "undo leaves the earlier blend change");
}

/// An effect row's menu holds Blending options: the channel the Layers panel shows lends its blend mode to every channel (none in the Material view), and Paste waits for a Copy
#[test]
fn an_effect_rows_blending_options_reach_every_channel() {
    use texturecraft_engine::core::{BlendMode, Channel};

    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let layer = LayerId(id(execute(&mut session, "layer.add.fill", &Value::Null).unwrap(), "layer"));
    let effect = id(execute(&mut session, "effect.add.filter", &json!({"target": "content", "filter": "invert", "name": "Effect A"})).unwrap(), "effect");
    execute(&mut session, "effect.set", &json!({"effect": effect, "channel": "baseColor", "blend": "Multiply"})).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": layer.0})).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|creation_context| TextureCraftApp::new(creation_context, session));
    harness.run_steps(4);
    click_selected_content_thumbnail(&mut harness);
    let effect_of = |harness: &Harness<'_, TextureCraftApp>| harness.state().session.doc.project.layers[&layer].content_effects[0].clone();

    assert_eq!(effect_of(&harness).blend_of(Some(Channel::Roughness)).mode, BlendMode::Normal);

    let open_blending_options = |harness: &mut Harness<'_, TextureCraftApp>| {
        harness.get_by_label("Effect A").click_secondary();
        harness.run_steps(3);
        harness.get_by_label("Blending options").click();
        harness.run_steps(3);
    };
    open_blending_options(&mut harness);

    assert!(harness.get_by_label("Use this blend mode on every channel").accesskit_node().is_disabled(), "the Material view shows no channel to lend");
    assert!(harness.get_by_label("Paste channel blending").accesskit_node().is_disabled(), "nothing is copied yet");

    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);

    // With Base color shown, the row reads its Multiply and lends it to every channel
    harness.state_mut().ui.layer_material_view = false;
    harness.run_steps(3);
    open_blending_options(&mut harness);
    harness.get_by_label("Use this blend mode on every channel").click();
    harness.run_steps(3);

    assert_eq!(effect_of(&harness).blend_of(Some(Channel::Roughness)).mode, BlendMode::Multiply);

    open_blending_options(&mut harness);
    harness.get_by_label("Copy channel blending").click();
    harness.run_steps(3);
    open_blending_options(&mut harness);

    assert!(!harness.get_by_label("Paste channel blending").accesskit_node().is_disabled(), "a copy can be pasted");
}
