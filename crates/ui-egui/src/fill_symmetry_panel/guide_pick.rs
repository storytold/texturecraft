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
        // The bar owns the pick, not the picker state: while a pick is busy it may be this
        // bar's armed pick, its queued request, or its running capture. Cancelling drops a
        // queued request and ends a running one; `take` discards a result that already landed.
        // A pick of another bar is never busy here: the queue holds one owner at a time, and
        // this owner is the one `observe` recorded.
        if app.screen_pick.busy() {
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

/// Remember the root pass even when the Properties panel floats in its own window. `armed()`
/// hides a queued request, so a bar that armed a pick whose pointer has left the windows
/// keeps its ownership across the queue too: `busy()` with no armed key is that request, and
/// the bar that recorded it is the one it belongs to.
pub(super) fn observe(app: &mut TextureCraftApp, ctx: &egui::Context, bar: egui::Id) {
    let key = ScreenPick::key(bar);
    let ours = app.screen_pick.armed() == Some(key)
        || (app.screen_pick.armed().is_none() && app.screen_pick.busy() && app.fill_guide_pick.is_some_and(|owner| owner.bar == bar));
    if ours {
        // Keep the recorded layer and target while the pick runs; a fresh record takes them now.
        if let Some(owner) = &mut app.fill_guide_pick
            && owner.bar == bar
        {
            owner.pass = ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT);
        } else if let Some(layer) = app.session.selected_layer() {
            app.fill_guide_pick = Some(GuidePick {
                bar,
                popup: app.properties_popup.open,
                layer,
                target: app.session.target,
                pass: ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT),
            });
        }
    } else if app.fill_guide_pick.is_some_and(|owner| owner.bar == bar) {
        app.fill_guide_pick = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::color_ui::ui::StillCapture;
    use craft::theme::Srgba;

    fn app() -> TextureCraftApp {
        let session = texturecraft_engine::Session::new_project("t", texturecraft_engine::geom::primitives::cube(1.0), "builtin:cube", None, 128).unwrap();
        TextureCraftApp::new(&eframe::CreationContext::_new_kittest(egui::Context::default()), session)
    }

    /// A pick armed by the guide bar, queued before the next tick, keeps its ownership and is
    /// discarded on dismissal instead of completing for a bar that is gone. Mocked capture, no
    /// desktop: `tick_with` stands in for the frame that starts the capture.
    #[test]
    fn a_queued_pick_keeps_its_originating_bar_and_is_discarded_on_dismissal() {
        let bar = egui::Id::unique("guide-bar");
        let ctx = egui::Context::default();
        let mut app = app();
        app.screen_pick.arm(bar);
        observe(&mut app, &ctx, bar);
        assert!(app.fill_guide_pick.is_some_and(|owner| owner.bar == bar), "armed pick records its bar");
        // The pointer leaves the windows: the armed pick becomes a queued request, invisible
        // to `armed()`, and the next pass must keep the recorded ownership.
        app.screen_pick.cancel();
        app.screen_pick.start(bar);
        assert!(app.screen_pick.armed().is_none() && app.screen_pick.busy(), "queued, not armed");
        observe(&mut app, &ctx, bar);
        assert!(app.fill_guide_pick.is_some_and(|owner| owner.bar == bar), "queued pick keeps its bar");
        // Dismissal before the capture starts drops the request: no pick runs and no colour lands.
        let pick = app.fill_guide_pick.take().unwrap();
        pick.cancel(&mut app);
        assert!(!app.screen_pick.busy(), "dismissal drops the queued request");
        assert!(app.screen_pick.take(bar).is_none(), "no pending result survives dismissal");
        // The capture that would have run now completes nothing for the dismissed bar.
        app.screen_pick.tick_with(&ctx, 1, &|| Box::new(StillCapture::color(Srgba::rgb(1.0, 2.0, 3.0))));
        assert!(app.screen_pick.take(bar).is_none(), "the discarded pick never completes");
    }

    /// The same queued transition for a bar that stays: the pick still completes for it.
    #[test]
    fn a_queued_pick_still_completes_for_its_originating_bar() {
        let bar = egui::Id::unique("guide-bar");
        let ctx = egui::Context::default();
        let mut app = app();
        app.screen_pick.start(bar);
        assert!(app.screen_pick.busy() && app.screen_pick.armed().is_none());
        app.screen_pick.tick_with(&ctx, 1, &|| Box::new(StillCapture::color(Srgba::rgb(4.0, 5.0, 6.0))));
        let color = app.screen_pick.take(bar).expect("the queued pick completes for its bar");
        assert_eq!((color.r, color.g, color.b), (4.0, 5.0, 6.0));
    }
}
