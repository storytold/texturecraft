//! The paint tools' Properties right-click menu: each Create … preset… row names a preset and saves it as its kind

use egui::{Key, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};
use texturecraft_engine::brush_preset_cmds::PresetKind;
use texturecraft_ui_egui::TextureCraftApp;

const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 960.0);
const STARTUP_FRAMES: usize = 4;
const SETTLE_FRAMES: usize = 3;

fn app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    // In memory only: the test must not write to the data folder
    harness.state_mut().session.brush_presets = Default::default();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// Right-clicks the Properties page and picks `row`, leaving its name field focused
fn open_prompt(harness: &mut Harness<'_, TextureCraftApp>, row: &str) {
    harness.get_by_role_and_label(Role::Button, "Parameters").scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
    harness.get_by_role_and_label(Role::Button, "Parameters").click_secondary();
    harness.run_steps(SETTLE_FRAMES);
    harness.get_by_role_and_label(Role::Button, row).click();
    harness.run_steps(SETTLE_FRAMES);
}

fn saved_kind(harness: &Harness<'_, TextureCraftApp>, name: &str) -> Option<PresetKind> {
    harness.state().session.brush_presets.list.iter().find(|preset| preset.name == name).map(|preset| preset.kind)
}

#[test]
fn each_create_row_saves_its_kind_under_the_typed_name() {
    let mut harness = app();
    for (row, field, name, kind) in [
        ("Create tool preset…", "Tool preset name", "Whole tool", PresetKind::Tool),
        ("Create material preset…", "Material preset name", "Just material", PresetKind::Material),
        ("Create brush preset…", "Brush preset name", "Just brush", PresetKind::Brush),
    ] {
        open_prompt(&mut harness, row);
        harness.get_by_role_and_label(Role::TextInput, field).type_text(name);
        harness.run_steps(SETTLE_FRAMES);
        harness.get_by_role_and_label(Role::Button, "Save").click();
        harness.run_steps(SETTLE_FRAMES);

        assert_eq!(saved_kind(&harness, name), Some(kind), "{row}");
        assert!(harness.query_by_role_and_label(Role::Button, "Save").is_none(), "the menu closes once saved");
    }
}

#[test]
fn the_name_field_keeps_tool_keys_and_escape_closes_only_the_prompt() {
    let mut harness = app();
    let size = harness.state().session.tool.brush.size;
    open_prompt(&mut harness, "Create brush preset…");

    for key in [Key::OpenBracket, Key::CloseBracket] {
        harness.key_press(key);
        harness.run_steps(SETTLE_FRAMES);
    }
    assert_eq!(harness.state().session.tool.brush.size, size, "the brush size keys type into the field");

    harness.key_press(Key::Escape);
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.query_by_role_and_label(Role::TextInput, "Brush preset name").is_none());
    assert!(harness.state().session.brush_presets.list.is_empty(), "nothing saved");
    assert!(harness.query_by_role_and_label(Role::Button, "Parameters").is_some(), "Properties stays");
}

#[test]
fn the_keyboard_opens_the_menu_on_a_focused_control_and_gives_the_focus_back() {
    let mut harness = app();
    harness.get_by_role_and_label(Role::Button, "Parameters").scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
    harness.get_by_role_and_label(Role::Button, "Parameters").focus();
    harness.run_steps(SETTLE_FRAMES);

    harness.key_press_modifiers(egui::Modifiers::SHIFT, Key::F10);
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.get_by_role_and_label(Role::Button, "Create tool preset…").is_focused(), "Shift+F10 opens the menu on its first row");

    harness.key_press(Key::Enter);
    harness.run_steps(SETTLE_FRAMES);
    harness.get_by_role_and_label(Role::TextInput, "Tool preset name").type_text("Keyed");
    harness.run_steps(SETTLE_FRAMES);
    harness.key_press(Key::Enter);
    harness.run_steps(SETTLE_FRAMES);

    assert_eq!(saved_kind(&harness, "Keyed"), Some(PresetKind::Tool));
    assert!(harness.get_by_role_and_label(Role::Button, "Parameters").is_focused(), "the focus goes back to the control");

    harness.key_press(Key::Menu);
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.query_by_role_and_label(Role::Button, "Create material preset…").is_some(), "the Menu key opens it too");
}

#[test]
fn saving_a_preset_announces_it() {
    let mut harness = app();
    open_prompt(&mut harness, "Create tool preset…");
    harness.get_by_role_and_label(Role::TextInput, "Tool preset name").type_text("Spoken");
    harness.run_steps(SETTLE_FRAMES);

    harness.get_by_role_and_label(Role::Button, "Save").click();
    harness.run_steps(SETTLE_FRAMES);

    let announced = harness.query_all(by().label_contains("Saved Spoken")).any(|node| node.accesskit_node().live() == egui::accesskit::Live::Polite);
    assert!(announced, "the saved preset's name is read out through a live region");
}
