//! Symmetry: the toolbar toggle and settings popup, and what the 3D view draws for it

pub(crate) mod plane_pick;
mod ribbons;
pub(crate) mod settings_popup;
mod symmetry_display;
mod symmetry_drag;
mod symmetry_manipulator;
mod symmetry_manipulator_arrow;
pub(crate) mod view_overlay;

use craft::behavior::IconId;
use craft::ui::buttons::{IconButton, PopupMark, ToggleButton};
use craft::ui::contract::{Bind, PopupKind, Props as _, Show as _, ShowContainer as _};
use craft::ui::popover::Popover;
use craft::ui::runtime::overlay::CloseReason;
use egui::Ui;
use texturecraft_engine::Tool;
use texturecraft_engine::paint::Symmetry;

pub use symmetry_display::SymmetryDisplay;
pub(crate) use symmetry_drag::SymmetryHandles;
pub(crate) use view_overlay::{guide_symmetry, scene_overlay};

use crate::TextureCraftApp;
use crate::i18n::tr;

/// The icon of the Symmetry toggle and of its settings button
const ICON: &str = "flip_horizontal";

/// Radial copies a brush gets when radial symmetry is enabled
const DEFAULT_RADIAL_COUNT: u8 = 6;

/// Whether `tool` paints or fills symmetry copies
pub(crate) fn applies_to(tool: Tool) -> bool {
    matches!(tool, Tool::Paint | Tool::Eraser | Tool::Projection | Tool::Smudge | Tool::Clone | Tool::Path | Tool::PolygonFill)
}

/// Whether the 3D view shows symmetry now: not while the active tool can't act on the selection
pub(crate) fn shown(app: &TextureCraftApp) -> bool {
    let tool = app.session.tool.tool;
    app.ui.mode == crate::state::Mode::Painting && applies_to(tool) && app.session.tool_usable(tool) && app.session.tool.brush.symmetry.any()
}

/// The world axes any active mirror plane or radial axis can move along, even while symmetry is disabled
pub(crate) fn movable_axes(symmetry: &Symmetry) -> [bool; 3] {
    let mirrors = [symmetry.x, symmetry.y, symmetry.z];
    let radial_axis = symmetry.axis_index();
    [0, 1, 2].map(|axis| mirrors[axis] || (symmetry.radial > 1 && axis != radial_axis))
}

/// The toolbar's Symmetry toggle: turning it on with nothing set mirrors on X
pub(crate) fn toggle_brush(app: &mut TextureCraftApp) {
    let mut symmetry = app.session.tool.brush.symmetry;
    if symmetry.any() {
        symmetry.enabled = false;
    } else {
        symmetry.enabled = true;
        if !symmetry.x && !symmetry.y && !symmetry.z && symmetry.radial <= 1 {
            symmetry.x = true;
        }
    }
    apply(app, symmetry);
}

/// Apply changed symmetry settings through the same command used by scripts and agents
fn apply(app: &mut TextureCraftApp, symmetry: Symmetry) {
    if symmetry == app.session.tool.brush.symmetry {
        return;
    }

    app.run(
        "tool.brush",
        serde_json::json!({
            "symmetryOn": symmetry.enabled,
            "symmetryX": symmetry.x,
            "symmetryY": symmetry.y,
            "symmetryZ": symmetry.z,
            "symmetryRadial": symmetry.radial,
            "symmetryAxis": (["x", "y", "z"][symmetry.axis_index()]),
            "symmetryOffset": symmetry.offset,
            "symmetryAngleSpan": symmetry.angle_span,
        }),
    );
}

/// The Symmetry toggle and the settings button with its popover
pub(crate) fn toolbar_controls(app: &mut TextureCraftApp, ui: &mut Ui) {
    let on = app.session.tool.brush.symmetry.any();
    let toggled = ToggleButton::new(tr("Symmetry"), Bind::given(on)).icon(IconId::new(ICON)).icon_only().show(ui);
    if toggled.edit.value().is_some() {
        toggle_brush(app);
    }

    // No tooltip on the settings button; its label names it for screen readers
    let settings = IconButton::new(IconId::new(ICON)).label(tr("Symmetry settings")).popup(PopupKind::Dialog).popup_mark(PopupMark::Menu).show(ui);
    if settings.clicks != 0 {
        app.symmetry_settings_open = !app.symmetry_settings_open;
    }

    // The popover closes itself (Escape, a press outside it and its child popups); the body edits the app. Escape while
    // Pick point waits ends the pick and keeps the popover, as the colour bar does with its eyedropper; the next closes it
    let mut open = app.symmetry_settings_open;
    let picking = app.picking_symmetry_plane;
    let shown = Popover::new(tr("Symmetry settings"), Bind::bound(&mut open)).opened_by(&settings.response).show(ui, |ui, _| settings_popup::show(app, ui));
    if picking && shown.closed == Some(CloseReason::Escape) {
        app.picking_symmetry_plane = false;
        open = true;
    }
    app.symmetry_settings_open = open;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_guide_follows_the_projection_in_mesh_radii() {
        use serde_json::json;
        use texturecraft_engine::compose::pattern::mesh_frame;

        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut h = crate::frame_gizmo::tests::ball_app(false);
        let ctx = egui::Context::default();
        let draw = |app: &TextureCraftApp| scene_overlay(app, app.viewport_rect);
        let app = h.state_mut();
        let layer = app.run("layer.add.fill", json!({})).unwrap()["layer"].as_u64().unwrap();
        app.run(
            "layer.fill.projection",
            json!({
                "layer": layer, "projection": "planar", "symmetry": true, "symmetryAxis": "x", "axisPosition": [0.25, 0.3, -0.5]
            }),
        )
        .unwrap();
        assert!(draw(app).is_empty());
        let color = [0.2_f32, 0.4, 0.9];
        crate::control::handle(app, &ctx, "ui.set", &json!({"show_fill_symmetry": true, "fill_symmetry_color": color}));
        let (center, radius) = mesh_frame(app.session.mesh.bounds());
        app.ui.toolbar_docks = false;
        let mirror = draw(app);
        assert_eq!(mirror.len(), 1);
        assert_eq!(mirror[0].color, color);
        assert!(mirror[0].corners.iter().all(|p| (p.x - center.x - 0.25 * radius).abs() < 1e-5));

        app.run("layer.fill.projection", json!({"layer": layer, "symmetryType": "radial", "symmetryAxis": "y"})).unwrap();
        let radial = draw(app);
        assert_eq!(radial.len(), 1);
        let [a, b, c, d] = radial[0].corners;
        let middle = (a + b + c + d) * 0.25;
        assert!((middle.x - center.x - 0.25 * radius).abs() < 1e-5);
        assert!((middle.z - center.z + 0.5 * radius).abs() < 1e-5);
        assert!((b.y - a.y - 2.0 * radius).abs() < 1e-5);

        // Exercise out-of-range stored offsets that the command would reject
        let kind = &mut app.session.doc.project.layer_mut(texturecraft_engine::core::LayerId(layer)).unwrap().kind;
        if let texturecraft_engine::core::LayerKind::Fill(fill) = kind {
            fill.sampling.symmetry.position = [2.0, 0.0, f32::NAN];
        }
        let [a, b, c, d] = draw(app)[0].corners;
        let middle = (a + b + c + d) * 0.25;
        assert!((middle.x - center.x - radius).abs() < 1e-5);
        assert!((middle.z - center.z).abs() < 1e-5);
        app.run("layer.fill.projection", json!({"layer": layer, "axisPosition": [0, 0, 0]})).unwrap();
        app.run("layer.fill.projection", json!({"layer": layer, "symmetry": false})).unwrap();
        assert!(draw(app).is_empty());
    }

    #[test]
    fn combined_symmetry_can_move_every_active_plane_and_axis() {
        for enabled in [true, false] {
            for axis in 0..3 {
                let symmetry = Symmetry { enabled, x: axis == 0, y: axis == 1, z: axis == 2, radial: 5, axis, ..Symmetry::default() };

                let movable = movable_axes(&symmetry);

                assert_eq!(movable, [true; 3], "the mirror plane still moves along the radial axis: {symmetry:?}");
            }
        }
    }
}
