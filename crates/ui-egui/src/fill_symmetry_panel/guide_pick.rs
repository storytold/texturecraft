//! Keep the guide eyedropper scoped to its originating Properties view.

use crate::TextureCraftApp;
use crate::docking::{Panel, kept_by_toolbars};
use craft::color_ui::ui::ScreenPick;

/// A pending pick belongs to the bar that started it, even when both Properties views show the same fill
#[derive(Clone, Copy)]
pub(crate) struct GuidePick {
    bar: egui::Id,
    popup: bool,
    layer: texturecraft_engine::core::LayerId,
    target: texturecraft_engine::StackTarget,
    pass: u64,
}

impl GuidePick {
    fn active(self, app: &TextureCraftApp, ctx: &egui::Context) -> bool {
        let visible = if self.popup {
            app.properties_popup.open
        } else {
            // In an iconic column the panel shows in its flyout while the layout still counts it as not showing
            !craft::ui::shell::chrome_state(ctx, egui::ViewportId::ROOT).chrome_hidden
                && (app.ui.dock.is_visible(Panel::Properties) || app.ui.flyout == Some(Panel::Properties))
                && kept_by_toolbars(app.ui.dock.workspace().layout(), &Panel::Properties, app.ui.toolbar_docks, app.ui.toolbar_tools)
        };

        visible && app.session.selected_layer() == Some(self.layer) && app.session.target == self.target && crate::symmetry::guide_symmetry(app).is_some()
    }

    fn cancel(self, app: &mut TextureCraftApp) {
        app.fill_guide_pick = None;
        if app.screen_pick.armed() == Some(ScreenPick::key(self.bar)) {
            app.screen_pick.cancel();
        }
        let _ = app.screen_pick.take(self.bar);
    }
}

/// Release a dismissed bar before the screen picker or viewport can consume another click
pub(crate) fn sync_pick(app: &mut TextureCraftApp, ctx: &egui::Context) {
    if let Some(pick) = app.fill_guide_pick
        && !pick.active(app, ctx)
    {
        pick.cancel(app);
    }
}

/// The panel can also switch pages or close during drawing, after input was synchronized
pub(crate) fn finish_hidden_pick(app: &mut TextureCraftApp, ctx: &egui::Context) {
    if let Some(pick) = app.fill_guide_pick
        && (pick.pass != ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT) || !pick.active(app, ctx))
    {
        pick.cancel(app);
    }
}

/// Remember the root pass even when the Properties panel floats in its own window
pub(super) fn observe(app: &mut TextureCraftApp, ctx: &egui::Context, bar: egui::Id) {
    if app.screen_pick.armed() == Some(ScreenPick::key(bar))
        && let Some(layer) = app.session.selected_layer()
    {
        let pass = ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT);
        if let Some(owner) = &mut app.fill_guide_pick
            && owner.bar == bar
        {
            owner.pass = pass;
        } else {
            app.fill_guide_pick = Some(GuidePick { bar, popup: app.properties_popup.open, layer, target: app.session.target, pass });
        }
    } else if app.fill_guide_pick.is_some_and(|owner| owner.bar == bar) {
        app.fill_guide_pick = None;
    }
}
