//! The status bar keeps the project's last warning or error, and failed commands reach the Log

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, Queryable};
use serde_json::json;
use texturecraft_engine::LogLevel;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::Panel;

fn harness() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.run_steps(4);
    h
}

/// Anywhere in the window, the status bar's plain last-message line included
fn shown(h: &Harness<'_, TextureCraftApp>, message: &str) -> bool {
    h.query_all_by_label_contains(message).next().is_some()
}

/// As the status bar's kept notice, the button that opens the Log
fn kept(h: &Harness<'_, TextureCraftApp>, message: &str) -> bool {
    h.query(By::new().role(Role::Button).label_contains(message)).is_some()
}

#[test]
fn status_bar_keeps_last_warning() {
    let mut h = harness();
    h.state_mut().session.log.warn("Test", "Quokka warning");
    h.run_steps(2);
    assert!(kept(&h, "Quokka warning"), "the warning shows in the status bar");
    assert_eq!(h.query_all_by_label_contains("Quokka warning").count(), 1, "and only once");

    // Information does not replace it; a newer error does
    h.state_mut().session.log.info("Test", "Quokka info");
    h.run_steps(2);
    assert!(kept(&h, "Quokka warning") && !kept(&h, "Quokka info"));
    h.state_mut().session.log.error("Test", "Quokka error");
    h.run_steps(2);
    assert!(kept(&h, "Quokka error") && !shown(&h, "Quokka warning"));

    // A click opens the Log
    h.get(By::new().role(Role::Button).label_contains("Quokka error")).click();
    h.run_steps(2);
    let ui = &h.state().ui;
    assert!(ui.rail_panel == Some(Panel::Log) || ui.dock.is_open(Panel::Log), "the Log opened");

    // Another project starts without it
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, "file.close");
    h.run_steps(4);
    assert!(!shown(&h, "Quokka error"));
}

#[test]
fn failed_command_goes_to_log() {
    let mut h = harness();
    let before = h.state().session.log.entries().len();
    for _ in 0..3 {
        assert!(h.state_mut().run("layer.select", json!({"layer": 987_654})).is_none(), "the command fails");
    }
    let failures: Vec<String> = h.state().session.log.entries()[before..]
        .iter()
        .filter(|entry| entry.level == LogLevel::Error && entry.source == "layer.select")
        .map(|entry| entry.message.clone())
        .collect();
    assert_eq!(failures.len(), 1, "a repeated failure is logged once");
    h.run_steps(2);
    assert!(kept(&h, &failures[0]), "and kept in the status bar");
}
