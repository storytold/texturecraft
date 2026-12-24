//! The shortcut list uses the reference's action names and default keys; the menus keep their own texts.

use egui::{Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::keymap::{NOT_AVAILABLE_ACTIONS, REFERENCE_ACTIONS, bindings};

fn harness() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);
    h
}

/// Edit ▸ Settings, as the menu item opens it.
fn open_settings(h: &mut Harness<'static, TextureCraftApp>) {
    let ctx = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.menu.invoke", &json!({"id": "ui.settings"}));
    assert_eq!(reply["ok"], true, "{reply}");
    h.run_steps(4);
}

/// Settings ▸ Shortcuts ▸ Edit Shortcuts…: the shortcuts dialog over the Settings window.
fn open_shortcuts_dialog(h: &mut Harness<'static, TextureCraftApp>) {
    open_settings(h);
    // The Settings pages are the rows of its section list
    h.get_by_role_and_label(Role::ListItem, "Shortcuts").click();
    h.run_steps(4);
    h.get_by_role_and_label(Role::Button, "Edit Shortcuts...").click();
    h.run_steps(4);
}

#[test]
fn the_settings_page_lists_full_shortcut_names_and_current_keys() {
    let mut h = harness();
    open_settings(&mut h);
    h.get_by_role_and_label(Role::ListItem, "Shortcuts").click();
    h.run_steps(4);

    assert!(h.query_by_label("Toggle transform handles").is_some());
    assert!(h.query_by_label("Move with transform handles").is_some());
    assert!(h.query_by_label("Q").is_some());
    assert!(h.query_by_label("W").is_some());
    assert!(h.query_by_role_and_label(Role::Button, "Edit Shortcuts...").is_some());
    assert!(h.query_by_role_and_label(Role::Window, "Keyboard Shortcuts").is_none());
}

#[test]
fn the_settings_reference_aligns_platform_shortcuts_with_their_actions() {
    use egui::os::OperatingSystem;

    for (os, undo, save) in [(OperatingSystem::Windows, "Ctrl+Z", "Ctrl+S"), (OperatingSystem::Mac, "⌘Z", "⌘S")] {
        let mut h = harness();
        h.ctx.set_os(os);
        open_settings(&mut h);
        h.get_by_role_and_label(Role::ListItem, "Shortcuts").click();
        h.run_steps(6);

        let shortcut_cell = |action, binding| {
            h.query_all_by_label(action)
                .find_map(|node| {
                    let action = node.rect();
                    h.query_all_by_label(binding).map(|node| node.rect()).find(|key| action.y_range().intersects(key.y_range()) && key.left() > action.right())
                })
                .unwrap_or_else(|| panic!("{os:?}: the {binding} reference is beside {action}"))
        };
        let undo = shortcut_cell("Undo", undo);
        let save = shortcut_cell("Save project", save);
        assert!((undo.left() - save.left()).abs() <= 1.0, "{os:?}: shortcut labels share one column, {undo:?} and {save:?}");
    }
}

#[test]
fn the_settings_reference_lists_all_effective_bindings() {
    let mut h = harness();
    h.state_mut().ui.keymap.insert("file.save".into(), "F7\nF8".into());
    open_settings(&mut h);
    h.get_by_role_and_label(Role::ListItem, "Shortcuts").click();
    h.run_steps(4);

    let row = h.get_by_label("Save project").rect();
    let key = |binding| {
        h.query_all_by_label(binding)
            .map(|node| node.rect())
            .find(|key| row.y_range().intersects(key.y_range()) && key.left() > row.right())
            .unwrap_or_else(|| panic!("{binding} belongs to the Save project row"))
    };
    assert!(key("F7").right() <= key("F8").left(), "the two effective bindings appear in order");
    assert!(h.query_by_label("Ctrl+1").is_some(), "fixed reference rows keep their documented key");
}

#[test]
fn the_settings_reference_keeps_an_accessible_compact_unassigned_cell() {
    let mut h = harness();
    h.state_mut().ui.keymap.insert("edit.undo".into(), String::new());
    h.state_mut().ui.keymap.insert("edit.redo".into(), "F7".into());
    open_settings(&mut h);
    h.get_by_role_and_label(Role::ListItem, "Shortcuts").click();
    h.run_steps(4);

    let (action, key) = h
        .query_all_by_label("Undo")
        .find_map(|node| {
            let action = node.rect();
            h.query_all_by_label("Unassigned")
                .map(|node| node.rect())
                .find(|key| key.y_range().intersects(action.y_range()) && key.left() > action.right())
                .map(|key| (action, key))
        })
        .expect("the empty Undo shortcut is still exposed as Unassigned");
    assert!(key.width() < action.width(), "the unassigned cell displays a compact placeholder: {key:?}");
    let redo = h
        .query_all_by_label("Redo")
        .map(|node| node.rect())
        .find(|row| h.query_all_by_label("F7").any(|node| row.y_range().intersects(node.rect().y_range()) && node.rect().left() > row.right()))
        .expect("the assigned Redo shortcut remains paired with its action");
    assert!(redo.bottom() <= action.top(), "the assigned Redo action precedes unassigned Undo");
}

#[test]
fn help_shortcuts_opens_the_in_page_reference() {
    let mut h = harness();
    let ctx = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.menu.invoke", &json!({"id": "ui.help.shortcuts"}));
    assert_eq!(reply["ok"], true, "{reply}");
    h.run_steps(4);

    assert!(h.query_by_label("Toggle transform handles").is_some());
    assert!(h.query_by_role_and_label(Role::Button, "Edit Shortcuts...").is_some());
    assert!(h.query_by_role_and_label(Role::Window, "Keyboard Shortcuts").is_none());
}

/// Types `query` into the dialog's search field in place of what it held.
fn search(h: &mut Harness<'static, TextureCraftApp>, query: &str) {
    h.get_by_label("Search:").click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(1);
    h.get_by_label("Search:").type_text(query);
    h.run_steps(3);
}

/// Picks `area` in the dialog's Show select: the fixed rows are listed under their own area, Fixed Keys.
fn show_area(h: &mut Harness<'static, TextureCraftApp>, area: &str) {
    let select =
        h.get_all_by_role(Role::ComboBox).rfind(|node| node.accesskit_node().label().as_deref() == Some("Show:")).expect("the dialog's Show: select").rect();
    crate::click_at(h, select.center());
    h.get_by_role_and_label(Role::ListBoxOption, area).click();
    h.run_steps(3);
}

fn draft_shortcut(h: &Harness<'static, TextureCraftApp>, id: &str) -> Option<String> {
    h.state().ui.windows.settings_draft.as_ref().and_then(|draft| draft.keymap.get(id).cloned())
}

#[test]
fn no_two_default_shortcuts_are_the_same() {
    // A panel scope's key wins over the app scope's inside that panel (F2 renames a template on Output templates), so
    // defaults are compared within one scope
    let scope_of = |id: &str| texturecraft_ui_egui::menus::CATALOG.iter().find(|item| item.id == id).and_then(|item| item.scope);
    let mut seen = std::collections::BTreeMap::new();
    for b in bindings() {
        if let Some(key) = b.default {
            assert_eq!(seen.insert((scope_of(b.id), key), b.id), None, "{key} is the default of {} and another item in its scope", b.id);
        }
    }
    for (_, row) in &NOT_AVAILABLE_ACTIONS {
        if let Some(key) = row.default {
            assert_eq!(seen.insert((None, key), row.id), None, "{key} is reserved for {} and another item", row.label);
        }
    }
}

#[test]
fn the_settings_page_disables_editing_shortcuts_for_unavailable_actions() {
    let mut h = harness();
    open_shortcuts_dialog(&mut h);
    show_area(&mut h, "Fixed Keys");
    for row in NOT_AVAILABLE_ACTIONS.iter().map(|(_, row)| row).chain(&REFERENCE_ACTIONS) {
        let action = row.label;
        search(&mut h, action);

        // A fixed row is named "action: keys" and has no shortcut cell to record into
        let named = format!("{action}:");
        assert!(h.query_by(move |node| node.label().is_some_and(|label| label.starts_with(named.as_str()))).is_some(), "{action} is listed");
        assert!(h.query_by_label(&format!("Add a shortcut to {action}")).is_none(), "{action} has no function yet, so it takes no shortcut");
    }
}

#[test]
fn a_key_listed_for_a_missing_function_is_reported_as_shared() {
    let mut h = harness();
    open_settings(&mut h);
    assert!(!h.get_by_role_and_label(Role::Button, "OK").accesskit_node().is_disabled(), "the stored shortcuts share no key");

    h.state_mut().ui.windows.settings_draft.as_mut().unwrap().keymap.insert("window.toggle_panels".into(), "Space".into());
    h.run_steps(4);

    assert!(h.get_by_role_and_label(Role::Button, "OK").accesskit_node().is_disabled(), "Space is Toggle animation's");
}

#[test]
fn a_shortcut_shared_with_another_command_is_marked_in_the_dialog() {
    let mut h = harness();
    // Undo's default key
    h.state_mut().ui.keymap.insert("file.save".into(), "Ctrl+Z".into());
    open_shortcuts_dialog(&mut h);
    search(&mut h, "Save project");

    let marked = |h: &Harness<'static, TextureCraftApp>| {
        h.query_all_by(|node| node.label().is_some_and(|label| label.contains("Save project")))
            .any(|node| node.accesskit_node().description().is_some_and(|text| text.contains("Shares a shortcut")))
    };
    assert!(marked(&h), "Save project's row says it shares Undo's key");
}

#[test]
fn recording_shift_escape_warns_that_the_key_is_reserved() {
    let mut h = harness();
    open_shortcuts_dialog(&mut h);
    search(&mut h, "Save project");

    // Save project holds its one shortcut, so a click on its chip records over it
    h.get_by(|node| node.role() == Role::Button && node.label().is_some_and(|label| label.starts_with("Save project: "))).click();
    h.run_steps(3);
    h.key_press_modifiers(Modifiers::SHIFT, Key::Escape);
    h.run_steps(4);

    assert!(h.query_by_label_contains("Reserved for Pause Engine Computation").is_some(), "the dialog says whose key it is");
    assert_eq!(draft_shortcut(&h, "file.save"), None, "Save project keeps its shortcut");
}

#[test]
fn a_saved_shortcut_on_a_reference_key_does_not_block_settings() {
    let mut h = harness();
    h.state_mut().ui.keymap.insert("window.toggle_panels".into(), "Q".into());

    open_settings(&mut h);
    h.get_by_label("OK").click();
    h.run_steps(3);

    assert!(!h.state().ui.windows.settings, "an existing shortcut must not prevent confirming Settings");
    assert_eq!(h.state().ui.keymap.get("window.toggle_panels").map(String::as_str), Some("Q"));
}
