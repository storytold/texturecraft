//! The strip at the bottom of the Assets panel while the engine keeps the asset deleted last: what happened, and Undo, which brings it back

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align, FontId, Layout, Rect, RichText, Stroke, Ui, vec2};
use egui_phosphor::regular as ic;
use serde_json::json;
use texturecraft_engine::asset_trash::TrashedAsset;

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::theme::Tokens;

/// The strip's height and the air at its ends, in points
const HEIGHT: f32 = 26.0;
const END_PADDING: f32 = 6.0;
/// The strip's text size and its icons' size, in points
const TEXT_SIZE: f32 = 12.0;
const ICON_SIZE: f32 = 14.0;
/// The air between the icon, the message and Undo, in points
const GAP: f32 = 6.0;

/// The strip's height while it shows, else 0
pub(crate) fn height(app: &TextureCraftApp) -> f32 {
    if app.session.asset_trash.is_some() { HEIGHT } else { 0.0 }
}

/// The command that brings `trashed` back
fn restore_command(trashed: &TrashedAsset) -> &'static str {
    match trashed {
        TrashedAsset::ProjectImage { .. } => "resource.restore",
        TrashedAsset::SavedBrush { .. } | TrashedAsset::LibraryFile { .. } => "library.restore",
    }
}

/// The strip in `rect`: icon, "Deleted {name}" with the name in the semibold weight, Undo, and an x at the right end
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut Ui, rect: Rect) {
    let Some(trashed) = app.session.asset_trash.as_ref() else { return };

    let name = trashed.name().to_owned();
    let restore = restore_command(trashed);
    let replaced = matches!(trashed, TrashedAsset::SavedBrush { replaced: true, .. });
    let library_file = matches!(trashed, TrashedAsset::LibraryFile { .. });
    let (icon, template) = if replaced { (ic::ARROWS_CLOCKWISE, tr("Replaced {name}")) } else { (ic::TRASH, tr("Deleted {name}")) };

    let tokens = Tokens::get(ui.ctx());
    ui.painter().rect_filled(rect, 0.0, tokens.row);
    ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.0, tokens.separator));

    let (before, after) = template.split_once("{name}").unwrap_or((template, ""));
    let regular = TextFormat::simple(FontId::proportional(TEXT_SIZE), tokens.text);
    let strong = TextFormat::simple(crate::theme::semibold(TEXT_SIZE), tokens.text_strong);
    let mut message = LayoutJob::default();
    message.append(before, 0.0, regular.clone());
    message.append(&name, 0.0, strong);
    message.append(after, 0.0, regular);

    let mut undo = false;
    let mut dismiss = false;
    let content = rect.shrink2(vec2(END_PADDING, 0.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(content).layout(Layout::left_to_right(Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        crate::widgets::decorative_icon(ui, icon, FontId::proportional(ICON_SIZE), tokens.text_dim);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let close = ui.add(egui::Button::new(RichText::new(ic::X).size(ICON_SIZE)).frame(false)).on_hover_text(tr("Dismiss"));
            close.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Dismiss")));
            dismiss = close.clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let link = ui.painter().layout_no_wrap(tr("Undo").to_owned(), FontId::proportional(TEXT_SIZE), tokens.accent);
                message.wrap = TextWrapping::truncate_at_width((ui.available_width() - link.size().x - GAP).max(0.0));
                let message = ui.painter().layout_job(message);
                let (rect, label) = ui.allocate_exact_size(vec2(message.size().x + GAP + link.size().x, HEIGHT), egui::Sense::hover());
                label.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, message.text()));

                // The focus stays where the delete happened, so a screen reader hears the message as a live region
                ui.ctx().accesskit_node_builder(label.id, |node| node.set_live(egui::accesskit::Live::Polite));

                // Undo sits on the message's baseline (the semibold name makes the message's row taller)
                let baseline = |galley: &egui::Galley| galley.rows.first().map_or(0.0, |row| row.pos.y + row.glyphs.first().map_or(0.0, |glyph| glyph.pos.y));
                let message_at = egui::pos2(rect.left(), rect.center().y - message.size().y * 0.5);
                let link_at = egui::pos2(rect.left() + message.size().x + GAP, message_at.y + baseline(&message) - baseline(&link));
                let link_rect = Rect::from_min_size(link_at, link.size());
                let response = ui.interact(link_rect, label.id.with("undo"), egui::Sense::click());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, tr("Undo")));
                if response.hovered() || response.has_focus() {
                    ui.painter().hline(link_rect.x_range(), link_rect.bottom() - 1.0, Stroke::new(1.0, tokens.accent));
                }
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui.painter().galley(message_at, message, tokens.text);
                ui.painter().galley(link_at, link, tokens.accent);
                undo = response.clicked();
            });
        });
    });

    // A restored file is listed again after a rescan
    if undo && app.run(restore, json!({})).is_some() && library_file {
        app.library = None;
    }
    if dismiss {
        app.run("asset.forget", json!({}));
    }
}
