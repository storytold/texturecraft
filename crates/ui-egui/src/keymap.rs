//! Keyboard shortcuts: every menu item and every command a key can run, the user's
//! overrides (`UiState::keymap`, id → "Ctrl+Shift+E" or "" for unbound), conflict detection, and
//! the catalog and overrides the runtime's key stage runs them with. Edit ▸ Settings ▸ Shortcuts
//! edits them in the framework's shortcuts dialog (`settings_window::shortcuts_page`).

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::{Arc, OnceLock};

use craft::keymap::{Active, Chord, CommandDef, CommandRef, ConflictKind, KeyInput, Layout, Lookup, Mods, Overrides, Platform, Scope, Scopes, Trigger};
use craft::ui::runtime::commands::{AppCatalog, ChromeCommand, CommandSet as _, NavCommand, QuitCommand};
use craft::ui::shell::ScreenModeCommands;
use egui::{Key, KeyboardShortcut, Modifiers};

use crate::i18n::{tr, trf};
use crate::menus::CATALOG;

mod shortcut_list_entry;

use shortcut_list_entry::ShortcutListEntry;

pub type Keymap = BTreeMap<String, String>;

/// Something a shortcut can trigger.
pub struct Binding {
    pub id: &'static str,
    /// Menu (or command group) it belongs to.
    pub group: &'static str,
    pub label: &'static str,
    pub default: Option<&'static str>,
}

/// Rows the reference lists whose function TextureCraft does not have yet, as (listed before the
/// row of this id, action, shortcut). The shortcuts dialog lists them as fixed rows.
///
/// They are not in [`bindings`], so no key runs them, but another item given their key is reported
/// as sharing it ([`reserved_by`]).
pub static NOT_AVAILABLE_ACTIONS: [(&str, Binding); 2] = [
    ("file.reimportMesh", Binding { id: "ui.pauseEngine", group: "Commands", label: "Pause Engine Computation", default: Some("Shift+Esc") }),
    ("viewport.frame", Binding { id: "ui.toggleAnimation", group: "Viewport", label: "Toggle animation", default: Some("Space") }),
];

/// Shortcut reference rows shown before Reimport mesh. Their example keys stay available to bind.
pub const REFERENCE_ACTIONS: [Binding; 7] = [
    Binding { id: "ui.manipulator.toggle", group: "Viewport", label: "Toggle transform handles", default: Some("Q") },
    Binding { id: "ui.manipulator.grow", group: "Viewport", label: "Enlarge transform handles", default: None },
    Binding { id: "ui.manipulator.shrink", group: "Viewport", label: "Shrink transform handles", default: Some("-") },
    Binding { id: "ui.manipulator.space", group: "Viewport", label: "Switch transform coordinate space", default: Some("T") },
    Binding { id: "ui.warpEdit", group: "Viewport", label: "Toggle warp editing", default: Some("Shift+V") },
    Binding { id: "ui.manipulator.translate", group: "Viewport", label: "Move with transform handles", default: Some("W") },
    Binding { id: "ui.manipulator.rotate", group: "Viewport", label: "Rotate with transform handles", default: Some("E") },
];

/// The shortcut list's first rows, in the reference's order. The `>` and `<` of the reference are
/// the shifted Period and Comma keys.
const LISTED_SHORTCUTS: &[ShortcutListEntry] = &[
    ShortcutListEntry::new("window.toggle_panels", "Hide UI", Some("Tab")),
    ShortcutListEntry::new("edit.undo", "Undo", Some("Ctrl+Z")),
    ShortcutListEntry::new("edit.redo", "Redo", Some("Ctrl+Y")),
    ShortcutListEntry::new("file.open", "Open project", Some("Ctrl+O")),
    ShortcutListEntry::new("file.close", "Close project", Some("Ctrl+F4")),
    ShortcutListEntry::new("file.save", "Save project", Some("Ctrl+S")),
    ShortcutListEntry::new("file.saveAs", "Save as project", Some("Ctrl+Shift+S")),
    ShortcutListEntry::new("ui.newProject", "New project", Some("Ctrl+N")),
    ShortcutListEntry::new("ui.quit", "Quit application", Some("Ctrl+Q")),
    ShortcutListEntry::new("ui.export", "Export Textures...", Some("Ctrl+Shift+E")),
    ShortcutListEntry::new("file.reimportMesh", "Reimport mesh", Some("Ctrl+Shift+R")),
    ShortcutListEntry::new("ui.mode.bake", "Switch to baking mode", Some("F8")),
    ShortcutListEntry::new("ui.mode.paint", "Switch to edition mode", Some("F9")),
    ShortcutListEntry::new("ui.mode.render", "Switch to rendering mode (path traced)", Some("F10")),
    ShortcutListEntry::new("ui.wireframe", "Show mesh wireframe", None),
    ShortcutListEntry::new("camera.perspective", "Camera projection: Perspective view", Some("F5")),
    ShortcutListEntry::new("camera.orthographic", "Camera projection: Orthographic view", Some("F6")),
    ShortcutListEntry::new("viewport.nextChannel", "Display next channel", Some("C")),
    ShortcutListEntry::new("viewport.previousChannel", "Display previous channel", Some("Shift+C")),
    ShortcutListEntry::new("viewport.displayMaterial", "Display material", Some("M")),
    ShortcutListEntry::new("viewport.nextMeshMap", "Display next mesh map", Some("B")),
    ShortcutListEntry::new("viewport.previousMeshMap", "Display previous mesh map", Some("Shift+B")),
    ShortcutListEntry::new("viewport.frame", "Show entire mesh/path", Some("F")),
    ShortcutListEntry::new("camera.next", "Select next camera", Some("Shift+Period")),
    ShortcutListEntry::new("camera.previous", "Select previous camera", Some("Shift+Comma")),
    ShortcutListEntry::new("viewport.quickMask", "Enable quick mask", Some("Y")),
    ShortcutListEntry::new("viewport.quickMask.edit", "Edit quick mask", Some("U")),
    ShortcutListEntry::new("viewport.quickMask.invert", "Invert quick mask", Some("Ctrl+Shift+I")),
    ShortcutListEntry::new("ui.layout.split", "Viewers layout: 3D/2D", Some("F1")),
    ShortcutListEntry::new("ui.layout.3d", "Viewers layout: 3D only", Some("F2")),
    ShortcutListEntry::new("ui.layout.2d", "Viewers layout: 2D only", Some("F3")),
    ShortcutListEntry::new("ui.layout.swap", "Viewers layout: Swap 3D/2D", Some("F4")),
    ShortcutListEntry::new("ui.layout.saveAs", "Save current layout as...", None),
    ShortcutListEntry::new("ui.layout.manage", "Manage layouts...", None),
    ShortcutListEntry::new("ui.resetPanelLayout", "Reset panel layout", None),
    ShortcutListEntry::new("ui.navButtons", "Navigation buttons", None),
    ShortcutListEntry::new("ui.uvChecker", "UV checker", None),
    ShortcutListEntry::new("brush.sizeDown", "Brush size down", Some("OpenBracket")),
    ShortcutListEntry::new("brush.sizeUp", "Brush size up", Some("CloseBracket")),
];

/// The listed rows that neither the menu catalog nor the engine's commands give a group, with their group.
const LISTED_GROUPS: [(&str, &str); 2] = [("brush.sizeDown", "Tools"), ("brush.sizeUp", "Tools")];

/// Ids a saved keymap may still use, as (saved id, the id it stands for).
const RETIRED_IDS: [(&str, &str); 1] = [("ui.hideUi", "window.toggle_panels")];

/// The menu a command without a menu entry is listed under, from its id.
fn group_of(id: &str) -> &'static str {
    match id.split('.').next().unwrap_or("") {
        "layer" | "mask" | "effect" | "material" | "textureSet" => "Layers",
        "tool" | "brush" | "alpha" | "text" => "Tools",
        "camera" | "viewport" => "Viewport",
        "file" | "project" | "export" | "resource" => "File",
        "edit" => "Edit",
        "bake" => "Mode",
        _ => "Commands",
    }
}

/// The group of a menu catalog item: its menu, or for an item outside the menus the group of its id.
fn menu_group(menu: &'static str, id: &str) -> &'static str {
    if menu.is_empty() { group_of(id) } else { menu }
}

/// Every bindable item: the menu catalog, then every command that has a default shortcut or that
/// a key can run (see [`texturecraft_engine::CommandSpec::bindable`]).
pub fn bindings() -> &'static [Binding] {
    static ALL: std::sync::OnceLock<Vec<Binding>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut v: Vec<Binding> = Vec::new();
        for entry in LISTED_SHORTCUTS {
            let listed = LISTED_GROUPS.iter().find(|(id, _)| *id == entry.id).map(|(_, group)| *group);
            let group = match (listed, CATALOG.iter().find(|i| i.id == entry.id)) {
                (Some(group), _) => group,
                (None, Some(item)) => menu_group(item.menu, item.id),
                (None, None) => {
                    texturecraft_engine::command_specs().iter().find(|c| c.id == entry.id).and_then(|c| c.menu.first().copied()).unwrap_or("Viewport")
                }
            };
            v.push(Binding { id: entry.id, group, label: entry.label, default: entry.default });
        }
        for i in CATALOG.iter().filter(|i| i.label != "-" && !crate::menus::UNAVAILABLE.contains(&i.id)) {
            if !v.iter().any(|b| b.id == i.id) {
                v.push(Binding { id: i.id, group: menu_group(i.menu, i.id), label: i.label, default: i.shortcut });
            }
        }
        for c in texturecraft_engine::command_specs().iter().filter(|c| c.shortcut.is_some() || c.bindable()) {
            if !v.iter().any(|b| b.id == c.id) {
                v.push(Binding { id: c.id, group: c.menu.first().copied().unwrap_or_else(|| group_of(c.id)), label: c.label, default: c.shortcut });
            }
        }
        v
    })
}

/// The shortcut `b` currently has.
pub fn shortcut<'a>(keymap: &'a Keymap, b: &'a Binding) -> Option<&'a str> {
    match keymap.get(b.id) {
        Some(s) => (!s.is_empty()).then_some(s.as_str()),
        None => b.default,
    }
}

/// The shortcut of item `id` (for menu labels and tooltips).
pub fn shortcut_of<'a>(keymap: &'a Keymap, id: &str) -> Option<&'a str> {
    bindings().iter().find(|b| b.id == id).and_then(|b| shortcut(keymap, b))
}

/// "Label (Shortcut)" for an icon button's tooltip.
pub fn tip(keymap: &Keymap, label: &str, id: &str) -> String {
    match shortcut_of(keymap, id) {
        Some(s) => format!("{label} ({s})"),
        None => label.to_owned(),
    }
}

/// craft-keymap's text of a shortcut: "Ctrl" here is the command modifier (Cmd on macOS), which the
/// crate writes "Cmd".
fn crate_text(text: &str) -> String {
    text.split('+').map(|part| if part == "Ctrl" { "Cmd" } else { part }).collect::<Vec<_>>().join("+")
}

/// The app's notation of craft-keymap binding text, the inverse of [`crate_text`]: the command
/// modifier is written "Ctrl", the Control key of macOS "Control", and the key by its egui name, so
/// [`parse`] reads it back to the same chord.
fn app_text(text: &str) -> String {
    let Ok(binding) = craft::keymap::Binding::parse(text) else { return text.to_owned() };
    let chord = binding.trigger.chord;
    let mut out = String::new();
    for (held, name) in [(chord.mods.cmd, "Ctrl+"), (chord.mods.ctrl, "Control+"), (chord.mods.shift, "Shift+"), (chord.mods.alt, "Alt+")] {
        if held {
            out.push_str(name);
        }
    }
    out.push_str(chord.to_egui_shortcut().logical_key.name());
    out
}

/// Read "Ctrl+Shift+E" notation.
pub fn parse(text: &str) -> Option<Chord> {
    Chord::parse(&crate_text(text)).ok()
}

/// "Ctrl+Shift+E" notation (the inverse of [`parse`]).
pub fn format_shortcut(sc: &KeyboardShortcut) -> String {
    let m = sc.modifiers;
    let mut s = String::new();
    if m.command || m.ctrl || m.mac_cmd {
        s.push_str("Ctrl+");
    }
    if m.shift {
        s.push_str("Shift+");
    }
    if m.alt {
        s.push_str("Alt+");
    }
    s.push_str(sc.logical_key.name());
    s
}

/// The function TextureCraft does not have yet whose listed key is `chord`: that key stays taken
/// although nothing runs it, so a shortcut on it is a conflict and the shortcuts dialog refuses it.
pub(crate) fn reserved_by(chord: Chord) -> Option<&'static Binding> {
    NOT_AVAILABLE_ACTIONS.iter().map(|(_, row)| row).find(|row| row.default.and_then(parse) == Some(chord))
}

const REDO_COMMAND_ID: &str = "edit.redo";
const ALTERNATE_REDO_SHORTCUT: Chord = Chord::new(Mods { shift: true, ..Mods::CMD }, craft::keymap::Key::Z);

/// Keep the alternate in Redo's defaults unless a registered binding claims it.
fn alternate_redo_shortcut(overrides: &Overrides, platform: Platform) -> Option<Chord> {
    let alternate = Trigger::single(ALTERNATE_REDO_SHORTCUT);
    let app_scope = Scope::app();
    let mut seen_variant_ids = BTreeSet::new();
    for (key, texts) in overrides.iter() {
        let command;
        let id = if key.contains(' ') {
            let Some(parsed) = CommandRef::parse_key(key) else { continue };
            command = parsed;

            // The shared keymap prefers exact keys, then the first variant in key order
            if command.key_text() != command.id || overrides.get(&command.id).is_some() || !seen_variant_ids.insert(command.id.clone()) {
                continue;
            }

            command.id.as_str()
        } else {
            key
        };

        let claims_alternate = texts
            .iter()
            .filter_map(|text| craft::keymap::Binding::parse(text).ok())
            .any(|binding| binding.scope_or(&app_scope).is_app() && binding.trigger.effective(platform) == alternate);
        if claims_alternate && bindings().iter().any(|binding| binding.id == id) {
            return None;
        }
    }

    Some(ALTERNATE_REDO_SHORTCUT)
}

/// The catalog for craft-keymap in `bindings()` order, with each label in the interface language.
/// The first listed command wins a shared shortcut in one scope; a menu item's panel scope wins over the
/// app scope inside its instance.
pub(crate) fn catalog(alternate_redo: Option<Chord>) -> Vec<CommandDef> {
    bindings()
        .iter()
        .map(|binding| {
            let mut command = CommandDef::new(binding.id, tr(binding.label), home_scope(binding.id));
            if let Some(chord) = binding.default.and_then(parse) {
                command = command.with_default(craft::keymap::Binding::new(chord));
            }
            if binding.id == REDO_COMMAND_ID
                && let Some(chord) = alternate_redo
            {
                command = command.with_default(craft::keymap::Binding::new(chord));
            }
            // The Export window's buttons run its commands from inside the window, a modal dialog
            if crate::menus::is_export_command(binding.id) {
                command = command.with_modal(craft::keymap::ModalRule::InDialogs);
            }

            command
        })
        .collect()
}

/// The scope whose keys run the command `id`: its menu item's panel scope, else the app scope.
fn home_scope(id: &str) -> Scope {
    CATALOG.iter().find(|item| item.id == id).and_then(|item| item.scope).and_then(Scope::new).unwrap_or_else(Scope::app)
}

/// The panel scopes of the menu catalog's items.
fn panel_scopes() -> Scopes {
    CATALOG.iter().filter_map(|item| item.scope).fold(Scopes::new(), |scopes, scope| scopes.with_panel(scope))
}

/// craft-keymap's text of a stored shortcut. A symbol that needs Shift is looked up without it, so
/// "Shift+Colon" is ":".
fn override_text(text: &str) -> String {
    match parse(text) {
        Some(chord) => Layout::new().resolve(&KeyInput::new(chord.mods).with_typed(chord.key)).unwrap_or(chord).to_string(),
        None => crate_text(text),
    }
}

/// The id a stored entry is for: its own, or the id a retired one stands for.
pub(crate) fn current_id(id: &str) -> &str {
    RETIRED_IDS.iter().find(|(retired, _)| *retired == id).map_or(id, |(_, current)| *current)
}

/// The stored shortcuts as craft-keymap overrides ("" = no shortcut). An entry under a retired id
/// counts for its current id, unless the keymap also holds one under the current id.
fn stored_overrides(keymap: &Keymap) -> Overrides {
    let mut out = Overrides::new();
    for (id, text) in keymap {
        let current = current_id(id);
        if current != id && keymap.contains_key(current) {
            continue;
        }
        let texts = if text.is_empty() { Vec::new() } else { vec![override_text(text)] };

        // The shared keymap enforces its storage limits here
        let _ = out.insert(current, texts);
    }
    out
}

/// The overrides the runtime's key stage receives: the stored shortcuts, and no key for the
/// framework commands whose default keys TextureCraft's own table holds. Ctrl+Q is `ui.quit` and F6
/// is `camera.orthographic` (Shift+F6 stays free for it), so the framework's quit and pane moves are
/// unbound, as is Shift+Tab's panels toggle except tools (TextureCraft has one Hide UI). F and Shift+F are
/// `viewport.frame` and `viewport.frameSelection`, and TextureCraft has no screen modes, so the window's screen-mode
/// cycle keys are unbound too.
pub(crate) fn overrides(keymap: &Keymap) -> Overrides {
    let mut out = stored_overrides(keymap);
    for id in [
        QuitCommand::Quit.id(),
        NavCommand::NextPane.id(),
        NavCommand::PreviousPane.id(),
        ChromeCommand::TogglePanelsKeepTools.id(),
        ScreenModeCommands::Cycle.id(),
        ScreenModeCommands::CycleBack.id(),
    ] {
        if out.get(id).is_none() {
            let _ = out.insert(id, Vec::new());
        }
    }
    out
}

/// The craft-keymap map of `commands` with the stored shortcuts `stored`.
fn keymap_of(commands: Vec<CommandDef>, stored: Overrides, platform: Platform) -> craft::keymap::Keymap {
    craft::keymap::Keymap::new(commands, panel_scopes(), platform).with_overrides(stored).with_delete_keys(craft::keymap::DeleteKeys::Apart)
}

/// The keymap with `keymap`'s shortcuts for `platform`.
pub(crate) fn resolved(keymap: &Keymap, platform: Platform) -> craft::keymap::Keymap {
    let stored = stored_overrides(keymap);
    let commands = catalog(alternate_redo_shortcut(&stored, platform));
    keymap_of(commands, stored, platform)
}

/// Writes the shortcuts of `keymap`, as the shortcuts dialog edited it, back into the stored
/// shortcuts `draft` (the inverse of [`resolved`]): an item without an override gets its default
/// (no entry), an empty override is "" and a binding is its text in the app's notation. Only the
/// items whose shortcuts changed are written, so an entry nobody touched keeps its stored text.
pub(crate) fn stored_from(keymap: &craft::keymap::Keymap, draft: &mut Keymap) {
    let before = stored_overrides(draft);
    let after = keymap.overrides();
    for binding in bindings() {
        let edited = after.get(binding.id);
        if edited == before.get(binding.id) {
            continue;
        }

        for (retired, _) in RETIRED_IDS.iter().filter(|(_, current)| *current == binding.id) {
            draft.remove(*retired);
        }
        match edited {
            None => {
                draft.remove(binding.id);
            }
            // The dialog holds one binding per command (`shortcuts::Options::bindings_per_command`)
            Some(texts) => {
                draft.insert(binding.id.to_owned(), texts.first().map(|text| app_text(text)).unwrap_or_default());
            }
        }
    }
}

/// The resolved keymap of the stored shortcuts, and what the runtime's key stage receives, built
/// together from the same inputs: the stored shortcuts, the platform and the interface language.
pub struct Bindings {
    stored: Keymap,
    language: &'static str,
    map: craft::keymap::Keymap,
    overrides: Arc<Overrides>,
    catalog: Option<AppCatalog>,
    conflicts: OnceLock<BTreeMap<&'static str, &'static Binding>>,
}

impl Default for Bindings {
    fn default() -> Bindings {
        Bindings::built(&Keymap::new(), Platform::current(), crate::i18n::current().code)
    }
}

impl Bindings {
    fn built(keymap: &Keymap, platform: Platform, language: &'static str) -> Bindings {
        let stored = stored_overrides(keymap);
        let commands = catalog(alternate_redo_shortcut(&stored, platform));

        // The runtime rebuilds its keymap when the generation changes, so it covers every input of the rows
        let mut hasher = DefaultHasher::new();
        keymap.hash(&mut hasher);
        platform.hash(&mut hasher);
        language.hash(&mut hasher);
        // PLAN: ch.A5 says `catalog(&self) -> AppCatalog`; `AppCatalog::new` is fallible and has no empty form, so `catalog` returns `Option<AppCatalog>` and hub-state's `frame_input` passes it only when `Some`.
        let catalog = match AppCatalog::new(commands.clone(), hasher.finish()) {
            Ok(catalog) => Some(catalog),
            Err(error) => {
                log::error!("the shortcut catalog was refused: {error:?}");
                None
            }
        };

        Bindings {
            stored: keymap.clone(),
            language,
            map: keymap_of(commands, stored, platform),
            overrides: Arc::new(overrides(keymap)),
            catalog,
            conflicts: OnceLock::new(),
        }
    }

    /// Follows the stored shortcuts, the platform and the interface language; a no-op while none
    /// changed, so the runtime keeps its keymap.
    pub(crate) fn sync(&mut self, keymap: &Keymap, platform: Platform) {
        let language = crate::i18n::current().code;
        if self.stored != *keymap || self.map.platform() != platform || self.language != language {
            *self = Bindings::built(keymap, platform, language);
        }
    }

    /// The resolved keymap (the menu bar shows its chords).
    pub(crate) fn map(&self) -> &craft::keymap::Keymap {
        &self.map
    }

    /// The overrides for the runtime's key stage ([`overrides`]); the same `Arc` until [`Self::sync`] rebuilds them.
    pub(crate) fn overrides_arc(&self) -> Arc<Overrides> {
        Arc::clone(&self.overrides)
    }

    /// The command catalog for the runtime's key stage, labels in the interface language. `None`
    /// when the runtime refused it (the error is logged).
    pub(crate) fn catalog(&self) -> Option<AppCatalog> {
        self.catalog.clone()
    }

    /// Refresh browser capture from the same bindings the runtime runs.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(crate) fn sync_captured(&self) {
        refresh_captured(&self.stored, self.map.platform(), || alternate_is_bound(&self.map));
    }

    /// The first conflicting action for each shortcut, computed only when a checker needs it. The shortcuts dialog
    /// marks the rows itself; this is what the Settings window's OK and its error read.
    fn conflicts(&self) -> &BTreeMap<&'static str, &'static Binding> {
        self.conflicts.get_or_init(|| bindings().iter().filter_map(|binding| self.find_conflict(binding).map(|other| (binding.id, other))).collect())
    }

    fn find_conflict(&self, b: &Binding) -> Option<&'static Binding> {
        let clash = self.map.conflicts_with(&CommandRef::new(b.id)).into_iter().find(|c| c.kind == ConflictKind::Clash);
        if let Some(clash) = clash {
            return bindings().iter().find(|x| x.id == clash.b.0.id);
        }

        reserved_by(parse(shortcut(&self.stored, b)?)?)
    }
}

/// Bind `b` to `value` ("" = no shortcut); the default is stored as no override.
pub fn rebind(keymap: &mut Keymap, b: &Binding, value: &str) {
    if b.default.unwrap_or("") == value {
        keymap.remove(b.id);
    } else {
        keymap.insert(b.id.to_owned(), value.to_owned());
    }
}

/// The keymap, platform and shortcuts for the web build's `keydown` listener.
static CAPTURED: std::sync::Mutex<Option<(Keymap, Platform, Vec<KeyboardShortcut>)>> = std::sync::Mutex::new(None);

/// Refresh [`captured`] from stored shortcuts for the current platform.
pub fn sync_captured(keymap: &Keymap) {
    let platform = Platform::current();
    refresh_captured(keymap, platform, || alternate_is_bound(&resolved(keymap, platform)));
}

fn alternate_is_bound(map: &craft::keymap::Keymap) -> bool {
    !matches!(map.lookup(&ALTERNATE_REDO_SHORTCUT, false, &Active::NONE), Lookup::None)
}

fn refresh_captured(keymap: &Keymap, platform: Platform, alternate_bound: impl FnOnce() -> bool) {
    let mut captured = CAPTURED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if captured.as_ref().is_some_and(|(stored, stored_platform, _)| stored == keymap && *stored_platform == platform) {
        return;
    }

    // Copy, cut and paste stay with the browser because egui reads clipboard events
    let clipboard = [Key::C, Key::V, Key::X];
    let mut keys: Vec<KeyboardShortcut> = bindings()
        .iter()
        .filter_map(|binding| parse(shortcut(keymap, binding)?))
        .filter(|chord| chord.effective(platform) != ALTERNATE_REDO_SHORTCUT)
        .map(|chord| chord.to_egui_shortcut())
        .filter(|shortcut| {
            let function_key = shortcut.logical_key.name().strip_prefix('F').is_some_and(|number| number.parse::<u8>().is_ok());
            let clipboard_key = shortcut.modifiers.command && !shortcut.modifiers.shift && clipboard.contains(&shortcut.logical_key);
            (shortcut.modifiers.command || shortcut.modifiers.alt || function_key) && !clipboard_key
        })
        .collect();

    // Only admitted bindings can claim the alternate for the app
    if alternate_bound() {
        keys.push(ALTERNATE_REDO_SHORTCUT.to_egui_shortcut());
    }

    log::debug!("browser shortcuts taken over: {}", keys.len());
    *captured = Some((keymap.clone(), platform, keys));
}

/// Whether a key press is one of the app's shortcuts the browser must leave alone.
pub fn captured(mods: Modifiers, key: Key) -> bool {
    let captured = CAPTURED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some((_, platform, keys)) = captured.as_ref() else { return false };

    keys.iter().filter(|shortcut| shortcut.logical_key == key).any(|shortcut| {
        // Undo and Redo distinguish Shift on the same letter
        if key == Key::Z {
            Mods::from_egui(&mods, *platform) == Mods::from_egui(&shortcut.modifiers, *platform)
        } else {
            mods.matches_logically(shortcut.modifiers)
        }
    })
}

/// The mouse shortcuts of the viewports the reference lists on its Shortcuts page, as (action,
/// binding). The viewports read these gestures from code, so the rows are shown and not editable.
pub const MOUSE_SHORTCUTS: [(&str, &str); 9] = [
    ("Use tool", "Left"),
    ("Camera rotate", "Alt+Left"),
    ("Camera snap rotate", "Alt+Shift+Left"),
    ("Camera translate", "Alt+Middle"),
    ("Camera translate (alt.)", "Ctrl+Alt+Left"),
    ("Camera zoom", "Alt+Right"),
    ("Rotate environment", "Shift+Right"),
    ("Auto focus", "Ctrl+Middle"),
    ("Context menu", "Right"),
];

/// The hold-key modifiers the reference lists on its Shortcuts page, as (action, key); not editable yet.
pub const MODIFIER_SHORTCUTS: [(&str, &str); 2] = [("Ignore stencil mask", "N"), ("Resume previous stroke", "A")];

/// Whether the shortcuts in `edited` (kept in step with the working copy) have an item that
/// shares its shortcut with another.
pub(crate) fn has_conflict(edited: &Bindings) -> bool {
    !edited.conflicts().is_empty()
}

/// Follow `keymap` with the checker of the Settings window.
pub(crate) fn follow(edited: &mut Bindings, keymap: &Keymap, ctx: &egui::Context) {
    edited.sync(keymap, craft::keymap::egui::platform(ctx));
}

/// The mouse gestures and hold keys of the viewports, as (gesture, what it does) rows for the
/// shortcuts dialog. The hold keys come from the constants the viewport reads, so a rebound hold key
/// is named from the same constant.
pub fn fixed_gestures() -> Vec<(String, String)> {
    let stencil = crate::viewport::STENCIL_KEY.name();
    let clone = crate::viewport::CLONE_SOURCE_KEY.name();
    let pick = crate::viewport::PICK_LAYER_KEY.name();
    let keyed = |template: &str| trf(template, &[("key", &stencil)]);
    vec![
        (tr("Alt + LMB drag").into(), tr("Orbit").into()),
        (tr("Alt + Shift + LMB drag").into(), tr("Camera snap rotate").into()),
        (tr("RMB drag").into(), tr("Orbit (3D view)").into()),
        (tr("MMB drag / Alt + MMB").into(), tr("Pan").into()),
        (tr("Wheel / Alt + RMB drag").into(), tr("Zoom").into()),
        (tr("Shift + RMB drag").into(), tr("Turn the environment light (3D view)").into()),
        (tr("LMB").into(), tr("Paint with the current tool").into()),
        (tr("Shift + LMB").into(), tr("Paint a straight line from where the last stroke ended").into()),
        (tr("Ctrl + Shift + LMB").into(), tr("Draw snapped straight lines").into()),
        (tr("Shift + wheel").into(), tr("Brush size").into()),
        (tr("Ctrl + wheel").into(), tr("Brush size (wheel up smaller, down larger)").into()),
        (tr("Ctrl + RMB drag").into(), tr("Brush size (left/right) and hardness (up/down)").into()),
        (tr("Ctrl + LMB drag").into(), tr("Brush flow (left/right) and angle (up/down)").into()),
        (tr("Ctrl + Shift + RMB drag").into(), tr("Brush size and hardness in fine steps").into()),
        (keyed("{key} + LMB drag"), tr("Rotate the stencil").into()),
        (keyed("{key} + RMB drag"), tr("Scale the stencil").into()),
        (keyed("{key} + MMB drag"), tr("Move the stencil").into()),
        (trf("{key} + LMB", &[("key", &clone)]), tr("Clone: pick the point to copy from").into()),
        (trf("{key} + LMB", &[("key", &pick)]), tr("Select the layer under the cursor; several there: pick one from a list").into()),
        (tr("Click (Path tool)").into(), tr("Path: add a point; on the curve it inserts one").into()),
        (tr("LMB drag on a point (Path tool)").into(), tr("Path: move the point").into()),
        (tr("Click the first point (Path tool)").into(), tr("Path: close it (needs 3 points)").into()),
        ("Enter".into(), tr("Path: apply it with the brush").into()),
        ("Backspace".into(), tr("Path: remove the selected or last point").into()),
        ("Esc".into(), tr("Cancel the stroke").into()),
        (tr("Esc (Path tool)").into(), tr("Path: cancel it").into()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::keymap::Key as K;

    #[test]
    fn the_browser_leaves_app_shortcuts_alone_but_keeps_the_clipboard() {
        let mut keymap = Keymap::new();
        keymap.insert("file.close".into(), "Alt+W".into());

        keymap.insert("edit.undo".into(), String::new());
        let mut resolved = bindings_for(&keymap);
        resolved.sync_captured();

        let ctrl = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
        assert!(captured(ctrl, Key::S) && captured(ctrl, Key::O) && captured(ctrl, Key::D));
        assert!(captured(Modifiers { shift: true, ..ctrl }, Key::Z), "the second Redo key is taken over too");
        assert!(captured(Modifiers::NONE, Key::F9) && captured(Modifiers::ALT, Key::W));
        assert!(!captured(ctrl, Key::C) && !captured(ctrl, Key::V) && !captured(ctrl, Key::X), "clipboard keys reach the browser");
        assert!(!captured(Modifiers::NONE, Key::M) && !captured(Modifiers::NONE, Key::F), "plain keys need no capture");

        keymap.remove("edit.undo");
        keymap.insert("edit.redo".into(), String::new());
        resolved.sync(&keymap, Platform::Windows);
        resolved.sync_captured();
        assert!(!captured(Modifiers { shift: true, ..ctrl }, Key::Z), "clearing Redo gives its second key back");

        keymap.insert("file.save".into(), "Control+Shift+Z".into());
        resolved.sync(&keymap, Platform::Windows);
        resolved.sync_captured();
        assert!(captured(Modifiers { shift: true, ..ctrl }, Key::Z), "a custom binding also takes the key from the browser");

        resolved.sync(&Keymap::new(), Platform::Mac);
        resolved.sync_captured();

        let command = Modifiers::MAC_CMD | Modifiers::COMMAND;
        assert!(captured(command | Modifiers::SHIFT, Key::Z));
        assert!(!captured(ctrl | Modifiers::SHIFT, Key::Z), "physical Control on macOS does not run Redo");
    }

    #[test]
    fn gesture_rows_name_the_hold_keys_and_cover_every_gesture() {
        let rows = fixed_gestures();
        let has = |gesture: &str, what: &str| rows.iter().any(|(g, w)| g == gesture && w.contains(what));
        let (s, v) = (crate::viewport::STENCIL_KEY.name(), crate::viewport::CLONE_SOURCE_KEY.name());
        assert!(has(&format!("{s} + LMB drag"), "Rotate") && has(&format!("{s} + RMB drag"), "Scale") && has(&format!("{s} + MMB drag"), "Move"));
        assert!(has(&format!("{v} + LMB"), "Clone"));
        assert!(has(&format!("{} + LMB", crate::viewport::PICK_LAYER_KEY.name()), "Select the layer"));
        for (gesture, what) in [
            ("Shift + LMB", "straight line"),
            ("Shift + RMB drag", "environment light"),
            ("Enter", "apply"),
            ("Backspace", "remove"),
            ("Esc (Path tool)", "cancel"),
            ("Click the first point (Path tool)", "close"),
            ("LMB drag on a point (Path tool)", "move"),
            ("Click (Path tool)", "add a point"),
        ] {
            assert!(has(gesture, what), "no row {gesture} / {what}");
        }
        let mut seen = std::collections::HashSet::new();
        assert!(rows.iter().all(|(g, w)| seen.insert((g.clone(), w.clone()))), "duplicate row");
    }

    #[test]
    fn shortcuts_round_trip_through_parse_and_format() {
        for b in bindings() {
            if let Some(s) = b.default {
                let chord = parse(s).unwrap_or_else(|| panic!("{} has an unparsable shortcut {s}", b.id));
                assert_eq!(format_shortcut(&chord.to_egui_shortcut()), s);
            }
        }
        for s in ["Ctrl+Shift+Alt+F12", "Alt+OpenBracket", "Shift+Delete", "Ctrl+9"] {
            assert_eq!(parse(s).map(|chord| format_shortcut(&chord.to_egui_shortcut())).as_deref(), Some(s));
        }
        assert!(parse("Ctrl+").is_none() && parse("Ctrl+NoSuchKey").is_none());
    }

    fn bindings_for(keymap: &Keymap) -> Bindings {
        let mut out = Bindings::default();
        out.sync(keymap, Platform::Windows);
        out
    }

    fn binding(id: &str) -> &'static Binding {
        bindings().iter().find(|b| b.id == id).unwrap()
    }

    /// The other action `b` shares its shortcut with in `checker`: what makes the Settings window refuse OK
    fn conflict(checker: &Bindings, b: &Binding) -> Option<&'static Binding> {
        checker.conflicts().get(b.id).copied()
    }

    /// The command a press of `chord` runs with `keymap`'s shortcuts: the catalog and overrides the
    /// runtime's key stage gets.
    fn runs_on(keymap: &Keymap, platform: Platform, chord: Chord) -> Option<String> {
        match resolved(keymap, platform).lookup(&chord, false, &Active::NONE) {
            Lookup::Run(command) => Some(command.id),
            _ => None,
        }
    }

    fn runs(keymap: &Keymap, mods: Mods, key: K) -> Option<String> {
        runs_on(keymap, Platform::Windows, Chord::new(mods, key))
    }

    const CMD_SHIFT: Mods = Mods { shift: true, ..Mods::CMD };

    #[test]
    fn default_shortcuts_do_not_conflict() {
        assert!(Bindings::default().catalog().is_some(), "the runtime accepts the shortcut catalog");
        let resolved = bindings_for(&Keymap::new());
        for b in bindings() {
            assert!(conflict(&resolved, b).is_none(), "{} shares its default shortcut", b.id);
        }
    }

    #[test]
    fn rebinding_detects_conflicts_and_resets() {
        let (save, undo) = (binding("file.save"), binding("edit.undo"));
        let mut keymap = Keymap::new();
        rebind(&mut keymap, save, "Ctrl+Z");
        let resolved = bindings_for(&keymap);
        assert_eq!(conflict(&resolved, save).map(|b| b.id), Some("edit.undo"));
        assert_eq!(conflict(&resolved, undo).map(|b| b.id), Some("file.save"));
        assert_eq!(shortcut_of(&keymap, "file.save"), Some("Ctrl+Z"));
        // Unbinding clears the conflict; binding back to the default drops the override.
        rebind(&mut keymap, save, "");
        assert_eq!(shortcut_of(&keymap, "file.save"), None);
        assert!(conflict(&bindings_for(&keymap), undo).is_none());
        rebind(&mut keymap, save, "Ctrl+S");
        assert!(keymap.is_empty());
    }

    #[test]
    fn a_stored_shortcut_on_a_shifted_symbol_runs_on_that_press() {
        for (stored, typed, physical, mods) in [
            ("Shift+Colon", K::Colon, K::Semicolon, Mods::SHIFT),
            ("Shift+Exclamationmark", K::Exclamationmark, K::Num1, Mods::SHIFT),
            ("Shift+Questionmark", K::Questionmark, K::Slash, Mods::SHIFT),
            ("Ctrl+Shift+Plus", K::Plus, K::Equals, CMD_SHIFT),
        ] {
            let keymap = Keymap::from([("file.save".into(), stored.into())]);
            let press = KeyInput::new(mods).with_typed(typed).with_physical(physical);
            let chord = Layout::new().resolve(&press).unwrap_or_else(|| panic!("the press for {stored} names no key"));
            assert_eq!(runs_on(&keymap, Platform::Windows, chord).as_deref(), Some("file.save"), "{stored}");
        }
    }

    #[test]
    fn a_second_default_key_yields_to_the_stored_shortcuts() {
        let second = |keymap: &Keymap| runs(keymap, CMD_SHIFT, K::Z);
        let mut keymap = Keymap::new();

        assert_eq!(second(&keymap).as_deref(), Some("edit.redo"));
        assert_eq!(runs(&keymap, Mods::CMD, K::Y).as_deref(), Some("edit.redo"));
        assert_eq!(shortcut_of(&keymap, "edit.redo"), Some("Ctrl+Y"), "menus keep showing the first key");

        // Another item the user put on that key keeps it, without a shared-shortcut warning
        keymap.insert("file.save".into(), "Ctrl+Shift+Z".into());
        assert_eq!(second(&keymap).as_deref(), Some("file.save"));
        assert!(conflict(&bindings_for(&keymap), binding("file.save")).is_none());

        // Changing or clearing Redo replaces both of its keys
        for stored in ["F7", ""] {
            keymap = Keymap::from([("edit.redo".into(), stored.into())]);
            assert_eq!(second(&keymap), None, "Redo stored as {stored:?}");
        }

        rebind(&mut keymap, binding("edit.redo"), "Ctrl+Y");

        assert_eq!(second(&keymap).as_deref(), Some("edit.redo"), "reset restores the second key");
    }

    #[test]
    fn an_unreadable_redo_setting_falls_back_to_both_defaults() {
        let keymap = Keymap::from([("edit.redo".into(), "UnknownFutureKey".into())]);

        assert_eq!(runs(&keymap, Mods::CMD, K::Y).as_deref(), Some("edit.redo"));
        assert_eq!(runs(&keymap, CMD_SHIFT, K::Z).as_deref(), Some("edit.redo"));
    }

    #[test]
    fn an_unknown_command_does_not_take_redos_second_key() {
        let keymap = Keymap::from([("removed.command".into(), "Ctrl+Shift+Z".into())]);

        assert_eq!(runs(&keymap, CMD_SHIFT, K::Z).as_deref(), Some("edit.redo"));
    }

    #[test]
    fn a_platform_equivalent_stored_shortcut_takes_redos_second_key() {
        let keymap = Keymap::from([("file.save".into(), "Control+Shift+Z".into())]);

        assert_eq!(runs(&keymap, CMD_SHIFT, K::Z).as_deref(), Some("file.save"));
        assert!(conflict(&bindings_for(&keymap), binding("file.save")).is_none());
    }

    #[test]
    fn a_shadowed_override_does_not_take_redos_second_key() {
        let mut keymap = Keymap::from([("file.save {}".into(), "Ctrl+Shift+Z".into()), ("file.save".into(), "F7".into())]);
        let mut checker = bindings_for(&keymap);
        let second = |map: &craft::keymap::Keymap| match map.lookup(&Chord::new(CMD_SHIFT, K::Z), false, &Active::NONE) {
            Lookup::Run(command) => Some(command.id),
            _ => None,
        };

        assert_eq!(second(checker.map()).as_deref(), Some("edit.redo"));
        assert_eq!(runs(&keymap, CMD_SHIFT, K::Z).as_deref(), Some("edit.redo"), "the resolved map agrees");

        keymap.remove("file.save");
        checker.sync(&keymap, Platform::Windows);

        assert_eq!(second(checker.map()).as_deref(), Some("file.save"));
        assert_eq!(runs(&keymap, CMD_SHIFT, K::Z).as_deref(), Some("file.save"), "the resolved map agrees");
    }

    #[test]
    fn a_stored_shortcut_replaces_the_default_and_an_empty_one_unbinds() {
        let mut keymap = Keymap::new();

        // F7 is bound to nothing else, so the stored shortcut alone decides (F5 is Perspective)
        keymap.insert("file.save".into(), "F7".into());
        keymap.insert("edit.undo".into(), String::new());
        assert_eq!(runs(&keymap, Mods::NONE, K::F7).as_deref(), Some("file.save"));
        assert_eq!(runs(&keymap, Mods::CMD, K::S), None);
        assert_eq!(runs(&keymap, Mods::CMD, K::Z), None);
    }

    #[test]
    fn ctrl_in_the_notation_is_the_command_key_on_macos() {
        let keymap = Keymap::from([("file.close".into(), "Control+Shift+Z".into())]);
        let mac = |mods: Mods, key: K| runs_on(&keymap, Platform::Mac, Chord::new(mods, key));
        let control_shift = Mods { shift: true, ..Mods::CTRL };

        assert_eq!(mac(Mods::CMD, K::S).as_deref(), Some("file.save"));
        assert_eq!(mac(Mods::CTRL, K::S), None, "the Control key is another key");
        assert_eq!(mac(CMD_SHIFT, K::Z).as_deref(), Some("edit.redo"));
        assert_eq!(mac(control_shift, K::Z).as_deref(), Some("file.close"));
    }

    #[test]
    fn commands_without_a_default_key_are_listed_unbound_and_filtered_by_their_parameters() {
        for id in ["layer.add.fill", "layer.add.paint", "layer.add.group", "mask.invert", "layer.visible"] {
            let b = binding(id);
            assert!(b.default.is_none() && shortcut(&Keymap::new(), b).is_none(), "{id} is listed without a key");
        }
        assert_eq!(binding("mask.invert").group, "Layers");
        for id in ["textureSet.select", "layer.rename", "tool.select", "layer.list", "project.inspect"] {
            assert!(bindings().iter().all(|b| b.id != id), "{id} cannot run from a key");
        }
        let ids: Vec<_> = bindings().iter().map(|b| b.id).collect();
        let unique: std::collections::BTreeSet<_> = ids.iter().collect();
        assert_eq!(ids.len(), unique.len(), "every id is listed once");
    }

    #[test]
    fn every_listed_item_is_implemented() {
        for b in bindings() {
            assert!(crate::menus::implemented(b.id), "{} is listed but nothing runs it", b.id);
        }
    }

    #[test]
    fn a_command_without_a_default_key_can_be_bound_unbound_and_conflicts() {
        let (invert, save) = (binding("mask.invert"), binding("file.save"));
        let mut keymap = Keymap::new();
        rebind(&mut keymap, invert, "Ctrl+Alt+I");
        assert_eq!(shortcut_of(&keymap, "mask.invert"), Some("Ctrl+Alt+I"));
        assert_eq!(runs(&keymap, Mods { alt: true, ..Mods::CMD }, K::I).as_deref(), Some("mask.invert"));
        assert!(conflict(&bindings_for(&keymap), invert).is_none());

        // Taking the key of a default shortcut is a conflict, on both items
        rebind(&mut keymap, invert, "Ctrl+S");
        let resolved = bindings_for(&keymap);
        assert_eq!(conflict(&resolved, invert).map(|b| b.id), Some("file.save"));
        assert_eq!(conflict(&resolved, save).map(|b| b.id), Some("mask.invert"));

        // Unbinding drops the override of an item that has no default
        rebind(&mut keymap, invert, "");
        assert_eq!(shortcut_of(&keymap, "mask.invert"), None);
        assert!(conflict(&bindings_for(&keymap), save).is_none());
    }

    #[test]
    fn a_saved_keymap_from_before_every_command_was_bindable_still_loads() {
        let old: Keymap = serde_json::from_str(r#"{"file.save":"F5","edit.undo":"","ui.layout.3d":"Ctrl+Shift+H"}"#).unwrap();
        assert_eq!(runs(&old, Mods::NONE, K::F5).as_deref(), Some("file.save"));
        assert_eq!(runs(&old, Mods::CMD, K::Z), None);
        assert_eq!(shortcut_of(&old, "ui.layout.3d"), Some("Ctrl+Shift+H"));
        assert_eq!(shortcut_of(&old, "mask.invert"), None);
    }

    #[test]
    fn the_first_item_listed_wins_a_shared_shortcut() {
        let keymap = Keymap::from([("file.save".into(), "Ctrl+Z".into())]);
        let first = bindings().iter().find(|b| matches!(b.id, "file.save" | "edit.undo")).unwrap().id;
        assert_eq!(runs(&keymap, Mods::CMD, K::Z).as_deref(), Some(first));
    }
}
