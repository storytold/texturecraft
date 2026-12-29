//! The Log panel: the session's messages under a General and an Assets tab, one per channel

use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use craft::keymap::CommandRef;
use craft::theme::{TypeRole, Variant};
use craft::ui::buttons::{ActiveLook, IconButton, TextToggleLook};
use craft::ui::choice::Segmented;
use craft::ui::contract::{
    Bind, Entry, Gap, Pad, PadEdges, Props as _, Show as _, ShowCollection as _, ShowContainer as _, Sizing, TooltipSpec, WordSetCx as _,
};
use craft::ui::display::{Divider, Text};
use craft::ui::layout_components::Stack;
use craft::ui::list::{EventLevel, EventList, EventListLayout, EventLog, EventLogState, EventWords, ListRow, LogEvent, LogListLook};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::runtime::env::with_env;
use craft::ui::style::SurfaceKind;
use egui::Ui;
use texturecraft_engine::log::{LogEntry, LogLevel};

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};
use crate::project_form::NOT_AVAILABLE;

mod log_channel;
mod log_width_cache;

pub use log_channel::LogChannel;
use log_width_cache::LogWidthCache;

/// The width and spacing of the Log panel's horizontal scrollbar
const LOG_SCROLLBAR_WIDTH: f32 = 8.0;
const LOG_SCROLLBAR_OUTER_MARGIN: f32 = 2.0;
const LOG_SCROLLBAR_INNER_MARGIN: f32 = 1.0;

/// The channel a log entry belongs to: entries about assets go to the Assets tab
pub fn channel_of(entry: &LogEntry) -> LogChannel {
    if entry.is_asset() { LogChannel::Assets } else { LogChannel::General }
}

/// The list's level of a log level
fn level_of(level: LogLevel) -> EventLevel {
    match level {
        LogLevel::Info => EventLevel::Info,
        LogLevel::Warning => EventLevel::Warning,
        LogLevel::Error => EventLevel::Error,
    }
}

/// The events of one channel, oldest first, keyed by the log's occurrence ids so a selection survives new lines and removals
fn events_of(app: &TextureCraftApp, channel: LogChannel) -> Vec<LogEvent> {
    app.session
        .log
        .entries_after(0)
        .filter(|(_, entry)| channel_of(entry) == channel)
        .map(|(id, entry)| {
            let time_ms = u64::try_from(entry.time.timestamp_millis()).unwrap_or_default();
            LogEvent::new(id, level_of(entry.level), entry.source.clone(), entry.line(), time_ms)
        })
        .collect()
}

/// Remove the log entries `remove` says yes to, given each entry's occurrence id; the removed ids leave the selection
fn remove_entries(app: &mut TextureCraftApp, mut remove: impl FnMut(u64, &LogEntry) -> bool) {
    let decisions: Vec<(u64, bool)> = app.session.log.entries_after(0).map(|(id, entry)| (id, remove(id, entry))).collect();
    let removed: HashSet<u64> = decisions.iter().filter(|(_, dropped)| *dropped).map(|(id, _)| *id).collect();
    let mut at = 0;
    app.session.log.retain(|_| {
        let keep = decisions.get(at).is_none_or(|(_, dropped)| !dropped);
        at += 1;
        keep
    });

    let selection = &mut app.ui.log_selection;
    selection.items.retain(|id| !removed.contains(id));
    if selection.lead.is_some_and(|id| removed.contains(&id)) {
        selection.lead = None;
    }
    if selection.anchor.is_some_and(|id| removed.contains(&id)) {
        selection.anchor = None;
    }
}

/// The General and Assets tabs share the panel's available width.
fn channel_tabs(app: &mut TextureCraftApp, ui: &mut Ui) {
    let entries = LogChannel::ALL.map(|channel| Entry::new(channel, tr(channel.name()).to_owned()));
    let shown = with_env(
        ui,
        |overrides| {
            overrides.values.set(TextToggleLook::new(ActiveLook::Control));
        },
        |ui| Segmented::new(tr("Log channel"), Bind::given(app.ui.log_channel), &entries).sizing(Sizing::FillWidth).show(ui),
    );
    if let Some(channel) = shown.events.committed().copied() {
        app.ui.log_channel = channel;
        app.ui.log_selection = Default::default();
    }
}

/// The Assets tab's warnings filter, which is not available yet
fn warnings_filter(ui: &mut Ui) {
    let tip = TooltipSpec::new(tr("Warnings").to_owned()).disabled_text(tr(NOT_AVAILABLE).to_owned());
    IconButton::new(craft::behavior::IconId::new("warning"))
        .variant(Variant::SECONDARY)
        .label(tr("Warnings").to_owned())
        .enabled(false)
        .tooltip(tip)
        .show(ui);
}

/// The context menu of a line and of the list's empty space: Copy, then Clear (General) or Clear all and Clear selected (Assets)
fn menu_rows(app: &mut TextureCraftApp, ui: &mut Ui, shown: LogChannel) {
    MenuItem::command(CommandRef::new("edit.copy")).show(ui);
    Divider::horizontal().show(ui);
    match shown {
        LogChannel::General => {
            if MenuItem::new(tr("Clear").to_owned()).show(ui).ran {
                remove_entries(app, |_, entry| channel_of(entry) == LogChannel::General);
            }
        }
        LogChannel::Assets => {
            if MenuItem::new(tr("Clear all").to_owned()).show(ui).ran {
                remove_entries(app, |_, entry| channel_of(entry) == LogChannel::Assets);
            }
            let chosen: HashSet<u64> = app.ui.log_selection.items.iter().copied().collect();
            if MenuItem::new(tr("Clear selected").to_owned()).show(ui).ran {
                remove_entries(app, |id, entry| channel_of(entry) == LogChannel::Assets && chosen.contains(&id));
            }
        }
    }
}

/// The Log panel body (a dock tab or rail popup)
pub(crate) fn body(app: &mut TextureCraftApp, ui: &mut Ui) {
    Stack::new().fill().gap(Gap::None).pad(Pad::Control).pad_edges(PadEdges::Inline).show(ui, |ui, _| {
        channel_tabs(app, ui);
        Stack::new().fill().gap(Gap::None).surface(SurfaceKind::Well).pad(Pad::Tight).show(ui, |ui, _| {
            entries(app, ui);
        });
    });
}

fn entries(app: &mut TextureCraftApp, ui: &mut Ui) {
    let shown = app.ui.log_channel;
    if shown == LogChannel::Assets {
        warnings_filter(ui);
        Divider::horizontal().show(ui);
    }

    let events = events_of(app, shown);
    let log = EventLog::new(&events, &EventLogState::default()).oldest_first();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let cache_id = ui.make_persistent_id(("log-width-cache", shown.name()));
    let mut widths = ui.ctx().data(|data| data.get_temp::<LogWidthCache>(cache_id).unwrap_or_default());
    let widest = widths.widest(&app.session.log, app.session.log_id, ui.ctx().pixels_per_point(), font_key(ui, &font), shown, |entry| {
        ui.painter().layout_no_wrap(entry.line(), font.clone(), ui.visuals().text_color()).size().x
    });
    ui.ctx().data_mut(|data| data.insert_temp(cache_id, widths));

    let content_width = widest + 2.0 * ui.spacing().item_spacing.x;
    // Register a background hit target before the list, so its rows retain pointer priority while blank viewport
    // space still reaches the same context menu.
    let menu_response = ui.interact(ui.available_rect_before_wrap(), ui.make_persistent_id(("log-menu", shown.name())), egui::Sense::click());
    let old_scroll_style = ui.spacing().scroll;
    ui.spacing_mut().scroll = egui::style::ScrollStyle {
        bar_width: LOG_SCROLLBAR_WIDTH,
        bar_outer_margin: LOG_SCROLLBAR_OUTER_MARGIN,
        bar_inner_margin: LOG_SCROLLBAR_INNER_MARGIN,
        ..egui::style::ScrollStyle::solid()
    };
    let scroll = egui::ScrollArea::horizontal()
        .id_salt(("log-horizontal", shown.name()))
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .horizontal_scroll_bar_label(tr("Log horizontal scrollbar"))
        .show(ui, |ui| {
            ui.spacing_mut().scroll = old_scroll_style;
            ui.set_min_width(content_width.max(ui.available_width()));
            if events.is_empty() {
                if shown == LogChannel::General {
                    Text::new(tr("No general log messages").to_owned()).show(ui);
                }
                None
            } else {
                Some(with_env(
                    ui,
                    |overrides| {
                        overrides.values.set(LogListLook::Plain);
                    },
                    |ui| {
                        EventList::new(tr("Log lines").to_owned())
                            .layout(EventListLayout::Console)
                            .selection(Bind::bound(&mut app.ui.log_selection))
                            .show_items(ui, &log, &mut |_, icx| match log.event(icx.at) {
                                Some(event) => event.console_row(&icx.words::<EventWords>(), icx.format()).role(TypeRole::Body),
                                None => ListRow::spacer(),
                            })
                            .response
                    },
                ))
            }
        });
    ui.spacing_mut().scroll = old_scroll_style;
    // The EventList response only spans its measured content. Union it with the background response so the whole panel
    // reaches the menu, including space below the last line or the empty-state message.
    let menu_response = match scroll.inner {
        Some(list) => menu_response.union(list),
        None => menu_response,
    };
    Menu::context(tr("Log menu").to_owned(), &menu_response).show(ui, |ui, _| menu_rows(app, ui, shown));
}

/// The proportional font definitions can change when the user switches language or a font set arrives.
fn font_key(ui: &Ui, font: &egui::FontId) -> u64 {
    ui.fonts(|fonts| {
        let mut hasher = std::hash::DefaultHasher::new();
        font.size.to_bits().hash(&mut hasher);
        font.family.hash(&mut hasher);
        fonts.definitions().families.get(&egui::FontFamily::Proportional).hash(&mut hasher);
        hasher.finish()
    })
}

/// Render the session log as text, preserving each entry's occurrence time, severity and source.
pub(crate) fn log_text(entries: &[LogEntry]) -> String {
    use std::fmt::Write as _;

    const UTC_FORMAT: &str = "%Y-%m-%dT%H:%M:%S%.6fZ";
    let mut text = String::from("TextureCraft log, exported ");
    let _ = chrono::Utc::now().naive_utc().format(UTC_FORMAT).write_to(&mut text);
    text.push('\n');

    for entry in entries {
        let timestamp = entry.time.naive_utc().format(UTC_FORMAT);
        for line in entry.message.split('\n') {
            text.push('[');
            let _ = timestamp.write_to(&mut text);
            let _ = writeln!(text, "] {:5} [{}] {line}", entry.level.as_str(), entry.source);
        }
    }

    text
}

/// Open the current run's log in the desktop's text-file handler.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn show_log(app: &mut TextureCraftApp, ctx: &egui::Context) {
    let result = match app.session_log_file.as_mut() {
        Some(file) => file.sync(app.session.log_id, &app.session.log).map(|()| file.path.clone()).map_err(|error| error.to_string()),
        None => Err(tr("No session log file is available").to_owned()),
    };
    if let Err(error) = result.and_then(|path| app.reveal_in_folder(ctx, &path)) {
        app.toast(trf("Could not open the log: {error}", &[("error", &error)]), true);
    }
}

/// The browser has no file handler: the log is saved as a download instead.
#[cfg(target_arch = "wasm32")]
pub(crate) fn show_log(app: &mut TextureCraftApp, _: &egui::Context) {
    export_log(app);
}

/// Help ▸ Export log...: saves the whole log to a text file chosen in a save dialog.
pub(crate) fn export_log(app: &mut TextureCraftApp) {
    let text = log_text(app.session.log.entries());
    #[cfg(not(target_arch = "wasm32"))]
    let text = if let Some(file) = &mut app.session_log_file {
        match file.sync(app.session.log_id, &app.session.log).and_then(|()| file.text()) {
            Ok(lines) => format!("{}{lines}", log_text(&[])),
            Err(error) => {
                app.toast(trf("Could not export the log: {error}", &[("error", &error)]), true);
                return;
            }
        }
    } else {
        text
    };
    let backend = app.render_state.as_ref().map(|state| format!("{:?}", state.adapter.get_info().backend)).unwrap_or_else(|| "CPU".into());
    let name =
        format!("Log_TextureCraft_{}_{}_{}_{}.txt", env!("CARGO_PKG_VERSION"), chrono::Utc::now().format("%Y-%m-%d_%H-%M-%S"), std::env::consts::OS, backend);
    #[cfg(not(target_arch = "wasm32"))]
    {
        use crate::file_dialogs::Bound;
        let request = craft::host::PickRequest::save("log").filter(tr("Text file"), &["txt"]).file_name(&name);
        app.ask_file(request, Bound::App, move |app, paths| {
            let Some(path) = paths.first() else { return };
            match std::fs::write(path, &text) {
                Ok(()) => app.toast(trf("Exported the log to {path}", &[("path", &path.display().to_string())]), false),
                Err(e) => app.toast(trf("Could not export the log: {error}", &[("error", &e.to_string())]), true),
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    match crate::web_files::download(&name, text.as_bytes()) {
        Ok(()) => app.toast(tr("Exported the log"), false),
        Err(e) => app.toast(trf("Could not export the log: {error}", &[("error", &e)]), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_text_keeps_distinct_recorded_times_and_levels() {
        let entries = [
            LogEntry {
                time: chrono::DateTime::from_timestamp(1_709_164_799, 0).unwrap(),
                source: "Importer".into(),
                level: LogLevel::Info,
                message: "Loaded".into(),
            },
            LogEntry {
                time: chrono::DateTime::from_timestamp(1_709_164_800, 0).unwrap(),
                source: "Library agent".into(),
                level: LogLevel::Warning,
                message: "Skipped".into(),
            },
        ];

        let text = log_text(&entries);

        assert_eq!(
            text.lines().skip(1).collect::<Vec<_>>(),
            ["[2024-02-28T23:59:59.000000Z] INFO  [Importer] Loaded", "[2024-02-29T00:00:00.000000Z] WARN  [Library agent] Skipped"]
        );
    }
}
