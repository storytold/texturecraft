//! The material controls in Brush and Polygon Fill Properties

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use texturecraft_engine::core::Channel;
use texturecraft_engine::execute;
use texturecraft_ui_egui::TextureCraftApp;

use crate::{BAKE_RESOLUTION, FRAME_SECONDS, PROPERTIES_WINDOW, SETTLE_FRAMES, STARTUP_FRAMES, TEXTURE_RESOLUTION, click_at, click_widget};

/// A second at 60 frames: the Material tab's jump scrolls with egui's scroll animation
const SCROLL_FRAMES: usize = 60;

/// The selected tool's Properties on a paint layer
fn tool_properties(tool: &str) -> Harness<'static, TextureCraftApp> {
    let mut session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    execute(&mut session, "tool.select", &json!({"tool": tool})).unwrap();
    let mut harness = Harness::builder()
        .with_size(PROPERTIES_WINDOW)
        .with_step_dt(FRAME_SECONDS)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// Brush Properties scrolled to its Material section
fn brush_material_section() -> Harness<'static, TextureCraftApp> {
    let mut harness = tool_properties("paint");
    click_widget(&mut harness, Role::Tab, "Material");
    harness.run_steps(SCROLL_FRAMES);
    harness
}

fn tool_value(harness: &Harness<'_, TextureCraftApp>, channel: Channel) -> [f32; 3] {
    harness.state().session.tool.values.get(&channel).copied().unwrap_or(channel.default_value())
}

/// The head row of the card named `card`: the row of its name text, if it shows
fn card_row(harness: &Harness<'_, TextureCraftApp>, card: &str) -> Option<egui::Rect> {
    let named = |node: &egui_kittest::Node<'_>| {
        node.accesskit_node().value().is_some_and(|value| value == card) || node.accesskit_node().label().is_some_and(|label| label == card)
    };
    let name = harness.query_all_by_role(Role::Label).find(named)?.rect();
    let reset = harness
        .query_all_by_role_and_label(Role::Button, "Restore defaults")
        .map(|node| node.rect())
        .find(|rect| rect.center().y >= name.top() && rect.center().y <= name.bottom() + name.height())?;
    Some(name.union(reset))
}

/// Clicks the widget with `role` and `label` on the top row of the card named `card`
fn click_in_card(harness: &mut Harness<'_, TextureCraftApp>, card: &str, role: Role, label: &str) {
    let row = card_row(harness, card).unwrap();
    let at = harness.get_all_by_role_and_label(role, label).map(|node| node.rect().center()).find(|at| row.contains(*at)).unwrap();
    click_at(harness, at);
}

#[test]
fn each_channel_that_is_on_gets_a_card_whose_reset_returns_the_channels_default() {
    let mut harness = brush_material_section();
    let pill_y: Vec<f32> = ["Base color", "Metallic", "Roughness", "Normal", "Height"]
        .into_iter()
        .map(|name| harness.query_by_role_and_label(Role::Button, name).unwrap().rect().center().y)
        .collect();
    assert!(pill_y.iter().all(|y| (*y - pill_y[0]).abs() < 1.0), "default Material pills fit on one row");
    assert!(harness.query_by_role_and_label(Role::ColorWell, "Base color").is_some(), "Base color is a colour bar");
    for gray in ["Metallic", "Roughness", "Height"] {
        assert!(harness.query_by_role_and_label(Role::Slider, gray).is_some(), "{gray} is a gray ramp");
    }
    assert!(card_row(&harness, "Normal").is_some(), "Normal has a card");
    assert!(harness.query_by_role_and_label(Role::Slider, "Normal").is_none(), "the normal paints flat: no value to set");

    execute(&mut harness.state_mut().session, "tool.material", &json!({"channel": "metallic", "value": 0.8})).unwrap();
    harness.run_steps(SETTLE_FRAMES);
    click_in_card(&mut harness, "Metallic", Role::Button, "Restore defaults");

    assert_eq!(tool_value(&harness, Channel::Metallic), Channel::Metallic.default_value(), "⟲ goes back to the channel's default");

    click_widget(&mut harness, Role::Button, "Metallic");

    assert!(!harness.state().session.tool.enabled.contains(&Channel::Metallic), "off in the strip, the brush stops painting Metallic");
    assert!(card_row(&harness, "Metallic").is_none(), "a channel that is off has no card");

    click_widget(&mut harness, Role::Button, "Height");
    assert!(!harness.state().session.tool.enabled.contains(&Channel::Height), "the full accessible Height label activates its compact pill");
    assert!(harness.query_by_role_and_label(Role::Slider, "Height").is_none(), "turning Height off removes its card");
}

#[test]
fn the_brush_base_color_opens_a_titled_window_and_restores_its_opening_color() {
    let mut harness = brush_material_section();
    let channel = Channel::BaseColor;
    let opening = [0.0, 0.0, 1.0];
    execute(&mut harness.state_mut().session, "tool.material", &json!({"channel": channel.id(), "color": opening})).unwrap();
    harness.run_steps(SETTLE_FRAMES);

    click_widget(&mut harness, Role::ColorWell, "Base color");
    assert!(harness.query_by_role_and_label(Role::Heading, "Base color").is_some(), "the picker shows its window title");
    assert!(harness.query_all_by_role(Role::ComboBox).any(|node| node.accesskit_node().value().as_deref() == Some("HSV")), "the window labels its model HSV");
    assert!(harness.query_by_role_and_label(Role::Image, "New color").is_some(), "the window shows the comparison swatch");

    click_widget(&mut harness, Role::TextInput, "Hex color");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("FF0000".into()));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(SETTLE_FRAMES);
    assert_eq!(tool_value(&harness, channel), [1.0, 0.0, 0.0], "the picker edits the brush color");

    click_widget(&mut harness, Role::Button, "Restore current color");
    assert_eq!(tool_value(&harness, channel), opening, "the swatch restores the color this window opened on");

    let dialog = harness.get_by_role(Role::Dialog).rect();
    let close = harness
        .query_all_by_role_and_label(Role::Button, "Close")
        .map(|button| button.rect().center())
        .find(|at| dialog.contains(*at))
        .expect("the picker window has a Close action");
    click_at(&mut harness, close);
    assert!(harness.query_by_role_and_label(Role::TextInput, "Hex color").is_none(), "the title-bar Close action dismisses the picker");
    assert_eq!(tool_value(&harness, channel), opening);
}

#[test]
fn the_polygon_fill_base_color_opens_an_anchored_picker() {
    let mut harness = tool_properties("polygonFill");

    click_widget(&mut harness, Role::ColorWell, "Base color");

    assert!(harness.query_by_role_and_label(Role::TextInput, "Hex color").is_some(), "the swatch opens the color picker");
    assert!(harness.query_by_role_and_label(Role::Heading, "Base color").is_none(), "the picker has no floating window title");
}
