//! Polygon Fill's live loop-drag preview.

use egui::{Id, Pos2, Rect, Sense, Stroke, Ui, WidgetInfo};

use craft::ui::runtime::env::Env;

use crate::i18n::trf;

/// A partial-loop selection being dragged in the 3D viewport.
pub(crate) struct LoopPreview {
    pub(crate) start: Pos2,
    pub(crate) end: Pos2,
    pub(crate) polygons: usize,
}

/// Paint and announce the live polygon count for a partial-loop drag.
pub(crate) fn paint_loop_preview(ui: &Ui, rect: Rect, preview: Option<LoopPreview>) {
    let Some(preview) = preview else { return };
    let colors = crate::projection_preview::PreviewColors::of(&Env::of(ui).tokens);
    let painter = ui.painter_at(rect);
    painter.line_segment([preview.start, preview.end], Stroke::new(2.0, colors.accent));
    let label = trf("{count} polygons", &[("count", &preview.polygons)]);
    let galley = painter.layout_no_wrap(label.clone(), egui::TextStyle::Body.resolve(ui.style()), colors.text);
    let label_size = galley.size() + egui::vec2(12.0, 8.0);
    let anchor = (preview.end + egui::vec2(12.0, 12.0)).clamp(rect.min, rect.min.max(rect.max - label_size));
    let background = Rect::from_min_size(anchor, label_size);
    painter.rect_filled(background, 4.0, tokens.viewport);
    painter.galley(anchor + egui::vec2(6.0, 4.0), galley, colors.text);
    let notice = ui.interact(background, Id::unique("polygon_fill_preview_count"), Sense::empty());
    notice.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, label.as_str()));
    ui.ctx().accesskit_node_builder(notice.id, |node| node.set_live(egui::accesskit::Live::Polite));
}
