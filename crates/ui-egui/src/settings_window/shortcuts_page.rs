//! Settings shortcuts, with inline keyboard edits and the full editor for advanced bindings.

use craft::behavior::IconId;
#[cfg(test)]
use craft::keymap::Platform;
use craft::keymap::{Binding, Chord, CommandDef, CommandRef, EditSession, Key, Keymap as ResolvedKeymap, MAX_BINDINGS, Policy, Trigger};
use craft::menu::shortcuts::{Area, ChordRecorder, ClickCells, ConflictMode, DialogState, FixedRow, Options, Outcome, ShortcutsDialog};
use craft::ui::buttons::{Button, IconButton};
use craft::ui::contract::{Props as _, Show as _};
use craft::ui::display::{Shade, Text};
use craft::ui::primitives::Span;
use craft::ui::style::TypeRole;

use egui::Ui;

use super::settings_draft::SettingsDraft;
use crate::i18n::{tr, trf};
use crate::keymap;

/// The in-page editor uses the same Craft chord capture and transactional keymap model as the full dialog.
#[derive(Clone, Debug, Default)]
pub(crate) struct InlineEditor {
    pub(super) target: Option<Target>,
    history: Option<EditSession>,
    error: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct Target {
    command: &'static str,
    previous: Option<Binding>,
}

struct ReferenceRow {
    label: String,
    keys: String,
    command: Option<&'static str>,
}

enum RowAction {
    Start(Target),
    Record(Chord),
}

/// Returns whether the page changed the working keymap.
pub(crate) fn show(ui: &mut Ui, draft: &mut SettingsDraft) -> bool {
    if Button::new(tr("Edit Shortcuts...")).show(ui).clicked() && !nested_open(draft) {
        open_on(draft);
    }

    let platform = craft::keymap::egui::platform(ui.ctx());
    let mut map = keymap::resolved(&draft.keymap, platform);
    let editable = !nested_open(draft);
    let editor = &mut draft.inline_shortcuts;
    let mut changed = false;
    if let Some(history) = &mut editor.history {
        ui.horizontal(|ui| {
            if Button::new(tr("Undo")).enabled(editable && editor.target.is_none() && history.can_undo()).show(ui).clicked() {
                changed = history.undo(&mut map);
            }
            if Button::new(tr("Redo")).enabled(editable && editor.target.is_none() && history.can_redo()).show(ui).clicked() {
                changed = history.redo(&mut map);
            }
        });
    }
    if let Some(message) = &editor.error {
        Text::new(message.clone()).tone(craft::theme::variant::Tone::Bad).show(ui);
    }
    if let Some(action) = show_list(ui, &draft.keymap, &map, platform, editor.target.as_ref(), editable) {
        match action {
            RowAction::Start(target) => {
                editor.target = Some(target);
                editor.error = None;
            }
            RowAction::Record(chord) if chord == Chord::plain(Key::Escape) => {
                editor.target = None;
            }
            RowAction::Record(chord) => {
                if let Some(target) = editor.target.take() {
                    let history = editor.history.get_or_insert_with(|| EditSession::begin(&map));
                    match record_binding(history, &mut map, &target, chord) {
                        Ok(()) => changed = true,
                        Err(error) => editor.error = Some(error),
                    }
                }
            }
        }
    }
    if changed {
        keymap::stored_from(&map, &mut draft.keymap);
    }
    changed
}

fn record_binding(history: &mut EditSession, map: &mut ResolvedKeymap, target: &Target, chord: Chord) -> Result<(), String> {
    let command = CommandRef::new(target.command);
    let mut binding = Binding::new(Trigger::single(chord));
    check_reserved(&binding)?;
    let result = if let Some(previous) = &target.previous {
        if !map.bindings(&command).contains(previous) {
            return Err(tr("The shortcut changed while it was being recorded.").to_owned());
        }
        binding.scope = previous.scope.clone();
        history.replace(map, &command, previous, binding, Policy::Steal)
    } else {
        history.assign(map, &command, binding, Policy::Steal)
    };
    result.map(|_| ()).map_err(|error| error.to_string())
}

fn show_list(
    ui: &mut Ui,
    stored: &keymap::Keymap,
    resolved: &ResolvedKeymap,
    platform: craft::keymap::Platform,
    target: Option<&Target>,
    editable: bool,
) -> Option<RowAction> {
    let unassigned = tr("Unassigned");
    let mut groups: Vec<(String, Vec<ReferenceRow>)> = Vec::new();
    let mut push = |group: &str, label: String, keys: String, command| {
        let row = ReferenceRow { label, keys, command };
        if let Some((_, entries)) = groups.iter_mut().find(|(name, _)| name == group) {
            entries.push(row);
        } else {
            groups.push((group.to_owned(), vec![row]));
        }
    };
    for binding in keymap::bindings() {
        let shortcut = keymap::resolved_shortcuts(resolved, binding.id, platform);
        push(tr(binding.group), tr(binding.label).to_owned(), shortcut, Some(binding.id));
    }
    for (gesture, action) in keymap::fixed_gestures(stored, platform) {
        push(tr("Viewport and brush (fixed)"), action, gesture, None);
    }
    for (label, shortcut) in keymap::mouse_reference(stored, platform) {
        push(tr("Mouse"), label, shortcut, None);
    }
    for binding in keymap::REFERENCE_ACTIONS.iter().chain(keymap::NOT_AVAILABLE_ACTIONS.iter().map(|(_, binding)| binding)) {
        let shortcut = binding.default.map(|key| keymap::display_for(key, platform).into_owned()).unwrap_or_else(|| unassigned.to_owned());
        push(tr(binding.group), tr(binding.label).to_owned(), shortcut, None);
    }

    let mut action = None;
    egui::ScrollArea::vertical().id_salt("settings_shortcuts_list").show(ui, |ui| {
        let action_width = ui.available_width() * 0.6;
        egui::Grid::new("settings_shortcut_columns").num_columns(2).max_col_width(action_width).spacing([12.0, 4.0]).show(ui, |ui| {
            for assigned in [true, false] {
                for (group, entries) in &groups {
                    let mut rows = entries.iter().filter(|row| (row.keys != unassigned) == assigned).peekable();
                    if rows.peek().is_none() {
                        continue;
                    }
                    Text::new(group.clone()).role(TypeRole::Heading).show(ui);
                    ui.end_row();
                    for row in rows {
                        Text::new(row.label.clone()).show(ui);
                        let result = ui.horizontal_wrapped(|ui| shortcut_cell(ui, row, resolved, platform, target, editable, assigned)).inner;
                        if action.is_none() {
                            action = result;
                        }
                        ui.end_row();
                    }
                }
            }
        });
    });
    action
}

fn shortcut_cell(
    ui: &mut Ui,
    row: &ReferenceRow,
    map: &ResolvedKeymap,
    platform: craft::keymap::Platform,
    target: Option<&Target>,
    editable: bool,
    assigned: bool,
) -> Option<RowAction> {
    if let Some(command) = row.command
        && target.is_some_and(|target| target.command == command)
    {
        let label = trf("Record shortcut for {action}", &[("action", &row.label)]);
        let input = ChordRecorder::new(label, true, tr("Press a shortcut")).id_salt(command).show(ui);
        return input.chords.into_iter().next().map(RowAction::Record);
    }
    let command = row.command.filter(|_| editable);
    if command.is_none() && assigned {
        Text::new(row.keys.clone()).show(ui);
        return None;
    }
    if !assigned {
        let unassigned = tr("Unassigned");
        Text::styled(vec![Span::new("—")]).label(unassigned).shade(Shade::Muted).show(ui).on_hover_text(unassigned);
    }
    let command = command?;
    let keys = map.bindings(&CommandRef::new(command));
    let keyboard_count = keys.iter().filter(|binding| binding.trigger.single_chord().is_some()).count();
    for (index, previous) in keys.iter().enumerate() {
        let key = keymap::resolved_binding_text(command, previous, platform);
        Text::new(key.clone()).show(ui);
        if previous.trigger.single_chord().is_none() {
            continue;
        }
        let label = if keyboard_count == 1 {
            trf("Edit shortcut for {action}", &[("action", &row.label)])
        } else {
            trf("Edit {key} shortcut for {action}", &[("action", &row.label), ("key", &key)])
        };
        if IconButton::new(IconId::new("pencil")).label(label.clone()).tooltip(label).id_salt((command, index)).show(ui).clicked() {
            return Some(RowAction::Start(Target { command, previous: Some(previous.clone()) }));
        }
    }
    let label = trf("Add shortcut for {action}", &[("action", &row.label)]);
    if keys.len() < MAX_BINDINGS && IconButton::new(IconId::new("plus")).label(label.clone()).tooltip(label).id_salt((command, "add")).show(ui).clicked() {
        return Some(RowAction::Start(Target { command, previous: None }));
    }
    None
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
    draft.inline_shortcuts.target.is_some() || draft.shortcuts.as_ref().is_some_and(DialogState::is_recording)
}

/// Whether the shortcuts dialog is open over the Settings window.
pub(crate) fn nested_open(draft: &SettingsDraft) -> bool {
    draft.shortcuts.is_some()
}

/// Opens the shortcuts dialog over the Settings window; Help ▸ Shortcuts List and `ui.help.shortcuts`
/// open it this way too. An open dialog stays as it is.
pub(crate) fn open_on(draft: &mut SettingsDraft) {
    if draft.shortcuts.is_none() {
        draft.inline_shortcuts = InlineEditor::default();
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
        o.accept = Some(Box::new(|_: &CommandDef, binding: &Binding| check_reserved(binding)));
    })
}

fn check_reserved(binding: &Binding) -> Result<(), String> {
    match binding.trigger.chord().and_then(keymap::reserved_by) {
        Some(row) => Err(trf("Reserved for {action}", &[("action", &tr(row.label))])),
        None => Ok(()),
    }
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
