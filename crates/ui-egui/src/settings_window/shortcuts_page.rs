//! Settings ▸ Shortcuts: the complete read-only reference stays on the page, and Edit Shortcuts…
//! opens the framework's editor over the Settings window. The draft holds that dialog's state, so
//! closing the Settings window ends a recording with it.

// PLAN: `mod shortcuts_page;` in settings_window.rs and the `PreferencesModel` calls (`custom_page` → `show`, `nested`, `nested_open`) are chrome-w10's, as is the draft's `shortcuts: Option<DialogState>` field; `craft-menu` joins ui-egui's Cargo.toml dependencies with them.

#[cfg(test)]
use craft::keymap::Platform;
use craft::keymap::{CommandDef, Trigger};
use craft::menu::shortcuts::{Area, ClickCells, ConflictMode, DialogState, FixedRow, Options, Outcome, ShortcutsDialog};
use craft::ui::buttons::Button;
use craft::ui::contract::{Props as _, Show as _};

use egui::Ui;

use super::settings_draft::SettingsDraft;
use crate::i18n::{tr, trf};
use crate::keymap;

/// Draws the page. Returns whether it changed the draft this pass: Edit Shortcuts… opened the dialog.
pub(crate) fn show(ui: &mut Ui, draft: &mut SettingsDraft) -> bool {
    let opened = Button::new(tr("Edit Shortcuts...")).show(ui).clicked() && !nested_open(draft);
    if opened {
        open_on(draft);
    }
    ui.add_space(8.0);
    show_list(ui, &draft.keymap);
    opened
}

/// The reference list stays on the Settings page; editing remains in the framework dialog.
fn show_list(ui: &mut Ui, stored: &keymap::Keymap) {
    use craft::ui::display::{Shade, Text};
    use craft::ui::primitives::Span;
    use craft::ui::style::TypeRole;

    let platform = craft::keymap::egui::platform(ui.ctx());
    let resolved = keymap::resolved(stored, platform);
    let unassigned = tr("Unassigned");
    let mut groups: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for binding in keymap::bindings() {
        let group = tr(binding.group).to_owned();
        let shortcut = keymap::resolved_shortcuts(&resolved, binding.id, platform);
        if let Some((_, entries)) = groups.iter_mut().find(|(name, _)| *name == group) {
            entries.push((tr(binding.label).to_owned(), shortcut));
        } else {
            groups.push((group, vec![(tr(binding.label).to_owned(), shortcut)]));
        }
    }
    for (gesture, action) in keymap::fixed_gestures(stored, platform) {
        let group = tr("Viewport and brush (fixed)").to_owned();
        if let Some((_, entries)) = groups.iter_mut().find(|(name, _)| *name == group) {
            entries.push((action, gesture));
        } else {
            groups.push((group, vec![(action, gesture)]));
        }
    }
    for (label, shortcut) in keymap::mouse_reference(stored, platform) {
        let group = tr("Mouse").to_owned();
        if let Some((_, entries)) = groups.iter_mut().find(|(name, _)| *name == group) {
            entries.push((label, shortcut));
        } else {
            groups.push((group, vec![(label, shortcut)]));
        }
    }
    for binding in keymap::REFERENCE_ACTIONS.iter().chain(keymap::NOT_AVAILABLE_ACTIONS.iter().map(|(_, binding)| binding)) {
        let group = tr(binding.group).to_owned();
        let shortcut = binding.default.map(|key| keymap::display_for(key, platform).into_owned()).unwrap_or_else(|| unassigned.to_owned());
        if let Some((_, entries)) = groups.iter_mut().find(|(name, _)| *name == group) {
            entries.push((tr(binding.label).to_owned(), shortcut));
        } else {
            groups.push((group, vec![(tr(binding.label).to_owned(), shortcut)]));
        }
    }

    egui::ScrollArea::vertical().id_salt("settings_shortcuts_list").show(ui, |ui| {
        let action_width = ui.available_width() * 0.6;
        egui::Grid::new("settings_shortcut_columns").num_columns(2).max_col_width(action_width).spacing([12.0, 4.0]).show(ui, |ui| {
            for assigned in [true, false] {
                for (group, entries) in &groups {
                    let mut rows = entries.iter().filter(|(_, shortcut)| (shortcut.as_str() != unassigned) == assigned).peekable();
                    if rows.peek().is_none() {
                        continue;
                    }
                    Text::new(group.as_str()).role(TypeRole::Heading).show(ui);
                    ui.end_row();
                    for (label, shortcut) in rows {
                        Text::new(label.as_str()).show(ui);
                        if assigned {
                            Text::new(shortcut.as_str()).show(ui);
                        } else {
                            Text::styled(vec![Span::new("—")]).label(unassigned).shade(Shade::Muted).show(ui).on_hover_text(unassigned);
                        }
                        ui.end_row();
                    }
                }
            }
        });
    });
}

/// Shows the shortcuts dialog while it is open, and writes what it changed into the draft's shortcuts.
/// Called on every pass of the Settings window; the dialog takes only its own pass's input.
pub(crate) fn nested(ui: &mut Ui, draft: &mut SettingsDraft) {
    let Some(state) = draft.shortcuts.as_mut() else { return };
    let platform = craft::keymap::egui::platform(ui.ctx());
    let mut map = keymap::resolved(&draft.keymap, platform);
    let options = options(&draft.keymap, platform);
    let outcome = ShortcutsDialog::new(&mut map).options(&options).show(ui, state).outcome;
    let open = state.is_open();

    // Cancel has already put the dialog's keymap back as it was at open, so writing it back restores the draft
    if matches!(outcome, Some(Outcome::Changed | Outcome::Ok | Outcome::Cancel)) {
        keymap::stored_from(&map, &mut draft.keymap);
    }
    if !open {
        draft.shortcuts = None;
    }
}

/// Whether the shortcuts dialog is recording a key now: every key then belongs to the recorder, so no shortcut runs.
pub(crate) fn recording(draft: &SettingsDraft) -> bool {
    draft.shortcuts.as_ref().is_some_and(DialogState::is_recording)
}

/// Whether the shortcuts dialog is open over the Settings window.
pub(crate) fn nested_open(draft: &SettingsDraft) -> bool {
    draft.shortcuts.is_some()
}

/// Opens the shortcuts dialog over the Settings window; Help ▸ Shortcuts List and `ui.help.shortcuts`
/// open it this way too. An open dialog stays as it is.
pub(crate) fn open_on(draft: &mut SettingsDraft) {
    if draft.shortcuts.is_none() {
        draft.shortcuts = Some(DialogState::new());
    }
}

/// TextureCraft's dialog: the most alternatives per command the framework keeps, keys and mouse clicks edited in
/// their own columns, a recorded shortcut that another command holds is taken from it (as production does), a key
/// kept for a function to come is refused, and the gestures the views read from code are listed as fixed rows.
fn options(keymap: &keymap::Keymap, platform: craft::keymap::Platform) -> Options {
    Options::default().with(|o| {
        o.title = Some(tr("Keyboard Shortcuts").to_owned());
        o.size = Some(egui::vec2(1120.0, 760.0));
        o.own_areas = true;
        o.areas = vec![Area::new("all", "All Commands", |_| true)];
        o.conflicts = ConflictMode::Steal;
        o.clicks = ClickCells::Column;
        o.cap_names = craft::menu::shortcuts::CapNames::Wrapped;
        o.fixed = fixed_rows(keymap, platform);
        o.accept = Some(Box::new(|_: &CommandDef, binding: &craft::keymap::Binding| match binding.trigger.chord().and_then(keymap::reserved_by) {
            Some(row) => Err(trf("Reserved for {action}", &[("action", &tr(row.label))])),
            None => Ok(()),
        }));
    })
}

/// The rows the dialog lists without editing them: the gestures of the views that are not clicks (the wheel, the
/// hold keys' combinations, the path tool), and the reference's rows TextureCraft has no function for. A row on a key
/// carries its chord, so a command bound to the same key is pointed out.
fn fixed_rows(keymap: &keymap::Keymap, platform: craft::keymap::Platform) -> Vec<FixedRow> {
    let keyed = |group: &str, label: &str, keys: &str| {
        let row = FixedRow::new(tr(group), tr(label), keys);
        match keymap::parse(keys) {
            Some(chord) => row.chord(Trigger::single(chord)),
            None => row,
        }
    };

    let gestures = keymap::fixed_gestures(keymap, platform).into_iter().map(|(gesture, what)| FixedRow::new(tr("Viewport and brush (fixed)"), what, gesture));
    let unavailable = keymap::REFERENCE_ACTIONS.iter().chain(keymap::NOT_AVAILABLE_ACTIONS.iter().map(|(_, row)| row));
    let unavailable = unavailable.map(|row| keyed(row.group, row.label, row.default.unwrap_or("")));

    gestures.chain(unavailable).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reference_shows_every_effective_binding_and_marks_empty_rows_unassigned() {
        let mut stored = keymap::Keymap::new();
        stored.insert("file.save".to_owned(), "F7\nF8".to_owned());
        let resolved = keymap::resolved(&stored, Platform::Windows);
        assert_eq!(keymap::resolved_shortcuts(&resolved, "file.save", Platform::Windows), "F7, F8");

        stored.insert("file.save".to_owned(), "F7\nF8\nShift+MMB".to_owned());
        let resolved = keymap::resolved(&stored, Platform::Windows);
        let click = resolved.bindings(&craft::keymap::CommandRef::new("file.save")).into_iter().find_map(|binding| binding.trigger.as_click()).unwrap();
        assert_eq!(keymap::resolved_shortcuts(&resolved, "file.save", Platform::Windows), format!("F7, F8, {}", click.display(Platform::Windows)));

        stored.insert("file.save".to_owned(), String::new());
        let resolved = keymap::resolved(&stored, Platform::Windows);
        assert_eq!(keymap::resolved_shortcuts(&resolved, "file.save", Platform::Windows), tr("Unassigned"));
    }
}
