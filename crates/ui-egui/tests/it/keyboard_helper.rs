//! The keyboard helper: holding a modifier over the 3D view lists what the pointer does with it and the current tool

use egui::{Event, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::Tool;
use texturecraft_ui_egui::TextureCraftApp;

/// The brush gestures' key as the window reports it: Cmd on macOS, else Ctrl (with egui's command flag)
const CTRL: Modifiers = if cfg!(target_os = "macos") { Modifiers::MAC_CMD } else { Modifiers { ctrl: true, command: true, ..Modifiers::NONE } };

fn harness() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(128, 32).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);
    let centre = h.state().viewport_rect.center();
    h.hover_at(centre);
    h.run_steps(2);
    h
}

/// The helper card's spoken text while `held` is down, if it shows
fn card(h: &mut Harness<'_, TextureCraftApp>, held: Modifiers) -> Option<String> {
    h.event(Event::ModifiersChanged(held));
    h.run_steps(3);
    // A label's text is its node's value
    let text = h.query_by_label_contains("Keyboard helper:").and_then(|node| node.accesskit_node().value());
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(3);
    text
}

#[test]
fn holding_ctrl_over_the_3d_view_lists_its_brush_gestures_for_brush_tools_only() {
    let mut h = harness();
    assert!(h.query_by_label_contains("Keyboard helper:").is_none(), "nothing is held");

    let brush = card(&mut h, CTRL).expect("the card shows while Ctrl is held");
    assert!(brush.contains("Brush size") && brush.contains("Brush flow"), "{brush}");
    assert!(h.query_by_label_contains("Keyboard helper:").is_none(), "letting go hides it");

    h.state_mut().session.tool.tool = Tool::ColorPicker;
    let picker = card(&mut h, CTRL).unwrap_or_default();
    assert!(!picker.contains("Brush size"), "the color picker has no brush gestures: {picker}");

    h.state_mut().session.tool.tool = Tool::Paint;
    let alt = card(&mut h, Modifiers::ALT).expect("Alt has camera gestures");
    assert!(alt.contains("Orbit") && !alt.contains("Brush size"), "{alt}");

    h.state_mut().ui.prefs.show_keyboard_helper = false;
    assert!(card(&mut h, CTRL).is_none(), "Show keyboard helper off hides the card");
}

#[test]
fn the_card_lists_the_wheel_and_fine_size_gestures_for_brush_tools() {
    let mut h = harness();
    let ctrl = card(&mut h, CTRL).expect("the card shows while Ctrl is held");
    assert!(ctrl.contains("Wheel: Brush size"), "Ctrl+wheel sizes the brush: {ctrl}");
    assert!(ctrl.contains("Shift") && ctrl.contains("fine steps"), "Shift on the size drag is finer: {ctrl}");

    let shift = card(&mut h, Modifiers::SHIFT).expect("Shift has brush gestures");
    assert!(shift.contains("Shift + Wheel: Brush size") && shift.contains("fine steps"), "{shift}");

    h.state_mut().session.tool.tool = Tool::ColorPicker;
    let picker = card(&mut h, CTRL).unwrap_or_default();
    assert!(!picker.contains("Wheel"), "the color picker has no brush to size: {picker}");
}
