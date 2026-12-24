//! The blend mode list of a layer or effect row opens tall enough to read as a whole, picks from its end in one undo step and keeps the tool keys to itself

use egui::Rect;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use texturecraft_engine::core::BlendMode;
use texturecraft_engine::execute;
use texturecraft_ui_egui::TextureCraftApp;

use crate::{BAKE_RESOLUTION, SETTLE_FRAMES, STARTUP_FRAMES, TEXTURE_RESOLUTION, click_widget};

/// A window about as high as a laptop's screen
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 1000.0);

/// A window too low for every mode
const LOW_WINDOW: egui::Vec2 = egui::vec2(1600.0, 600.0);

/// Frames for a turn of the wheel to scroll the list to its end
const SCROLLED_FRAMES: usize = 30;

/// The blend mode fields of the layer and of its effect
const FIELDS: [&str; 2] = ["Blend Mode of Wall", "Blend Mode of Invert"];

/// The app showing the colour channel of a fill layer "Wall" with the effect "Invert", in a window of `size`
fn app(size: egui::Vec2) -> Harness<'static, TextureCraftApp> {
    let mut session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let layer = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.rename", &json!({"layer": layer, "name": "Wall"})).unwrap();
    execute(&mut session, "effect.add.filter", &json!({"target": "content", "filter": "invert", "name": "Invert"})).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": layer})).unwrap();
    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().ui.layer_material_view = false;
    harness.run_steps(STARTUP_FRAMES);
    crate::layers_panel::click_selected_content_thumbnail(&mut harness);
    harness
}

/// The mode the field named `field` shows
fn mode(harness: &Harness<'_, TextureCraftApp>, field: &str) -> Option<String> {
    harness.get_by_role_and_label(Role::ComboBox, field).accesskit_node().value()
}

/// The open list and its options
fn open_list(harness: &Harness<'_, TextureCraftApp>) -> (Rect, Vec<Rect>) {
    let options: Vec<Rect> = harness.get_all_by_role(Role::ListBoxOption).map(|option| option.rect()).collect();
    assert!(options.len() > 1, "the list is open");
    let list = harness.get_all_by_role(Role::ListBox).map(|list| list.rect()).find(|list| list.contains(options[0].center()));
    (list.expect("a list holds the options"), options)
}

/// Whether the last mode lies inside `list`, the open list's box
fn last_mode_shows(harness: &Harness<'_, TextureCraftApp>, list: Rect) -> bool {
    let last = BlendMode::MENU.iter().flatten().next_back().expect("the menu has modes").label();
    harness.query_all_by_role_and_label(Role::ListBoxOption, last).any(|option| list.contains(option.rect().center()))
}

#[test]
fn every_mode_shows_at_once_and_the_last_one_picks_in_one_undo_step() {
    for field in FIELDS {
        let mut harness = app(WINDOW_SIZE);
        let before = mode(&harness, field);
        let steps = harness.state().session.history_labels().len();
        click_widget(&mut harness, Role::ComboBox, field);

        let (list, options) = open_list(&harness);
        assert_eq!(options.len(), BlendMode::MENU.iter().flatten().count(), "{field}: no mode is left out of view");
        for option in &options {
            assert!(list.contains_rect(*option), "{field}: {option:?} lies inside the open list {list:?}");
        }
        assert!(harness.ctx.content_rect().contains_rect(list), "{field}: the list {list:?} stays inside the window");
        let (above, below) = (options[0].top() - list.top(), list.bottom() - options[options.len() - 1].bottom());
        assert!((above - below).abs() < 1.0, "{field}: nothing follows the last mode: {above} above the modes, {below} below");

        let last = options.last().expect("the list has modes").center();
        crate::click_at(&mut harness, last);
        assert_ne!(mode(&harness, field), before, "{field}: the last mode is picked");
        assert_eq!(harness.state().session.history_labels().len(), steps + 1, "{field}: in one undo step");
    }
}

#[test]
fn in_a_low_window_the_list_scrolls_inside_it() {
    let mut harness = app(LOW_WINDOW);
    click_widget(&mut harness, Role::ComboBox, FIELDS[0]);

    let list = open_list(&harness).0;
    assert!(harness.ctx.content_rect().contains_rect(list), "the list {list:?} stays inside the window");
    assert!(!last_mode_shows(&harness, list), "the last mode starts out of view");

    harness.hover_at(list.center());
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -WINDOW_SIZE.y),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Wheel,
    });
    harness.run_steps(SCROLLED_FRAMES);

    let list = open_list(&harness).0;
    assert!(last_mode_shows(&harness, list), "the wheel brings the last mode into view");
}

#[test]
fn an_open_list_keeps_the_tool_keys_and_escape_changes_nothing() {
    let mut harness = app(WINDOW_SIZE);
    let (tool, before) = (harness.state().session.tool.tool, mode(&harness, FIELDS[0]));
    let steps = harness.state().session.history_labels().len();
    click_widget(&mut harness, Role::ComboBox, FIELDS[0]);

    harness.key_press(egui::Key::Num2);
    harness.run_steps(SETTLE_FRAMES);
    assert_eq!(harness.state().session.tool.tool, tool, "the eraser's key stays in the list");

    harness.key_press(egui::Key::Escape);
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.query_all_by_role(Role::ListBoxOption).next().is_none(), "Escape closes the list");
    assert_eq!(mode(&harness, FIELDS[0]), before);
    assert_eq!(harness.state().session.history_labels().len(), steps, "and adds no undo step");
}
