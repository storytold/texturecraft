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

fn has_source(h: &Harness<'_, TextureCraftApp>, text: &str) -> bool {
    let (card, value) = text.split_once(": ").unwrap();
    let row = card_row(h, card).unwrap();
    h.query_all_by_role(Role::Label).any(|node| {
        let data = node.accesskit_node();
        (data.value().as_deref() == Some(value) || data.label().as_deref() == Some(value)) && row.expand(10.0).contains(node.rect().left_center())
    })
}

fn slot_value(h: &Harness<'_, TextureCraftApp>) -> String {
    h.get_by_role_and_label(Role::ComboBox, "Brush material").accesskit_node().value().unwrap()
}

#[test]
fn material_slot_picks_replaces_and_clears_a_simple_material() {
    let mut h = material_section("paint");
    let history = h.state().session.history_labels();
    let enabled = h.state().session.tool.enabled.clone();
    assert_eq!(slot_value(&h), "No material");
    for (name, id) in [("Copper Hammered", "copper_hammered"), ("Steel", "steel")] {
        click_widget(&mut h, Role::ComboBox, "Brush material");
        let picker_tile = |label: &str| {
            let card = h.ctx.layer_id_at(h.get_by_role_and_label(Role::ComboBox, "Brush material").rect().center());
            h.query_all_by_role_and_label(Role::ListItem, label).find(|tile| h.ctx.layer_id_at(tile.rect().center()) != card).map(|tile| tile.rect().center())
        };
        assert!(picker_tile("Iron Rusted").is_none());
        let at = picker_tile(name).unwrap();
        click_at(&mut h, at);
        h.run_steps(SETTLE_FRAMES);
        assert_eq!(slot_value(&h), name);
        assert_eq!(h.state().session.tool.material.as_deref(), Some(id));
        if id == "copper_hammered" {
            assert!(has_source(&h, "Base color: Hammered · procedural"));
        }
    }
    let values = h.state().session.tool.values.clone();
    let row = h.get_by_role_and_label(Role::ComboBox, "Brush material").rect();
    let clear = h.get_all_by_role_and_label(Role::Button, "Clear").find(|node| row.contains(node.rect().center())).unwrap();
    clear.focus();
    h.run_steps(SETTLE_FRAMES);
    h.key_press(egui::Key::Enter);
    h.run_steps(SETTLE_FRAMES);
    assert_eq!(slot_value(&h), "No material");
    assert_eq!(h.state().session.tool.material, None);
    assert_eq!(h.state().session.tool.values, values);
    assert_eq!(h.state().session.tool.enabled, enabled);
    assert_eq!(h.state().session.history_labels(), history);
}

#[test]
fn material_slot_tracks_shelf_picks_and_manual_edits() {
    let mut h = material_section("paint");
    execute(&mut h.state_mut().session, "tool.material", &json!({"material":"cobblestone"})).unwrap();
    h.run_steps(SETTLE_FRAMES);
    assert_eq!(slot_value(&h), "Cobblestone");
    assert!(has_source(&h, "Base color: Cells · procedural"));
    click_in_card(&mut h, "Base color", Role::Button, "Restore defaults");
    assert_eq!(slot_value(&h), "No material");
    assert!(has_source(&h, "Base color: Uniform"));
    execute(&mut h.state_mut().session, "tool.eraser", &json!({})).unwrap();
    h.run_steps(SETTLE_FRAMES);
    assert!(h.query_by_role_and_label(Role::ComboBox, "Brush material").is_none());
}

#[test]
fn material_slot_keeps_a_picked_normal_visible_until_reset() {
    let mut h = material_section("paint");
    execute(&mut h.state_mut().session, "tool.material", &json!({"channel":"normal","value":[1.0,0.5,0.5]})).unwrap();
    execute(&mut h.state_mut().session, "tool.material", &json!({"material":"Steel"})).unwrap();
    h.run_steps(SETTLE_FRAMES);
    assert!(has_source(&h, "Normal: Uniform"));
    click_in_card(&mut h, "Normal", Role::Button, "Restore defaults");
    assert_eq!(tool_value(&h, Channel::Normal), Channel::Normal.default_value());
    assert!(has_source(&h, "Normal: Flat"));
    assert_eq!(slot_value(&h), "No material");
}
