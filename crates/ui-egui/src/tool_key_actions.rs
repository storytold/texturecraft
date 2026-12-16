//! Shortcut-list actions with no default key: open or close the path, and the brush colour eyedropper

use serde_json::json;
use texturecraft_engine::Tool;
use texturecraft_engine::core::Channel;

use crate::TextureCraftApp;
use crate::color_picker::ColorPick;
use crate::i18n::tr;

/// The keymap id that opens or closes the Path tool's curve
pub const PATH_OPEN_CLOSE: &str = "ui.path.toggleClosed";
/// The keymap id that picks the brush colour with the eyedropper
pub const BRUSH_EYEDROPPER: &str = "ui.brush.eyedropper";

/// The eyedropper target standing for the brush's base colour
fn brush_color_target() -> egui::Id {
    egui::Id::unique("brush_color_eyedropper")
}

/// Closes the Path tool's open curve, or opens its closed one
pub(crate) fn toggle_path_closed(app: &mut TextureCraftApp) {
    if app.session.tool.tool != Tool::Path || app.session.tool.path.points.is_empty() {
        app.toast(tr("Opening or closing a path needs a curve placed with the Path tool"), true);
        return;
    }

    let closed = !app.session.tool.path.closed;
    app.run("tool.path", json!({"closed": closed}));
}

/// Arms the eyedropper for the brush colour, or disarms it when it is armed
pub(crate) fn toggle_brush_eyedropper(app: &mut TextureCraftApp) {
    let target = brush_color_target();
    app.picking_color = if app.picking_color == Some(target) { None } else { Some(target) };
}

/// Gives the brush the colour its eyedropper picked; call every frame
pub(crate) fn apply_brush_eyedropper(app: &mut TextureCraftApp, ctx: &egui::Context) {
    if let Some(color) = ColorPick::delivered(ctx, brush_color_target()) {
        app.run("tool.material", json!({"channel": Channel::BaseColor.id(), "color": color}));
    }
}
