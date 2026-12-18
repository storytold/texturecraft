//! The 3D pane: a canvas without a view, whose tool host runs the viewport tool and whose picture slot holds the GPU
//! scene (or the Rendering mode's frame), with the view's furniture, gizmo and drops over it. The camera's geometry
//! helpers the gizmos, the symmetry overlay and the nav buttons share live here too.

use craft::keymap::Mods;
use craft::ui::canvas::{Canvas, StandInKey, ToolHost, canvas_space, tool_pass};
// PLAN: assumed `craft::ui::canvas_controls::StraightLinePreview` is the facade path of ui-canvas's `canvas_controls::StraightLinePreview`
use craft::ui::canvas_controls::StraightLinePreview;
use craft::ui::contract::{Show as _, ShowContainer as _};
use egui::{Pos2, Rect, Ui, pos2};
use texturecraft_engine::geom::glam::{Vec2, Vec3};
use texturecraft_engine::{Session, Tool};
use texturecraft_render::renderer::GeometryMaskOverlay;
use texturecraft_render::{Frame, Shade, ViewKind};

use super::drop_highlight;
use super::layout::VIEW_3D;
use super::navigate::{MIN_CAMERA_VIEWPORT, ORBIT_RADIANS_PER_POINT};
use super::paint_tool::{ViewTarget, ViewportTool};
use super::path_overlay::PathView;
use super::sync::{PendingSync, set_highlight, shade_for_view};
use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::nav_view::NavView;
use crate::shelf_drop::AssetZone;
use crate::state::Mode;

/// Shows the 3D pane in the room `ui` gives it.
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut Ui, sync: &mut PendingSync) {
    let rect = ui.max_rect();

    // The engine projects picks into the view's size, and the gizmos and tests read where the view is
    app.viewport_rect = rect;
    let size = rect.size();
    app.session.viewport = Vec2::new(size.x.max(MIN_CAMERA_VIEWPORT), size.y.max(MIN_CAMERA_VIEWPORT));

    // Rendering mode's frame advances before the canvas, so its picture is ready for the slot
    let render = (app.ui.mode == Mode::Rendering).then(|| crate::render_mode::advance(app, ui.ctx(), rect));

    // What the body learns inside the canvas and the code after it reads
    let mut gesture_key_held = false;
    let mut context = None;
    let mut row_shown = true;
    let shown = Canvas::new(tr("3D view")).show_at(ui, rect, |ui, body| {
        // A run that settled no space or tool pass (a measuring run) leaves the app alone
        let (Some(space), Some(pass)) = (canvas_space(&body.env), tool_pass(&body.env)) else { return };

        // Until the render has a first image the view says it is starting, under the furniture and its render card
        if let Some(frame) = &render {
            space.paint_overlay(ui, |draw, _| crate::render_mode::placeholder(frame, draw, rect));
        }

        // The move pad's pass has no canvas of its own: it places its gizmo through the space shown here
        app.scene_space = Some(space);

        // The gizmo tests and the Undo route name the canvas a held press belongs to
        // PLAN: assumed `scene_canvas: Option<egui::Id>` on `TextureCraftApp` (hub-state, L-146 #48)
        app.scene_canvas = Some(pass.id);

        // A middle or right press navigates while a paint commit runs; the release waits only for this canvas
        app.paint_release.canvas_shown(pass.id);

        // The Texture Sets row is on screen only while the shell shows its panels, in this pass's shell state
        row_shown = body.shell().is_none_or(|shell| !shell.chrome_hidden() && !shell.panels_hidden());

        // An Alt press the viewport tool does not get (one that closes an asking popover) still navigates
        let mut alt_navigation = super::navigate::AltNavigation::new(app);
        let hosted = ToolHost::new().stand_in(StandInKey::Alt, &mut alt_navigation).run(ui, &pass, &mut ViewportTool::new(app, ViewTarget::Scene));
        alt_navigation.apply(app, rect);

        // The holds down in this pass (stencil, clone source, layer pick), as the tool's press order read them
        let held = |chord: &craft::keymap::Chord, also: Mods| hosted.held_chord(chord, also);
        gesture_key_held = super::paint_tool::gesture_key_held(app, &held);
        context = hosted.context;
        super::path_overlay::show(app, ui, &PathView::view_3d(rect));
        crate::projection_gizmo::show(app, ui, pass.id, &held);
        super::furniture::show(app, ui, NavView::Scene, None);
    });
    let output = shown.output;
    let response = &output.response;

    crate::properties_popup::open_on_right_click(app, context, rect, gesture_key_held);
    crate::decal_drop::show(app, ui, response);

    // Route shelf drops by asset type to a layer, decal, or brush
    if let Some(drop) = crate::shelf_drop::view_target(app, ui, ui.layer_id(), rect, AssetZone::View3d) {
        crate::shelf_drop::drop(app, drop, AssetZone::View3d);
    }

    // GPU material warmup prepares the area under the brush outline first, as the tool found it this pass
    #[cfg(not(target_arch = "wasm32"))]
    {
        sync.hover_uv = app.viewport_tool.hover_uv.take();
    }

    // PLAN: the Frame's highlight needs the canvas `Response`, which exists only after the body; the picture goes in after `show_at` through the output's space, whose picture slot is the body's (ui-canvas canvas/mod.rs:958)
    let Some(space) = output.space else { return };
    match render {
        Some(frame) => {
            // PLAN: assumed `render_mode::paint(frame: &RenderFrame, rect: Rect) -> Vec<egui::Shape>` (viewport-w16, L-146 #46)
            space.paint_picture(ui.ctx(), crate::render_mode::paint(&frame, rect));
        }
        None => {
            let set_hover = scene_set_hover(app, row_shown).map(|set| set_highlight(ui, set));
            let frame = Frame {
                view_id: VIEW_3D,
                kind: ViewKind::Scene,
                camera: app.session.camera,
                shade: Shade { highlight: drop_highlight(app, ui, response), set_hover, ..shade_for_view(app, None) },
                visible: app.session.doc.project.texture_sets.iter().map(|texture_set| texture_set.visible).collect(),
                overlay: crate::symmetry::scene_overlay(app, rect),
                geometry_mask: geometry_mask_overlay(app, geometry_mask_color(ui)),
                // `sync.add` sizes the frame from the space it paints in
                size: [0, 0],
            };
            sync.add(app, &space, frame);
        }
    }

    // Over the picture: the stencil, the clone source and the Shift-click line
    super::stencil::show(app, ui, &space);
    super::brush_cursor::clone_marker(app, ui, ViewTarget::Scene, &space);
    if let Some(pointer) = response.hover_pos() {
        let mods = Mods::from_egui(&ui.input(|input| input.modifiers), craft::keymap::egui::platform(ui.ctx()));
        if let Some((from, to)) = super::paint_tool::shift_line(app, ViewTarget::Scene, &space, pointer, mods) {
            let _ = StraightLinePreview::new(tr("Straight line"), from, to).show_at(ui, rect);
        }
    }
}

/// The theme accent in linear light for the geometry-mask shader.
pub(super) fn geometry_mask_color(ui: &Ui) -> [f32; 3] {
    let [r, g, b] = craft::ui::runtime::env::Env::of(ui).tokens.color.accent.solid.to_linear();
    [r as f32, g as f32, b as f32]
}

/// Stripes the selected layer's excluded mesh parts, including every restricting parent folder.
pub(super) fn geometry_mask_overlay(app: &TextureCraftApp, color: [f32; 3]) -> Option<GeometryMaskOverlay> {
    let session = &app.session;
    if session.tool.tool != Tool::GeometryMask || !crate::viewport::paint_tool::tool_acts(app) {
        return None;
    }

    let texture_set = session.ts();
    let project = session.project();
    let set = project.texture_sets.get(texture_set).filter(|set| set.visible)?;
    let masks: Vec<_> = std::iter::successors(session.selected_layer(), |layer| project.locate(*layer).and_then(|(_, parent, _)| parent))
        .take(texturecraft_engine::core::project::MAX_DEPTH + 1)
        .filter_map(|layer| project.layers.get(&layer)?.geometry_mask.as_ref())
        .collect();
    if masks.is_empty() {
        return None;
    }

    let excluded_parts: Vec<_> = session
        .mesh
        .submeshes
        .iter()
        .enumerate()
        .filter_map(|(index, part)| (part.material == set.material && masks.iter().any(|mask| !mask.contains(&part.name))).then_some(index))
        .collect();
    (!excluded_parts.is_empty()).then_some(GeometryMaskOverlay { texture_set, excluded_parts, color })
}

/// The texture set the 3D frame previews: the one whose Texture Sets row the pointer is over, in this project, while
/// that row can be on screen (`row_shown`, from this pass's shell state). Every hiding of the chrome takes the row
/// away, so a hover it left behind shows nothing.
pub(super) fn scene_set_hover(app: &TextureCraftApp, row_shown: bool) -> Option<usize> {
    app.hovered_texture_set.filter(|&(project_id, _)| project_id == app.session.project_id && row_shown).map(|(_, texture_set)| texture_set)
}

/// Alt+Shift+left drag: orbit in 90° steps. The drag's own yaw and pitch (`raw`, taken from the camera on the first
/// move) follow the pointer; the camera takes the nearest step, with the pitch held inside the orbit's ±89° limit.
pub(super) fn snapped_orbit(app: &mut TextureCraftApp, raw: &mut Option<(f32, f32)>, delta: egui::Vec2) {
    let step = std::f32::consts::FRAC_PI_2;
    let limit = 89f32.to_radians();
    let camera = &mut app.session.camera;
    let (yaw, pitch) = raw.get_or_insert((camera.yaw, camera.pitch));
    let radians_per_point = ORBIT_RADIANS_PER_POINT * app.ui.prefs.orbit_scale();
    *yaw -= delta.x * radians_per_point;
    *pitch = (*pitch + delta.y * radians_per_point).clamp(-step, step);

    // A free camera is put level on the step
    camera.set_angles((*yaw / step).round() * step, ((*pitch / step).round() * step).clamp(-limit, limit));
}

/// Orbit the 3D view by a drag of `delta` points at the Settings rotation speed.
pub(crate) fn orbit(app: &mut TextureCraftApp, delta: egui::Vec2) {
    let radians_per_point = ORBIT_RADIANS_PER_POINT * app.ui.prefs.orbit_scale();
    app.session.camera.orbit(delta.x * radians_per_point, delta.y * radians_per_point);
}

/// A world point on screen in the 3D view `rect` (None behind the camera)
pub(crate) fn project(app: &TextureCraftApp, rect: Rect, point: Vec3) -> Option<Pos2> {
    let ndc = app.session.camera.project(point, rect.width() / rect.height().max(1.0))?;
    Some(pos2(rect.left() + (ndc.x * 0.5 + 0.5) * rect.width(), rect.top() + (0.5 - ndc.y * 0.5) * rect.height()))
}

/// The camera ray through screen point `p` of the 3D view `rect`
pub(crate) fn view_ray(app: &TextureCraftApp, rect: Rect, p: Pos2) -> texturecraft_engine::geom::Ray {
    let ndc = Vec2::new((p.x - rect.left()) / rect.width() * 2.0 - 1.0, 1.0 - (p.y - rect.top()) / rect.height() * 2.0);
    app.session.camera.ray(ndc, rect.width() / rect.height().max(1.0))
}

/// Turn the viewport environment by `degrees` (Shift+right-drag): the layers Baked Lighting
/// Environment lights with it composite again, as `display.set` does
pub(super) fn turn_environment(session: &mut Session, degrees: f32) {
    let display = &mut session.doc.project.display;
    let rotation_before_degrees = display.env_rotation;
    display.env_rotation = (rotation_before_degrees + degrees).rem_euclid(360.0);
    let environment = display.environment.clone();
    texturecraft_engine::view_cmds::relight_environment(session, &environment, rotation_before_degrees);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn geometry_mask_stripes_follow_the_current_layer_and_tool() {
        use texturecraft_engine::execute;

        let _language_guard = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let session =
            Session::new_project("Geometry mask", texturecraft_engine::geom::primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
        let mut harness = egui_kittest::Harness::builder()
            .with_context_setup(crate::framework::install_headless)
            .build_eframe(|context| TextureCraftApp::new(context, session));
        let app = harness.state_mut();
        let layer = execute(&mut app.session, "layer.add.paint", &serde_json::json!({})).unwrap()["layer"].clone();
        let folder = execute(&mut app.session, "layer.add.group", &serde_json::json!({})).unwrap()["layer"].clone();
        execute(&mut app.session, "layer.move", &serde_json::json!({"layer": layer, "above": folder, "inside": true})).unwrap();
        execute(&mut app.session, "layer.select", &serde_json::json!({"layer": layer})).unwrap();
        execute(&mut app.session, "tool.geometryMask", &serde_json::json!({})).unwrap();
        let stripes = |app: &TextureCraftApp| geometry_mask_overlay(app, [1.0; 3]);
        assert!(stripes(app).is_none(), "an unrestricted layer has no stripes");

        execute(&mut app.session, "layer.set", &serde_json::json!({"layer": folder, "geometryMask": []})).unwrap();
        let excluded = stripes(app).unwrap();
        assert_eq!(excluded.texture_set, app.session.ts());
        assert_eq!(excluded.excluded_parts, vec![0], "the selected layer inherits its folder's part exclusion only in its own set");

        app.session.tool.tool = Tool::Paint;
        assert!(stripes(app).is_none(), "leaving the Geometry mask tool removes the stripes");
        execute(&mut app.session, "tool.geometryMask", &serde_json::json!({})).unwrap();
        app.ui.mode = Mode::Baking;
        assert!(stripes(app).is_none(), "leaving Painting removes the stripes");
        app.ui.mode = Mode::Painting;
        execute(&mut app.session, "textureSet.select", &serde_json::json!({"ts": 1})).unwrap();
        assert!(stripes(app).is_none(), "switching texture sets removes the old selection's stripes");
        execute(&mut app.session, "textureSet.select", &serde_json::json!({"ts": 0})).unwrap();
        assert_eq!(stripes(app).unwrap(), excluded);
        execute(&mut app.session, "edit.undo", &serde_json::json!({})).unwrap();
        assert!(stripes(app).is_none(), "undoing the geometry mask removes the stripes");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn hovering_a_texture_set_row_previews_it_without_selecting_it() {
        use egui_kittest::Harness;
        use egui_kittest::kittest::Queryable;

        // App creation and frames both set the shared UI language
        let _language_guard = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);

        let session =
            Session::new_project("Texture set hover", texturecraft_engine::geom::primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
        let hovered_set = 1;
        let name = session.doc.project.texture_sets[hovered_set].name.clone();
        let selected_set = session.ts();
        assert_ne!(hovered_set, selected_set);

        let mut harness = Harness::builder()
            .with_size(egui::vec2(1600.0, 1500.0))
            .with_context_setup(crate::framework::install_headless)
            .build_eframe(|context| TextureCraftApp::new(context, session));

        // The set the 3D frame's `Shade.set_hover` is built from
        let preview = |harness: &Harness<'_, TextureCraftApp>| scene_set_hover(harness.state(), true);

        for mode in [Mode::Painting, Mode::Baking] {
            harness.state_mut().ui.mode = mode;
            harness.run_steps(4);
            assert_eq!(preview(&harness), None, "{mode:?}: the preview starts clear");

            // The row itself: its cells carry the set's name too
            harness.get_by_role_and_label(egui::Role::TreeItem, &name).hover();
            harness.run_steps(3);
            assert_eq!(preview(&harness), Some(hovered_set), "{mode:?}: the hovered set reaches the viewport");
            assert_eq!(harness.state().session.ts(), selected_set, "{mode:?}: hover keeps the selected set");

            let away = harness.state().viewport_rect.center();
            harness.event(egui::Event::PointerMoved(away));
            harness.run_steps(3);
            assert_eq!(preview(&harness), None, "{mode:?}: leaving the row clears the preview");
            assert_eq!(harness.state().session.ts(), selected_set, "{mode:?}: leaving the row keeps the selected set");
        }
    }

    /// Shift+right-drag's turn composites the layers Baked Lighting Environment lights again, as
    /// `display.set` does: the CPU material keeps the old light otherwise
    #[test]
    fn turning_the_environment_in_the_viewport_relights_the_layers_lit_by_it() {
        use texturecraft_engine::execute;

        let mut session = texturecraft_engine::sample_session(128, 32).unwrap();
        execute(&mut session, "layer.add.fill", &serde_json::json!({})).unwrap();
        execute(&mut session, "effect.add.filter", &serde_json::json!({"target": "content", "filter": "bakedLightingEnvironment"})).unwrap();
        let revisions = |session: &Session| session.caches.iter().map(|cache| cache.material_revision).collect::<Vec<_>>();
        let before = revisions(&session);

        turn_environment(&mut session, 25.0);

        // Only the set holding the lit layer composites again
        let (after, lit) = (revisions(&session), session.ts());
        let changed: Vec<usize> = before.iter().zip(&after).enumerate().filter(|(_, (before, after))| before != after).map(|(set, _)| set).collect();
        assert_eq!(changed, [lit], "{before:?} {after:?}");
    }
}
