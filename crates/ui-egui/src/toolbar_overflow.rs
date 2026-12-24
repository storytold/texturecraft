//! Explicit page controls for a horizontal toolbar whose members do not fit.

use craft::behavior::IconId;
use craft::ui::buttons::IconButton;
use craft::ui::contract::{Props as _, Show as _, TooltipSpec};
use egui::{Ui, vec2};

use crate::i18n::tr;

/// Shows `content` in a horizontal scroll region with paging arrows only while its natural width overflows.
pub(crate) fn show<R>(ui: &mut Ui, key: &'static str, content: impl FnOnce(&mut Ui) -> R) -> (Option<R>, bool) {
    // Bars measure their body and then draw it; only the draw pass may register the interactive scroll area.
    if ui.is_sizing_pass() {
        let mut result = None;
        ui.horizontal_centered(|ui| {
            // ScrollArea creates its content child before the frame. Mirror both scopes so controls keep their IDs
            // and inset in sizing and draw passes.
            let rect = ui.available_rect_before_wrap();
            let mut scroll = ui.new_child(egui::UiBuilder::new().ui_stack_info(egui::UiStackInfo::new(egui::UiKind::ScrollArea)).max_rect(rect));
            egui::Frame::NONE.inner_margin(ui.spacing().scroll.content_margin).show(&mut scroll, |ui| result = Some(content(ui)));
        });
        return (result, false);
    }

    let overflow_id = ui.make_persistent_id(("toolbar_overflow", key));
    let pending_id = ui.make_persistent_id(("toolbar_overflow_delta", key));
    let overflowing = ui.data(|data| data.get_temp::<bool>(overflow_id)).unwrap_or(false);
    let pending = ui.data_mut(|data| data.get_temp::<f32>(pending_id).unwrap_or_default());
    let (left_label, right_label) = match key {
        "painting_options" => (tr("Scroll left in tool options"), tr("Scroll right in tool options")),
        "layer_toolbar" => (tr("Scroll left in Layer toolbar"), tr("Scroll right in Layer toolbar")),
        _ => (tr("Scroll left"), tr("Scroll right")),
    };
    let mut result = None;
    let mut overflows_now = false;

    ui.horizontal_centered(|ui| {
        let start_width = ui.available_width();
        let arrow_width = ui.spacing().interact_size.y;
        let page = (start_width - if overflowing { 2.0 * arrow_width } else { 0.0 }).max(0.0) * 0.5;
        let mut delta = pending;
        if overflowing && arrow(ui, "chevrons_left", left_label) {
            delta += page;
        }

        let reserved = if overflowing { arrow_width + ui.spacing().item_spacing.x } else { 0.0 };
        let scroll_width = (ui.available_width() - reserved).max(0.0);
        let output = egui::ScrollArea::horizontal()
            .id_salt(("toolbar_overflow_content", key))
            .max_width(scroll_width)
            .min_scrolled_width(0.0)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |scroll| {
                if delta != 0.0 {
                    scroll.scroll_with_delta(vec2(delta, 0.0));
                }
                content(scroll)
            });
        #[cfg(test)]
        ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique(("toolbar_overflow_viewport", key)), output.inner_rect));
        ui.data_mut(|data| data.insert_temp(pending_id, 0.0_f32));
        overflows_now = output.content_size.x > start_width + 1.0;
        result = Some(output.inner);

        if overflowing && arrow(ui, "chevrons_right", right_label) {
            ui.data_mut(|data| data.insert_temp(pending_id, -page));
            ui.ctx().request_repaint();
        }
    });

    if overflowing != overflows_now {
        ui.data_mut(|data| data.insert_temp(overflow_id, overflows_now));
        ui.ctx().request_repaint();
    }

    (result, overflows_now)
}

#[cfg(test)]
pub(crate) fn viewport_rect(ctx: &egui::Context, key: &'static str) -> Option<egui::Rect> {
    ctx.data(|data| data.get_temp(egui::Id::unique(("toolbar_overflow_viewport", key))))
}

fn arrow(ui: &mut Ui, icon: &'static str, label: &'static str) -> bool {
    IconButton::new(IconId::new(icon)).label(label).tooltip(TooltipSpec::new(label)).show(ui).clicked()
}
