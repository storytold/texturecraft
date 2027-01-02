//! Ctrl+C, Ctrl+X and Ctrl+V on a layer clicked in the stack. The desktop and web shells deliver
//! these keys as clipboard events, not key presses, so the tests send those events.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_engine::core::LayerId;
use texturecraft_ui_egui::TextureCraftApp;

/// The sample session with its selected layer clicked in the stack, and that layer.
fn harness() -> (Harness<'static, TextureCraftApp>, LayerId) {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.run_steps(4);
    let layer = h.state().session.selected_layer().unwrap();
    let name = h.state().session.doc.project.layers[&layer].name.clone();
    super::layer_row(&h, &name).click();
    h.run_steps(3);
    (h, layer)
}

fn count(h: &Harness<'_, TextureCraftApp>) -> usize {
    h.state().session.doc.project.layers.len()
}

/// egui-winit reports Shift+Delete and Shift+Insert as Cut and Paste with Shift held on Windows only; elsewhere they
/// arrive as key events that the keymap's own bindings take. The test drives the Windows form on every OS.
#[test]
fn shift_delete_cuts_and_shift_insert_pastes() {
    let (mut h, layer) = harness();
    let before = count(&h);
    h.event_modifiers(egui::Event::Cut, egui::Modifiers::SHIFT);
    h.run_steps(3);
    assert!(!h.state().session.doc.project.layers.contains_key(&layer), "Shift+Delete cuts the layer");
    h.event_modifiers(egui::Event::Paste("Layer".into()), egui::Modifiers::SHIFT);
    h.run_steps(3);
    assert_eq!(count(&h), before, "Shift+Insert pastes it back");
}

#[test]
fn a_binding_on_shift_insert_runs_instead_of_the_paste() {
    let (mut h, _) = harness();
    let before = count(&h);
    h.event(egui::Event::Copy);
    h.run_steps(3);
    assert!(h.state().session.clipboard.is_some(), "there is something to paste");
    h.state_mut().ui.keymap.insert("ui.layout.3d".into(), "Shift+Insert".into());
    h.run_steps(2);
    h.event_modifiers(egui::Event::Paste("Layer".into()), egui::Modifiers::SHIFT);
    h.run_steps(3);
    assert_eq!(h.state().ui.layout, texturecraft_ui_egui::state::ViewLayout::Only3D, "the shortcut ran");
    assert_eq!(count(&h), before, "and nothing was pasted");
}

#[test]
fn ctrl_c_then_ctrl_v_pastes_a_copy() {
    let (mut h, _) = harness();
    let before = count(&h);
    h.event(egui::Event::Copy);
    h.run_steps(3);
    assert!(h.state().session.clipboard.is_some(), "Ctrl+C copies the layer");
    // The shell sends the system clipboard's text with the paste; Ctrl+C put the layer name there.
    h.event(egui::Event::Paste("Layer".into()));
    h.run_steps(3);
    assert!(count(&h) > before, "Ctrl+V pastes the layer");
}

#[test]
fn content_clipboard_shortcuts_paste_into_the_chosen_layer_without_creating_a_layer() {
    use serde_json::json;
    use texturecraft_engine::core::EffectKind;

    let (mut h, _) = harness();
    let source = h.state_mut().run("layer.add.fill", json!({"name": "Clipboard source"})).unwrap()["layer"].as_u64().unwrap();
    h.state_mut().run("effect.add.filter", json!({"layer": source, "target": "content", "filter": "invert"})).unwrap();
    let target = h.state_mut().run("layer.add.fill", json!({"name": "Clipboard target"})).unwrap()["layer"].as_u64().unwrap();
    h.run_steps(3);
    let before = count(&h);

    let mut modifiers = egui::Modifiers::COMMAND;
    if cfg!(target_os = "macos") {
        modifiers.alt = true;
    } else {
        modifiers.shift = true;
    }
    super::layer_row(&h, "Clipboard source").click();
    h.run_steps(3);
    h.event_modifiers(egui::Event::Copy, modifiers);
    h.run_steps(3);
    assert!(h.state().session.has_copied_layer_content());
    assert!(h.state().session.clipboard.is_none(), "content copy keeps a separate clipboard");

    super::layer_row(&h, "Clipboard target").click();
    h.run_steps(3);
    h.event_modifiers(egui::Event::Paste("Clipboard source".into()), modifiers);
    h.run_steps(3);
    let layer = h.state().session.doc.project.layer(LayerId(target)).unwrap();
    assert_eq!(layer.name, "Clipboard target");
    assert!(matches!(layer.content_effects.as_slice(), [effect] if matches!(effect.kind, EffectKind::Filter(_))));
    assert_eq!(count(&h), before);
}

#[test]
fn layer_menu_copies_and_pastes_content_without_replacing_the_target_layer() {
    use serde_json::json;
    use texturecraft_engine::core::EffectKind;

    let (mut h, source) = harness();
    let source_name = h.state().session.doc.project.layers[&source].name.clone();
    h.state_mut().run("effect.add.filter", json!({"layer": source.0, "target": "content", "filter": "invert"})).unwrap();
    let target = h.state_mut().run("layer.add.fill", json!({"name": "Content target"})).unwrap()["layer"].as_u64().unwrap();
    h.run_steps(3);

    super::layer_row(&h, &source_name).click_secondary();
    h.run_steps(3);
    h.get_by_label("Copy paint and effects only").click();
    h.run_steps(3);
    assert!(h.state().session.has_copied_layer_content());

    super::layer_row(&h, "Content target").click_secondary();
    h.run_steps(3);
    h.get_by_label("Paste paint and effects only").click();
    h.run_steps(3);

    let target = h.state().session.doc.project.layer(texturecraft_engine::core::LayerId(target)).unwrap();
    assert_eq!(target.name, "Content target");
    assert!(matches!(target.content_effects.as_slice(), [effect] if matches!(effect.kind, EffectKind::Filter(_))));
}

#[test]
fn layer_shortcuts_act_on_a_selected_effect() {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let id = |v: serde_json::Value, key: &str| LayerId(v[key].as_u64().unwrap());
    let layer = id(texturecraft_engine::execute(&mut session, "layer.add.fill", &serde_json::Value::Null).unwrap(), "layer");
    let p = serde_json::json!({"target": "content", "filter": "invert"});
    let effect = id(texturecraft_engine::execute(&mut session, "effect.add.filter", &p).unwrap(), "effect");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.run_steps(4);
    let effects = |h: &Harness<'_, TextureCraftApp>| h.state().session.doc.project.layers.get(&layer).map(|l| l.content_effects.len());
    h.event(egui::Event::Copy);
    h.run_steps(3);
    assert_eq!(h.state().session.clipboard.as_ref().map(|(_, id)| *id), Some(effect), "Ctrl+C copies the selected effect");
    h.event(egui::Event::Paste("Fill".into()));
    h.run_steps(3);
    assert_eq!(effects(&h), Some(2), "Ctrl+V pastes it above");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::D);
    h.run_steps(3);
    assert_eq!(effects(&h), Some(3), "Ctrl+D duplicates the effect");
    h.key_press(egui::Key::Delete);
    h.run_steps(3);
    assert_eq!(effects(&h), Some(2), "Delete removes the effect, not its layer");
}
