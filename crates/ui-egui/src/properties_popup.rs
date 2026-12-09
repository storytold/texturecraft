//! The Properties panel's contents in a popup at the cursor: a right click in the 3D or 2D view opens it

use craft::behavior::overlay::MinWidth;
use craft::ui::contract::ShowContainer as _;
use craft::ui::contract::overlay::{Dismiss, Outside, OverlayFit, ViewportShare};
use craft::ui::contract::{Bind, PastEnd};
use craft::ui::popover::Popover;
use craft::ui::runtime::env::Env;
use egui::{PointerButton, Pos2, Rect, Ui};

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::state::Mode;

/// Share of the view's height the popup fills before its contents scroll
const PROPERTIES_POPUP_MAX_HEIGHT_SHARE: f32 = 0.7;

/// The Properties popup over a view
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropertiesPopup {
    /// Whether the popup is shown
    pub open: bool,
    /// Where its top-left corner hangs: the point of the right click that opened it
    pub at: Pos2,
    /// The view it opened over, which it stays inside
    pub bounds: Rect,
}

/// Opens the popup on a plain right click in a view; right drags and modified clicks keep their gestures
pub(crate) fn open_on_right_click(app: &mut TextureCraftApp, ui: &Ui, response: &egui::Response, view: Rect, gesture_key_held: bool) {
    let free = app.ui.mode == Mode::Painting
        && !app.properties_popup.open
        && !app.session.stroke_active()
        && app.moving_on_model.is_none()
        && !gesture_key_held
        && !app.picking_focus_distance
        && app.generator_point_pick.is_none()
        && ui.input(|input| input.modifiers.is_none());

    if ui.input(|input| input.pointer.button_released(PointerButton::Secondary)) {
        eprintln!(
            "DIAG a_right_click_opens_the_popup_at_the_cursor_in_both_views: free {free} mode {:?} open {} stroke {} moving {} key {gesture_key_held} focus {} point {} mods {:?} clicked {} secondary {} sense {:?} hovered {} contains {}",
            app.ui.mode,
            app.properties_popup.open,
            app.session.stroke_active(),
            app.moving_on_model.is_some(),
            app.picking_focus_distance,
            app.generator_point_pick.is_some(),
            ui.input(|input| input.modifiers),
            response.clicked_by(PointerButton::Secondary),
            response.secondary_clicked(),
            response.sense,
            response.hovered(),
            response.contains_pointer(),
        );
    }
    if !free || !response.clicked_by(PointerButton::Secondary) {
        return;
    }

    if let Some(at) = response.interact_pointer_pos() {
        app.properties_popup = PropertiesPopup { open: true, at, bounds: view };
    }
}

/// Draws the open popup over its view and closes it when the app leaves Painting. A press outside closes it without
/// reaching the view, except while an eyedropper pick it started waits for its press on the model.
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut Ui) {
    if app.ui.mode != Mode::Painting {
        app.properties_popup.open = false;
    }

    let PropertiesPopup { open, at, bounds } = app.properties_popup;
    if !open {
        return;
    }

    // The binding and the body both need the app: the open state goes through a local and is written back after
    let mut open = open;
    let outside = if app.screen_pick.armed().is_some() { Outside::Keep } else { Outside::Absorb };
    let tokens = Env::of(ui).tokens.clone();
    let column = tokens.size.dock.column;
    let _ = Popover::new(tr("Properties"), Bind::bound(&mut open))
        .at_point(at)
        .overlay(|overlay| {
            overlay
                .bounds(bounds.shrink(tokens.space.inset.screen))
                // The overlay has no maximum width, so a row wider than the column can still widen the popup.
                // The docked column's width lays the rows out as the docked panel does
                .min_width(MinWidth::Points(column))
                .fit(OverlayFit::ContentCapped(ViewportShare::new(1.0, PROPERTIES_POPUP_MAX_HEIGHT_SHARE)))
                // The panel inside scrolls its own body, so its jump tabs stay put over it
                .body_scroll(false)
        })
        .dismiss(Dismiss::new().outside(outside))
        .show(ui, |ui, _| crate::properties_panel::properties(app, ui, PastEnd::WhenScrolling));
    app.properties_popup.open = open;
}
