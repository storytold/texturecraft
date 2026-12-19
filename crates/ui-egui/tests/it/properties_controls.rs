//! The brush rows in Properties keep their controls as they were before the move onto the shared components: on/off
//! settings are switches, the Angle fade rows carry a dial, an angle reads with its sign against the number and a percent
//! as the bare number

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::paint::BrushSettings;
use texturecraft_ui_egui::TextureCraftApp;

/// A window tall enough for the brush's bands, which are scrolled to where they are not
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 960.0);

/// Frames for the first layout and fonts to settle, and for a scroll or click to land
const STARTUP_FRAMES: usize = 4;
const SETTLE_FRAMES: usize = 3;

/// The app showing the brush in Properties, its angle and fades away from zero so their values read with digits
fn app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));

    // The labels below are English; a first run would speak the system's language
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().session.tool.brush = BrushSettings { angle: 45.0, backface_culling: true, angle_fade: (30.0, 60.0), ..BrushSettings::default() };
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// The rightmost node with `role` named `label`: Properties stands right of the top bar, which repeats some names
fn rightmost<'tree>(harness: &'tree Harness<'_, TextureCraftApp>, role: egui::Role, label: &str) -> Option<egui_kittest::Node<'tree>> {
    harness
        .query_all_by_role(role)
        .filter(|node| node.accesskit_node().label().as_deref() == Some(label))
        .max_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
}

/// Scrolls the band titled `title` into view: Properties shows only what is in view
fn show_band(harness: &mut Harness<'_, TextureCraftApp>, title: &str) {
    rightmost(harness, egui::Role::Button, title).unwrap_or_else(|| panic!("no {title} band")).scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
}

/// What the field named `label` reads: its value text
fn value_text(harness: &Harness<'_, TextureCraftApp>, label: &str) -> String {
    let field = rightmost(harness, egui::Role::SpinButton, label).unwrap_or_else(|| panic!("no {label} value"));
    field.accesskit_node().value().unwrap_or_default().to_string()
}

#[test]
fn on_off_brush_settings_are_switches() {
    let mut harness = app();

    show_band(&mut harness, "Orientation");
    assert!(rightmost(&harness, egui::Role::Switch, "Follow Path").is_some(), "Follow Path is a switch");
    assert!(rightmost(&harness, egui::Role::CheckBox, "Follow Path").is_none(), "Follow Path is no check box");

    show_band(&mut harness, "Projection");
    assert!(rightmost(&harness, egui::Role::Switch, "Backface culling").is_some(), "Backface culling is a switch");
    assert!(rightmost(&harness, egui::Role::CheckBox, "Backface culling").is_none(), "Backface culling is no check box");
}

#[test]
fn each_angle_fade_row_has_a_dial_that_sets_it() {
    let mut harness = app();
    show_band(&mut harness, "Projection");

    for label in ["Angle fade from", "Angle fade to"] {
        let dial = format!("{label} dial");
        assert!(rightmost(&harness, egui::Role::Slider, &dial).is_some(), "{label} has a dial beside its slider");
        let track = rightmost(&harness, egui::Role::Slider, label).expect("fade track").rect();
        let dial = rightmost(&harness, egui::Role::Slider, &dial).expect("fade dial").rect();
        let number = rightmost(&harness, egui::Role::SpinButton, label).expect("fade value").rect();
        assert!(track.right() <= dial.left() && dial.right() <= number.left(), "{label}: {track:?} {dial:?} {number:?}");
    }

    // A step on the dial moves the fade it stands beside
    let before = harness.state().session.tool.brush.angle_fade;
    rightmost(&harness, egui::Role::Slider, "Angle fade from dial").unwrap_or_else(|| panic!("no dial")).focus();
    harness.run_steps(SETTLE_FRAMES);
    harness.key_press(egui::Key::ArrowUp);
    harness.run_steps(SETTLE_FRAMES);
    let after = harness.state().session.tool.brush.angle_fade;
    assert_ne!(after.0, before.0, "the dial changed Angle fade from");
    assert_eq!(after.1, before.1, "the dial left Angle fade to alone");
}

#[test]
fn an_angle_reads_with_its_sign_and_a_percent_as_the_number() {
    let mut harness = app();

    show_band(&mut harness, "Orientation");
    let angle = value_text(&harness, "Angle");
    assert!(angle.contains('°') && !angle.contains(" °"), "the angle's sign stands against its number: {angle:?}");

    show_band(&mut harness, "Opacity");
    let flow = value_text(&harness, "Flow");
    assert!(!flow.is_empty() && !flow.contains('%'), "Flow reads as the bare number: {flow:?}");
}
