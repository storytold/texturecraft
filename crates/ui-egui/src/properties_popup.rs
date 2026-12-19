//! The Properties panel's contents in a popup at the cursor: a right click in the 3D or 2D view opens it

use craft::behavior::overlay::MinWidth;
use craft::ui::canvas::{ContextRequest, ContextSource};
use craft::ui::contract::ShowContainer as _;
use craft::ui::contract::overlay::{Dismiss, Outside, OverlayFit, ViewportShare};
use craft::ui::contract::{Bind, LeastWidth, PastEnd};
use craft::ui::popover::Popover;
use craft::ui::runtime::env::Env;
use egui::{Pos2, Rect, Ui};

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::state::Mode;

/// Share of the view's height the popup fills before its contents scroll
const PROPERTIES_POPUP_MAX_HEIGHT_SHARE: f32 = 0.7;

/// The curve to keep targeted as the pointer moves into the popup.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathTarget {
    Current,
    Stored(texturecraft_engine::core::LayerId, usize),
}

/// The Properties popup over a view
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropertiesPopup {
    /// Whether the popup is shown
    pub open: bool,
    /// Where its top-left corner hangs: the point of the right click that opened it
    pub at: Pos2,
    /// The view it opened over, which it stays inside
    pub bounds: Rect,
    pub path: Option<PathTarget>,
}

/// Opens the popup on a right click in a view that the context binding names: `context` is the view's canvas menu
/// request of this pass, which the tool host raises for a secondary press its tool did not take. Right drags the tool
/// takes keep their gestures.
pub(crate) fn open_on_right_click(
    app: &mut TextureCraftApp,
    context: Option<ContextRequest>,
    view: Rect,
    gesture_key_held: bool,
    path_view: Option<&crate::viewport::path_overlay::PathView>,
) {
    let free = app.ui.mode == Mode::Painting
        && !app.properties_popup.open
        && !app.session.stroke_active()
        && app.moving_on_model.is_none()
        && !gesture_key_held
        && !app.picking_focus_distance
        && app.generator_point_pick.is_none();
    let Some(request) = context.filter(|request| request.source == ContextSource::Pointer) else { return };
    // The binding decides which right click opens it: a rebound context chord arrives as a secondary press with its own modifiers
    let held = request.mods.to_egui(app.bindings.platform());
    if free && app.bindings.mouse(crate::keymap::Mouse::Context, held) {
        let path = path_view.and_then(|view| crate::viewport::path_overlay::context_path(app, view, request.at));
        app.properties_popup = PropertiesPopup { open: true, at: request.at, bounds: view, path };
    }
}

/// Draws the open popup over its view and closes it when the app leaves Painting. A press outside closes it without
/// reaching the view, except while an eyedropper pick it started waits for its press on the model.
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut Ui) {
    if app.ui.mode != Mode::Painting {
        app.properties_popup.open = false;
    }

    let PropertiesPopup { open, at, bounds, path } = app.properties_popup;
    if !open {
        app.pick_press_held = false;
        return;
    }

    // The binding and the body both need the app: the open state goes through a local and is written back after
    let mut open = open;
    // The view may answer the pick earlier in the pass than this popup runs: the press that answered it is still the
    // pick's, so the popup keeps open through it, as production does
    if app.pick_press_held && !ui.input(|input| input.pointer.any_down() || input.pointer.any_pressed() || input.pointer.any_released()) {
        app.pick_press_held = false;
    }
    let outside = if app.screen_pick.armed().is_some() || app.pick_press_held { Outside::Keep } else { Outside::Absorb };
    if let Some(path) = path {
        let target = match path {
            PathTarget::Current => app.session.tool.path.editing,
            PathTarget::Stored(effect, index) => Some((effect, index)),
        };
        let mut chosen = false;
        let _ = Popover::new(tr("Path"), Bind::bound(&mut open))
            .at_point(at)
            .overlay(|overlay| overlay.bounds(bounds))
            .dismiss(Dismiss::new().outside(Outside::Absorb))
            .show(ui, |ui, _| {
                chosen = crate::toolbar::path_strokes(app, ui, target, false);
            });
        app.properties_popup.open = open && !chosen;
        return;
    }
    let tokens = Env::of(ui).tokens.clone();
    let column = tokens.size.dock.column;
    let _ = Popover::new(tr("Properties"), Bind::bound(&mut open))
        .at_point(at)
        // As wide as the docked column, so its rows lay out as the docked panel's do and a wide row elides
        .max_width(LeastWidth::DockColumn)
        .overlay(|overlay| {
            overlay
                .bounds(bounds.shrink(tokens.space.inset.screen))
                .min_width(MinWidth::Points(column))
                .fit(OverlayFit::ContentCapped(ViewportShare::new(1.0, PROPERTIES_POPUP_MAX_HEIGHT_SHARE)))
                // The panel inside scrolls its own body, so its jump tabs stay put over it
                .body_scroll(false)
        })
        .dismiss(Dismiss::new().outside(outside))
        .show(ui, |ui, _| crate::properties_panel::properties(app, ui, PastEnd::WhenScrolling));
    // The popover's close joins one its body made this pass (an ID colour pick it started closes it), never undoing it
    app.properties_popup.open &= open;
}
