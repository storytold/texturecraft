//! Pause Engine Computation: the top bar toggle and its Shift+Esc shortcut, usable before a project is open.

use egui::accesskit::Toggled;
use egui::{Event, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use texturecraft_engine::Session;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::control::handle;

/// The top bar toggle's name: the action and its shortcut
const PAUSE: &str = "Pause Engine Computation (Shift+Esc)";

fn toggled(h: &Harness<'_, TextureCraftApp>) -> Option<Toggled> {
    h.get_by_role_and_label(Role::Button, PAUSE).accesskit_node().toggled()
}

#[test]
fn shift_escape_and_the_top_bar_toggle_pause_the_engine_on_the_blank_screen() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, Session::closed().unwrap()));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);
    assert!(!h.get_by_role_and_label(Role::Button, PAUSE).accesskit_node().is_disabled(), "the toggle works without a project");
    assert_eq!(toggled(&h), Some(Toggled::False));

    h.event(Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::SHIFT });
    h.run_steps(3);
    assert!(h.state().ui.engine_paused, "Shift+Esc pauses");
    assert_eq!(toggled(&h), Some(Toggled::True), "the toggle shows the paused state");

    h.get_by_role_and_label(Role::Button, PAUSE).click();
    h.run_steps(3);
    assert!(!h.state().ui.engine_paused, "the toggle resumes");
}

/// The pause holds through `ui.set`, reads back through `ui.inspect`, reaches the session's commands, and a new project
/// computes again
#[test]
fn the_pause_survives_ui_set_but_ends_with_a_new_project() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, Session::closed().unwrap()));
    let ctx = h.ctx.clone();
    let call = |h: &mut Harness<'_, TextureCraftApp>, method: &str, params: Value| {
        let reply = handle(h.state_mut(), &ctx, method, &params);
        assert_eq!(reply["ok"], true, "{method}: {reply}");
        reply
    };
    call(&mut h, "command.run", json!({"id": "project.new", "params": {"mesh": "cube", "resolution": 128}}));
    call(&mut h, "ui.menu.invoke", json!({"id": "ui.pauseEngine"}));
    call(&mut h, "ui.set", json!({"hide_ui": true}));
    assert_eq!(call(&mut h, "ui.inspect", json!({}))["result"]["enginePaused"], true, "ui.set keeps the pause");
    assert!(h.state().session.engine_paused, "commands see the pause");

    call(&mut h, "command.run", json!({"id": "project.new", "params": {"mesh": "cube", "resolution": 128}}));
    assert_eq!(call(&mut h, "ui.inspect", json!({}))["result"]["enginePaused"], false, "a new project computes again");
}
