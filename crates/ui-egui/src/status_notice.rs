//! The status bar's kept notice: the project's last warning or error, until a newer one or another project

use egui::{RichText, Ui};
use egui_phosphor::regular as ic;
use texturecraft_engine::{LogEntry, LogLevel, Session};

use crate::TextureCraftApp;
use crate::docking::Panel;
use crate::i18n::tr;
use crate::theme::Tokens;

/// Text size of the notice, the same as the status bar's other items
const NOTICE_TEXT_SIZE: f32 = 11.0;

/// The newest warning or error in the open project's log
pub fn latest(session: &Session) -> Option<&LogEntry> {
    session.log.entries().iter().rev().find(|entry| entry.level != LogLevel::Info)
}

/// Put a failed command's message in the Log, once while the same failure repeats (a drag that keeps failing)
pub fn log_failure(session: &mut Session, id: &str, error: &str) {
    let last = session.log.entries().last();
    if last.is_some_and(|entry| entry.level == LogLevel::Error && entry.source == id && entry.message == error) {
        return;
    }

    session.log.error(id, error);
}

/// The notice after the status bar's other items: icon and message in the level's colour, a click opens the Log
pub fn show(app: &mut TextureCraftApp, ui: &mut Ui) {
    let Some(entry) = latest(&app.session) else { return };

    let tokens = Tokens::get(ui.ctx());
    let (icon, color) = if entry.level == LogLevel::Error { (ic::X_CIRCLE, tokens.danger) } else { (ic::WARNING, tokens.warning) };
    let text = format!("{icon} {}", entry.message);
    let notice = ui.add(egui::Button::new(RichText::new(text).size(NOTICE_TEXT_SIZE).color(color)).frame(false).truncate());
    ui.ctx().accesskit_node_builder(notice.id, |node| node.set_live(egui::accesskit::Live::Polite));
    if notice.on_hover_text(tr("Open the Log")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        crate::rail_popup::open(app, Panel::Log);
    }
    ui.separator();
}
