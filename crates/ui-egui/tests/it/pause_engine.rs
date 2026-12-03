//! Pause Engine Computation: the top bar toggle and its Shift+Esc shortcut, usable before a project is open.

use egui::accesskit::Toggled;
use egui::{Event, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::Session;
use texturecraft_ui_egui::TextureCraftApp;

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
