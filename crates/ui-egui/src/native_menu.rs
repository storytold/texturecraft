//! The macOS menu bar: the catalog's menus as AppKit menus (craft-menu), in place of the egui
//! menus in the title strip. Installed once, run before the UI each frame and synced after it.
//! A key equivalent comes back as the key press it was, so the app's shortcuts run it; a click
//! runs the item's command as the egui menu would.

use craft_menu::{CommandRef, Gate, ItemKind, ItemRole, LayoutOptions, MenuBar, MenuRole, NativeMenu, Row, from_items, mac, mac_layout};

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::menus::{CATALOG, TOP, checked, enabled, item_label};

/// A Recent Projects entry; its `path` param is the project to open.
const RECENT: &str = "ui.recent.open";

/// Install the native menu bar; `None` when AppKit refuses it.
pub fn install(ctx: &egui::Context, app: &TextureCraftApp) -> Option<NativeMenu> {
    mac::install(ctx, &mac_layout(&bar(app), &options()).bar)
}

/// The app's name and its translation of the labels the Mac layout writes itself.
fn options() -> LayoutOptions<'static> {
    LayoutOptions::new(crate::os_window::name()).label(&|s| tr(s).to_string())
}

/// Before the UI: grey the menus while a modal window, a file dialog or shortcut recording holds
/// the input, and run the items clicked since the last frame.
pub(crate) fn run(app: &mut TextureCraftApp, ctx: &egui::Context) {
    let modal = crate::docking::input_blocked(app, ctx) || app.file_dialogs.pending() > 0;
    let gate = Gate::default().modal(modal).recording_shortcut(crate::keymap::capturing(ctx)).text_editing(ctx.egui_wants_keyboard_input());
    let Some(menu) = app.native_menu.as_mut() else { return };
    menu.poll(ctx);
    menu.set_gate(gate);
    for command in menu.take_clicks(ctx) {
        match command.params.get("path").and_then(|p| p.as_str()) {
            Some(path) if command.id == RECENT => crate::windows::open_path(app, path),
            _ => crate::menus::invoke(app, ctx, &command.id),
        }
    }
}

/// After the UI: bring the AppKit menus up to date; the bar as it is now is the key, so they are never stale.
pub(crate) fn sync(app: &mut TextureCraftApp) {
    let Some(mut menu) = app.native_menu.take() else { return };
    let bar = bar(app);
    for c in menu.sync_with(&bar, || mac_layout(&bar, &options())) {
        log::info!("menu: {} is {} on macOS and {} in TextureCraft, which keeps it", c.shortcut.portable(), c.system, c.command.id);
    }
    app.native_menu = Some(menu);
}

/// The catalog's menus as they are now: labels, shortcuts, enabled and checked, and the recent projects.
pub(crate) fn bar(app: &TextureCraftApp) -> MenuBar {
    let mut rows = Vec::new();
    let mut recent_done = false;
    for item in CATALOG {
        let path: Vec<&str> = [item.menu].into_iter().chain(item.sub).collect();
        if item.sub == Some("Recent Projects") && !recent_done {
            recent_done = true;
            for p in &app.ui.recent {
                rows.push(Row::new(&path, CommandRef::with_params(RECENT, serde_json::json!({ "path": p })), p.clone()));
            }
            if !app.ui.recent.is_empty() {
                rows.push(Row::separator(&path));
            }
        }
        if item.label == "-" {
            rows.push(Row::separator(&path));
            continue;
        }
        let in_reach = item.sub != Some("More Save Options") || app.session.project_open;
        let mut row = Row::new(&path, CommandRef::new(item.id), item_label(app, item))
            .enabled(in_reach && enabled(app, item.id))
            .kind(checked(app, item.id).map_or(ItemKind::Plain, ItemKind::Check));
        if let Some(chord) = crate::keymap::shortcut_of(&app.ui.keymap, item.id).and_then(crate::keymap::parse) {
            row = row.shortcut(chord);
        }
        rows.push(row);
    }
    let titles: Vec<String> = TOP.iter().map(|t| tr(t).to_string()).collect();
    for row in &mut rows {
        row.path = row.path.iter().map(|p| tr(p).to_string()).collect();
    }
    let mut bar = from_items(&titles.iter().map(String::as_str).collect::<Vec<_>>(), &rows);
    for (top, role) in [("File", MenuRole::File), ("Edit", MenuRole::Edit), ("Window", MenuRole::Window), ("Help", MenuRole::Help)] {
        bar.tag_menu(tr(top), role);
    }
    for (id, role) in [("ui.about", ItemRole::About), ("ui.settings", ItemRole::Settings), ("ui.quit", ItemRole::Quit)] {
        bar.tag_item(&CommandRef::new(id), role);
    }
    bar
}
