//! A brush tool's Material section: the fill layer's channel pills, then a card per channel that is on with the value the brush paints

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

/// `tool`'s Properties scrolled to its Material section
fn material_section(tool: &str) -> Harness<'static, TextureCraftApp> {
    let mut session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    execute(&mut session, "tool.select", &json!({"tool": tool})).unwrap();
    let mut harness = Harness::builder()
        .with_size(PROPERTIES_WINDOW)
        .with_step_dt(FRAME_SECONDS)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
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
    let mut harness = material_section("paint");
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

    click_widget(&mut harness, Role::Button, "Metal");

    assert!(!harness.state().session.tool.enabled.contains(&Channel::Metallic), "off in the strip, the brush stops painting Metallic");
    assert!(card_row(&harness, "Metallic").is_none(), "a channel that is off has no card");
}

#[test]
fn a_renamed_user_channels_pill_shows_its_custom_name() {
    let mut harness = material_section("paint");
    let session = &mut harness.state_mut().session;
    let ts = session.ts();
    // Room for its pill: a sixth one doesn't fit the panel in builds with the interface font.
    execute(session, "textureSet.channel.remove", &json!({"ts": ts, "channel": "height"})).unwrap();
    execute(session, "textureSet.channel.add", &json!({"ts": ts, "channel": "user0"})).unwrap();
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.query_by_role_and_label(Role::Button, "User0").is_some(), "without a custom name the pill has the built-in one");

    execute(&mut harness.state_mut().session, "textureSet.renameChannel", &json!({"ts": ts, "channel": "user0", "name": "Wear"})).unwrap();
    harness.run_steps(SETTLE_FRAMES);

    assert!(harness.query_by_role_and_label(Role::Button, "User0").is_none());
    assert!(harness.query_by_role_and_label(Role::Button, "Metal").is_some(), "built-in channels keep their short names");
    let was_on = harness.state().session.tool.enabled.contains(&Channel::User0);
    click_widget(&mut harness, Role::Button, "Wear");
    assert_ne!(harness.state().session.tool.enabled.contains(&Channel::User0), was_on, "the renamed pill still switches its own channel");
}
