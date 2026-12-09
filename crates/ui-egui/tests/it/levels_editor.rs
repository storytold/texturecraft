//! The levels effect in Properties: Reset, Auto and Invert edit the effect, the editor writes only what changed, and a content levels picks its channel

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, EffectKind, LayerId, Levels};
use texturecraft_engine::{HistogramRequest, PanelHistogram, Session, execute};
use texturecraft_ui_egui::TextureCraftApp;

use crate::{BAKE_RESOLUTION, FRAME_SECONDS, PROPERTIES_WINDOW, REDRAW_FRAMES, SETTLE_FRAMES, STARTUP_FRAMES, TEXTURE_RESOLUTION};

/// Auto's minimum share of the sampled texels (levels_properties.rs)
const AUTO_MIN_SHARE: f64 = 0.001;

/// A clouds mask under a levels effect added by `command` with `params`, selected, and its id
fn levels_harness(command: &str, params: Value) -> (Harness<'static, TextureCraftApp>, LayerId) {
    let mut session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    for (id, params) in [
        ("layer.add.fill", json!({"color": [0.8, 0.3, 0.1]})),
        ("mask.add.black", Value::Null),
        ("effect.add.fill", json!({"target": "mask", "procedural": "clouds"})),
        (command, params),
    ] {
        execute(&mut session, id, &params).unwrap();
    }
    let effect = levels_effect(&session);
    open(session, effect)
}

fn open(mut session: Session, effect: LayerId) -> (Harness<'static, TextureCraftApp>, LayerId) {
    let (layer, _) = session.doc.project.effect(effect).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": layer.0, "target": effect.0})).unwrap();

    // Frames of a 60 Hz screen: kittest's default quarter second spreads a double-click past egui's delay
    let mut harness = Harness::builder()
        .with_size(PROPERTIES_WINDOW)
        .with_step_dt(FRAME_SECONDS)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.run_steps(STARTUP_FRAMES);
    (harness, effect)
}

/// The newest levels effect in the project
fn levels_effect(session: &Session) -> LayerId {
    let layers = session.doc.project.layers.values();
    let effects = layers.flat_map(|layer| layer.content_effects.iter().chain(layer.mask.iter().flat_map(|mask| mask.effects.iter())));
    effects.filter(|effect| matches!(effect.kind, EffectKind::Levels(_))).map(|effect| effect.id).max_by_key(|id| id.0).unwrap()
}

fn levels(harness: &Harness<'_, TextureCraftApp>, effect: LayerId) -> Levels {
    match &harness.state().session.doc.project.effect(effect).unwrap().1.kind {
        EffectKind::Levels(levels) => *levels,
        other => panic!("a levels effect, found {other:?}"),
    }
}

fn undo_steps(harness: &Harness<'_, TextureCraftApp>) -> usize {
    harness.state().session.history_labels().len()
}

/// The button labelled `label` (an effect in the stack can share its name)
fn button<'a>(harness: &'a Harness<'_, TextureCraftApp>, label: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::Button, label)
}

fn set_levels(harness: &mut Harness<'_, TextureCraftApp>, effect: LayerId, mut params: Value) {
    params["effect"] = json!(effect.0);
    execute(&mut harness.state_mut().session, "effect.set", &params).unwrap();
    harness.run_steps(3);
}

#[test]
fn the_action_row_is_one_undo_step_each_and_never_adds_an_empty_one() {
    let (mut harness, effect) = levels_harness("effect.add.levels", json!({"target": "mask"}));
    assert!(button(&harness, "Reset").accesskit_node().is_disabled(), "nothing to reset at the defaults");

    set_levels(&mut harness, effect, json!({"inLow": 0.1, "inHigh": 0.9, "gamma": 2.0, "outLow": 0.2, "outHigh": 0.7}));

    let steps = undo_steps(&harness);
    button(&harness, "Invert").click();
    harness.run_steps(3);

    assert_eq!(levels(&harness, effect), Levels { in_low: 0.1, in_high: 0.9, gamma: 2.0, out_low: 0.7, out_high: 0.2, ..Levels::default() });
    assert_eq!(undo_steps(&harness), steps + 1, "Invert is one undo step");

    button(&harness, "Reset").click();
    harness.run_steps(3);

    assert_eq!(levels(&harness, effect), Levels::default());
    assert_eq!(undo_steps(&harness), steps + 2, "Reset is one undo step");
    assert!(button(&harness, "Reset").accesskit_node().is_disabled(), "nothing left to reset");

    // Output ends on one value: Invert has nothing to swap
    set_levels(&mut harness, effect, json!({"outLow": 0.5, "outHigh": 0.5}));
    let steps = undo_steps(&harness);
    button(&harness, "Invert").click();
    harness.run_steps(3);

    assert_eq!(undo_steps(&harness), steps, "an Invert that changes nothing adds no undo step");
}

/// The UI histogram samples an overview. The full-resolution histogram command has a different contract.
fn sampled_mask_range(session: &Session, effect: LayerId) -> (f32, f32) {
    let request = HistogramRequest::Levels(effect, Channel::BaseColor);
    let (_, snapshot) = request.snapshot(session).unwrap();
    let Some(PanelHistogram::Levels(histogram)) = request.count(&snapshot, None, &Default::default()).unwrap() else { panic!("expected mask counts") };
    let counts = histogram.all;
    let total: u32 = counts.iter().sum();
    let holds = |count: &u32| f64::from(*count) > f64::from(total) * AUTO_MIN_SHARE;
    (counts.iter().position(holds).unwrap() as f32 / counts.len() as f32, (counts.iter().rposition(holds).unwrap() + 1) as f32 / counts.len() as f32)
}

/// Click once and observe the first edit, including when a worker still has to publish the counts.
fn apply_auto(harness: &mut Harness<'_, TextureCraftApp>, effect: LayerId) -> Levels {
    let before = levels(harness, effect);
    button(harness, "Auto").click();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        harness.run_steps(1);
        let edited = levels(harness, effect);
        if edited != before {
            return edited;
        }

        assert!(std::time::Instant::now() < deadline, "Auto did not apply the sampled histogram");
        std::thread::yield_now();
    }
}

#[test]
fn auto_fits_the_input_range_to_the_histogram() {
    let (mut harness, effect) = levels_harness("effect.add.levels", json!({"target": "mask", "gamma": 1.5}));
    let (low, high) = sampled_mask_range(&harness.state().session, effect);

    assert!(low > 0.0 || high < 1.0, "the clouds don't fill the whole range: {low}..{high}");

    let edited = apply_auto(&mut harness, effect);

    assert_eq!((edited.in_low, edited.in_high), (low, high));
    assert_eq!(edited.gamma, 1.5, "Auto leaves gamma");

    let steps = undo_steps(&harness);
    button(&harness, "Auto").click();
    harness.run_steps(3);

    assert_eq!(undo_steps(&harness), steps, "Auto again changes nothing, so it adds no undo step");
}

/// DIAG: the nodes that name the levels editor's parts, with their roles
fn diag_gamma(harness: &Harness<'_, TextureCraftApp>) {
    let test = std::thread::current().name().and_then(|name| name.rsplit("::").next()).unwrap_or_default().to_owned();
    let parts = harness
        .query_all_by(|n| n.label().is_some_and(|label| label.contains("Gamma") || label.contains("Levels") || label.contains("Input")))
        .map(|n| (n.accesskit_node().role(), n.accesskit_node().label(), n.rect()))
        .collect::<Vec<_>>();
    eprintln!("DIAG {test}: target {:?} parts {parts:?}", harness.state().session.target);
}

#[test]
fn opening_exact_entry_does_not_round_the_saved_value() {
    let (mut harness, effect) = levels_harness("effect.add.levels", json!({"target": "mask", "gamma": 1.23456}));
    let steps = undo_steps(&harness);

    // A double click on the gamma thumb opens the fields with the focus in its own
    diag_gamma(&harness);
    let at = harness.get_by_role_and_label(Role::Slider, "Gamma").rect().center();
    harness.event(egui::Event::PointerMoved(at));
    for pressed in [true, false, true, false] {
        harness.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.query_by_role_and_label(Role::TextInput, "Gamma").is_some(), "the double click opened the fields");

    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);

    assert_eq!(levels(&harness, effect).gamma, 1.23456);
    assert_eq!(undo_steps(&harness), steps);
}

/// A number held in an open field commits on the blur a selection change causes, against the effect it was typed for
#[test]
fn a_held_value_commits_to_its_own_effect_when_the_selection_changes() {
    let (mut harness, first) = levels_harness("effect.add.levels", json!({"target": "mask", "gamma": 1.5}));

    let session = &mut harness.state_mut().session;
    execute(session, "layer.add.fill", &json!({"color": [0.2, 0.4, 0.6]})).unwrap();
    execute(session, "effect.add.levels", &json!({"target": "mask"})).unwrap_or_default();
    let second = levels_effect(session);
    let (second_layer, _) = session.doc.project.effect(second).unwrap();
    let (first_layer, _) = session.doc.project.effect(first).unwrap();
    execute(session, "layer.select", &json!({"layer": first_layer.0, "target": first.0})).unwrap();
    harness.run_steps(SETTLE_FRAMES);
    let second_before = levels(&harness, second);

    diag_gamma(&harness);
    let at = harness.get_by_role_and_label(Role::Slider, "Gamma").rect().center();
    harness.event(egui::Event::PointerMoved(at));
    for pressed in [true, false, true, false] {
        harness.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    harness.run_steps(SETTLE_FRAMES);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.get_by_role_and_label(Role::TextInput, "Gamma").type_text("2.5");
    harness.run_steps(2);

    let session = &mut harness.state_mut().session;
    execute(session, "layer.select", &json!({"layer": second_layer.0, "target": second.0})).unwrap();
    harness.run_steps(SETTLE_FRAMES);

    assert_eq!(levels(&harness, first).gamma, 2.5, "the held value landed on the effect it was typed for");
    assert_eq!(levels(&harness, second), second_before, "the newly selected effect is untouched");
}

#[test]
fn replacing_effects_discards_the_old_histogram() {
    let (mut harness, old) = levels_harness("effect.add.levels", json!({"target": "mask"}));
    let old_range = apply_auto(&mut harness, old);

    let session = &mut harness.state_mut().session;
    execute(session, "effect.remove", &json!({"effect": old.0})).unwrap();
    execute(session, "effect.add.fill", &json!({"target": "mask", "value": 0.875})).unwrap();
    let added = execute(session, "effect.add.levels", &json!({"target": "mask"})).unwrap();
    let replacement = LayerId(added["effect"].as_u64().unwrap());
    let expected = sampled_mask_range(session, replacement);

    assert_ne!((old_range.in_low, old_range.in_high), expected, "the replacement reads a constant instead of clouds");
    harness.run_steps(1);

    let edited = apply_auto(&mut harness, replacement);

    assert_eq!((edited.in_low, edited.in_high), expected, "Auto applied the previous effect's histogram");
}

/// The Affects list: the select its row names "Affects", not the Layers channel list
fn affects_list<'a>(harness: &'a Harness<'_, TextureCraftApp>) -> Option<egui_kittest::Node<'a>> {
    harness.query_by_role_and_label(Role::ComboBox, "Affects")
}

/// The segment of the histogram view switch showing `word`
fn display_segment<'a>(harness: &'a Harness<'_, TextureCraftApp>, word: &'a str) -> Option<egui_kittest::Node<'a>> {
    harness.query_by(|node| node.role() == Role::RadioButton && node.label().as_deref() == Some(word))
}

/// A fill layer with a content levels, selected
fn content_levels_harness() -> (Harness<'static, TextureCraftApp>, LayerId) {
    let mut session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    execute(&mut session, "layer.add.fill", &json!({"color": [0.8, 0.3, 0.1]})).unwrap();
    execute(&mut session, "effect.add.levels", &json!({"target": "content"})).unwrap();
    let effect = levels_effect(&session);
    open(session, effect)
}

#[test]
fn a_content_levels_picks_the_channel_it_affects() {
    let (mut harness, effect) = content_levels_harness();
    assert_eq!(levels(&harness, effect).affects, Some(Channel::BaseColor));
    assert!(harness.query_by_label("Blending").is_none(), "levels have no blending");

    for view in ["Colors", "RGB", "R", "G", "B", "Lum"] {
        assert!(display_segment(&harness, view).is_some(), "{view} on the display switch");
    }

    // The display switch only changes the view
    let steps = undo_steps(&harness);
    display_segment(&harness, "R").unwrap().click();
    harness.run_steps(SETTLE_FRAMES);

    assert_eq!(undo_steps(&harness), steps, "a display pick adds no undo step");

    affects_list(&harness).unwrap().click();
    harness.run_steps(SETTLE_FRAMES);

    assert!(
        harness.query_by(|node| node.role() == Role::ListBoxOption && node.label().as_deref() == Some("Normal")).is_none(),
        "levels pass normal maps through"
    );

    harness.get_by(|node| node.role() == Role::ListBoxOption && node.label().as_deref() == Some("Roughness")).click();
    harness.run_steps(REDRAW_FRAMES);

    assert_eq!(levels(&harness, effect).affects, Some(Channel::Roughness));
    assert_eq!(undo_steps(&harness), steps + 1, "a channel pick is one undo step");
    assert!(display_segment(&harness, "Colors").is_none(), "one value: no display choice");
}
