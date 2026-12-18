//! The brush's pointer in both views, its outline on the model in the 3D view, and the Clone tool's source marker.
//!
//! The 2D view asks the host for a painted brush cursor ([`BrushCursor`]) in texels; the 3D view hides the pointer
//! over the model and draws the outline projected onto the surface itself ([`paint`]), as the stamp lies there.

use craft::behavior::{CanvasView, Cursor, CursorIcon, PaintedCursor};
use craft::ui::canvas::{CanvasSpace, ToolContext};
use craft::ui::canvas_controls::brush::{BrushCursor, BrushCursorOptions, BrushTip, BrushTipOutline, PaintingCursor, SourceMarker, TipRings};
use craft::ui::contract::Show as _;
use craft::ui::primitives::{Draw, PaintShape, StrokeWidth};
use egui::{Color32, ColorImage, Pos2, Rect, Ui, pos2};
use std::sync::Arc;
use texturecraft_engine::Tool;
use texturecraft_engine::compose::ImageRes;
use texturecraft_engine::geom::glam::{Quat, Vec2, Vec3};
use texturecraft_engine::paint::{BrushAlpha, BrushSettings, Shape, Stamp};

use super::paint_tool::{Gesture, ViewTarget, brush_tool, clone_source_held, layer_pick_held, tool_acts};
use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::uv_view::UvLayout;
use crate::viewport::project;

/// Segments of the brush outline and hardness ring
const CURSOR_OUTLINE_SEGMENTS: usize = 48;

/// Below this hardness the hardness ring would sit on the centre mark, so it is left out
const MIN_RING_HARDNESS: f32 = 0.05;

/// The pointer over the canvas of `target` while the brush is equipped: the brush tip in the 2D view (through `view`,
/// at the pointer's pen pressure, which shrinks it towards the brush's minimum size as painting does), the hidden
/// pointer over the model in the 3D view (where [`paint`] draws the outline), and the hidden pointer while a Ctrl+drag
/// changes the brush (its outline stays at the press). The system pointer stays where the outline does not apply: a
/// tool that cannot act or does not paint with the brush, the Path tool, a waiting pick, a held Move on model, Alt
/// (the view chords), the clone source hold in the 2D view and the layer pick hold in the 3D view.
pub(crate) fn cursor(app: &TextureCraftApp, target: ViewTarget, cx: &ToolContext<'_>, view: &CanvasView) -> Cursor {
    if app.viewport_tool.resize.active() {
        return Cursor::Painted(PaintedCursor::Hidden);
    }
    let system = Cursor::System(CursorIcon::Default);
    if !outline_shown(app, target, cx) {
        return system;
    }
    let Some(pointer) = cx.pointer else { return system };
    if matches!(app.ui.prefs.brush_cursor, crate::brush_cursor::BrushCursor::FullStamp | crate::brush_cursor::BrushCursor::Crosshair) {
        return match target {
            ViewTarget::Scene if surface_at(app, cx.rect, pointer.pos).is_some() => Cursor::Painted(PaintedCursor::Hidden),
            ViewTarget::Uv => Cursor::Painted(PaintedCursor::Hidden),
            _ => system,
        };
    }
    match target {
        ViewTarget::Scene => {
            if surface_at(app, cx.rect, pointer.pos).is_some() {
                Cursor::Painted(PaintedCursor::Hidden)
            } else {
                system
            }
        }
        ViewTarget::Uv => {
            let tip = brush_tip(app, pointer.sample.pressure);
            let brush = &app.session.tool.brush;
            let mut brush_cursor = BrushCursor::new(&tip);
            if let Some(radius) = hardness_ring(brush, tip.diameter / 2.0) {
                brush_cursor = brush_cursor.inner_ring(radius);
            }
            // PLAN: the traced rings already carry the brush and alpha angles (`cursor_outline`), so the pose stays
            // upright; the sheet's `TipPose::pen(angle, None)` would turn the outline twice.
            let options = BrushCursorOptions::new(PaintingCursor::NormalBrushTip).caps_lock_precise(false);
            brush_cursor.cursor(cx, &options, view)
        }
    }
}

/// Whether the brush outline replaces the pointer in `target` this pass (see [`cursor`]).
fn outline_shown(app: &TextureCraftApp, target: ViewTarget, cx: &ToolContext<'_>) -> bool {
    let tool = app.session.tool.tool;
    let pick_waiting = app.screen_pick.armed().is_some() || app.picking_id_color.is_some();
    let held = |chord: &craft::keymap::Chord, also| cx.held_chord(chord, also);
    let key_held = match target {
        ViewTarget::Scene => layer_pick_held(app, &held),
        ViewTarget::Uv => clone_source_held(app, &held),
    };
    tool_acts(app) && brush_tool(tool) && tool != Tool::Path && !pick_waiting && app.moving_on_model.is_none() && !cx.mods.alt && !key_held
}

/// The texture coordinates of the active texture set under the 3D view's brush outline: at the pointer while the
/// outline shows there ([`outline_shown`]), or at the press of a Ctrl+drag that changes the brush. `None` elsewhere, so
/// the GPU material warmup prepares the area under the brush first and nothing for a pointer that does not paint.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn hover_uv(app: &TextureCraftApp, cx: &ToolContext<'_>) -> Option<Vec2> {
    let at = match &app.viewport_tool.gesture {
        Some(Gesture::Resize(adjust)) if app.viewport_tool.resize.active() => adjust.at,
        _ if outline_shown(app, ViewTarget::Scene, cx) => cx.pointer?.pos,
        _ => return None,
    };
    let hit = app.session.pick(Vec2::new(at.x - cx.rect.left(), at.y - cx.rect.top()), app.session.viewport)?;
    (app.session.texture_set_of_material(hit.material) == Some(app.session.ts())).then_some(hit.uv)
}

/// Draws the brush outline on the model in the 3D view: at the surface under the pointer, or where a Ctrl+drag that
/// changes the brush was pressed, and at each symmetry copy of that point the camera sees. The outline is the stamp's
/// shape laid on the surface ([`outline_3d`]) in the overlay's halo and line, the hardness ring dashed inside it, and a
/// dot at the centre. The 2D view's outline is the host's painted cursor ([`cursor`]).
pub(crate) fn paint(app: &TextureCraftApp, draw: &Draw<'_>, cx: &ToolContext<'_>, target: ViewTarget) {
    let rect = cx.rect;
    match app.ui.prefs.brush_cursor {
        crate::brush_cursor::BrushCursor::FullStamp => {
            paint_full_stamp(app, draw, cx, target);
            return;
        }
        crate::brush_cursor::BrushCursor::Crosshair => {
            paint_crosshair(app, draw, cx, target);
            return;
        }
        crate::brush_cursor::BrushCursor::Outline => {}
    }
    // A resize keeps its outline on the surface found at its press (`BrushAdjust::surface`), so the pass picks nothing.
    // PLAN: viewport-w7's `each_pass` should pick the pointer's surface once and hand it to `cursor`, `paint`,
    // `clone_marker` and the hover UV; each of them picks it again here.
    let (position, normal) = if app.viewport_tool.resize.active() {
        let Some(Gesture::Resize(adjust)) = &app.viewport_tool.gesture else { return };
        let Some(surface) = adjust.surface else { return };
        surface
    } else {
        if !outline_shown(app, ViewTarget::Scene, cx) {
            return;
        }
        let Some(pointer) = cx.pointer else { return };
        let Some((position, normal, _)) = surface_at(app, rect, pointer.pos) else { return };
        (position, normal)
    };
    let radius = surface_radius(app);
    outline_at(app, draw, rect, position, normal, radius);

    let display = app.ui.symmetry;
    if !crate::symmetry::shown(app) || !display.show_cursor || (display.hide_while_painting && app.session.stroke_active()) {
        return;
    }
    let symmetry = app.session.tool.brush.symmetry;
    let (lo, hi) = app.viewport_mesh_bounds.get(&app.session.mesh);
    let origin = symmetry.origin((lo + hi) * 0.5);
    let tolerance = (hi - lo).length() * crate::symmetry::view_overlay::VISIBILITY_TOLERANCE;
    for map in symmetry.transforms().iter().skip(1) {
        let copy = origin + *map * (position - origin);
        // PLAN: tools-w9's `view_overlay` makes `on_visible_surface` and `VISIBILITY_TOLERANCE` `pub(crate)`, so the
        // copies use the overlay's one visibility rule.
        if crate::symmetry::view_overlay::on_visible_surface(app, rect, copy, tolerance) {
            outline_at(app, draw, rect, copy, (*map * normal).normalize_or_zero(), radius);
        }
    }
}

const STAMP_TEXTURE_SIDE: usize = 96;
const STAMP_OPACITY: f32 = 0.75;

/// Draws the sampled brush alpha over its projected stamp plane, split around the cursor point so the pointer remains
/// at the stamp centre under perspective.
fn paint_full_stamp(app: &TextureCraftApp, draw: &Draw<'_>, cx: &ToolContext<'_>, target: ViewTarget) {
    if app.viewport_tool.resize.active() {
        let Some(Gesture::Resize(adjust)) = &app.viewport_tool.gesture else { return };
        if !outline_shown(app, adjust.target, cx) {
            return;
        }
        match adjust.target {
            ViewTarget::Uv => {
                if let Some(space) = cx.space() {
                    paint_uv_stamp_at(app, draw, cx, &space, adjust.at);
                }
            }
            ViewTarget::Scene => {
                if let Some((position, normal)) = adjust.surface {
                    paint_scene_stamp_at(app, draw, cx.rect, position, normal, cx.pointer.map_or(1.0, |pointer| pointer.sample.pressure));
                }
            }
        }
        return;
    }
    let Some(pointer) = cx.pointer else { return };
    if !outline_shown(app, target, cx) {
        return;
    }
    match target {
        ViewTarget::Scene => {
            if let Some((position, normal, _)) = surface_at(app, cx.rect, pointer.pos) {
                paint_scene_stamp_at(app, draw, cx.rect, position, normal, pointer.sample.pressure);
            }
        }
        ViewTarget::Uv => {
            if let Some(space) = cx.space() {
                paint_uv_stamp_at(app, draw, cx, &space, pointer.pos);
            }
        }
    }
}

fn stamp_texture(app: &TextureCraftApp, draw: &Draw<'_>) -> egui::TextureId {
    let brush = &app.session.tool.brush;
    let image = brush.alpha_image.as_ref().and_then(|name| app.session.images.get(name));
    let tint = draw.role(|colors| colors.accent.solid).0;
    let key = stamp_key(brush, image, tint);
    draw.cached_texture(key, || stamp_image(brush, image.map(Arc::as_ref), tint))
}

fn paint_scene_stamp_at(app: &TextureCraftApp, draw: &Draw<'_>, rect: Rect, position: Vec3, normal: Vec3, pressure: f32) {
    paint_one_scene_stamp_at(app, draw, rect, position, normal, pressure, None);
    let display = app.ui.symmetry;
    if !crate::symmetry::shown(app) || !display.show_cursor || (display.hide_while_painting && app.session.stroke_active()) {
        return;
    }
    let symmetry = app.session.tool.brush.symmetry;
    let (lo, hi) = app.viewport_mesh_bounds.get(&app.session.mesh);
    let origin = symmetry.origin((lo + hi) * 0.5);
    let tolerance = (hi - lo).length() * crate::symmetry::view_overlay::VISIBILITY_TOLERANCE;
    for map in symmetry.transforms().iter().skip(1) {
        let copy = origin + *map * (position - origin);
        if crate::symmetry::view_overlay::on_visible_surface(app, rect, copy, tolerance) {
            paint_one_scene_stamp_at(app, draw, rect, copy, (*map * normal).normalize_or_zero(), pressure, Some(*map));
        }
    }
}

fn paint_one_scene_stamp_at(
    app: &TextureCraftApp,
    draw: &Draw<'_>,
    rect: Rect,
    position: Vec3,
    hit_normal: Vec3,
    pressure: f32,
    symmetry_map: Option<texturecraft_engine::geom::glam::Mat3>,
) {
    let brush = &app.session.tool.brush;
    let camera = &app.session.camera;
    let radius = brush.world_stamp_radius(surface_radius(app), camera, position, pressure);
    let (normal, tangent) = if let Some(dab) = app.session.world_brush_cursor_dab() {
        (dab.normal, dab.tangent)
    } else {
        let (normal, tangent) = brush.stamp_frame(hit_normal, camera.forward(), None, false);
        (normal, Quat::from_axis_angle(normal, brush.angle.to_radians()) * tangent)
    };
    let (normal, tangent) = symmetry_map.map_or((normal, tangent), |map| (map * normal, map * tangent));
    let bitangent = normal.cross(tangent);
    let texture = stamp_texture(app, draw);
    stamp_quadrants(draw, texture, |u, v| project(app, rect, position + (tangent * u + bitangent * v) * (radius * Stamp::PLANAR_RADIUS_SCALE)));
}

fn paint_uv_stamp_at(app: &TextureCraftApp, draw: &Draw<'_>, cx: &ToolContext<'_>, space: &CanvasSpace, at: Pos2) {
    let brush = &app.session.tool.brush;
    let pressure = cx.pointer.map_or(1.0, |pointer| pointer.sample.pressure);
    let (atlas_width, atlas_height) = atlas(app);
    let radius = brush.uv_stamp_radius(pressure) * atlas_width as f32;
    let center = space.view.to_doc(at);
    let angle = app.session.uv_brush_cursor_angle().unwrap_or(brush.angle).to_radians();
    let (sin, cos) = angle.sin_cos();
    let texture = stamp_texture(app, draw);
    stamp_quadrants(draw, texture, |u, v| {
        let x = u * Stamp::PLANAR_RADIUS_SCALE;
        let y = v * Stamp::PLANAR_RADIUS_SCALE;
        let doc = craft::behavior::kurbo::Point::new(
            center.x + f64::from((x * cos - y * sin) * radius),
            center.y - f64::from((x * sin + y * cos) * radius * atlas_width as f32 / atlas_height.max(1) as f32),
        );
        Some(space.view.to_screen(doc))
    });
}

fn stamp_key(brush: &BrushSettings, image: Option<&Arc<ImageRes>>, tint: Color32) -> (Vec<u8>, Option<usize>, [u8; 4]) {
    (serde_json::to_vec(brush).unwrap_or_default(), image.map(|image| Arc::as_ptr(image) as usize), tint.to_array())
}

fn stamp_image(brush: &BrushSettings, image: Option<&ImageRes>, tint: Color32) -> ColorImage {
    let library = if image.is_none() { brush.library_alpha_image() } else { None };
    let radius = STAMP_TEXTURE_SIDE as f32 * 0.5 / Stamp::PLANAR_RADIUS_SCALE;
    let shape = Shape::new(brush.alpha, image, library.as_deref(), brush.alpha_params).at_radius(radius);
    let local = |pixel: usize| (2.0 * (pixel as f32 + 0.5) / STAMP_TEXTURE_SIDE as f32 - 1.0) * Stamp::PLANAR_RADIUS_SCALE;
    let pixels = (0..STAMP_TEXTURE_SIDE * STAMP_TEXTURE_SIDE)
        .map(|index| {
            let alpha = shape.sample(local(index % STAMP_TEXTURE_SIDE), -local(index / STAMP_TEXTURE_SIDE), brush.hardness, 0);
            let alpha = (alpha * STAMP_OPACITY * 255.0).round().clamp(0.0, 255.0) as u8;
            Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), alpha)
        })
        .collect();
    ColorImage::new([STAMP_TEXTURE_SIDE; 2], pixels)
}

fn stamp_quadrants(draw: &Draw<'_>, texture: egui::TextureId, project: impl Fn(f32, f32) -> Option<Pos2>) {
    let vertices: [Option<Pos2>; 9] = std::array::from_fn(|index| {
        let u = (index % 3) as f32 * 0.5;
        let v = (index / 3) as f32 * 0.5;
        project((2.0 * u - 1.0), (1.0 - 2.0 * v))
    });
    for y in 0..2 {
        for x in 0..2 {
            let top = y * 3 + x;
            let [Some(top_left), Some(top_right), Some(bottom_left), Some(bottom_right)] =
                [vertices[top], vertices[top + 1], vertices[top + 3], vertices[top + 4]]
            else {
                continue;
            };
            draw.texture_quad(
                [top_left, top_right, bottom_right, bottom_left],
                texture,
                Rect::from_min_max(pos2(x as f32 * 0.5, y as f32 * 0.5), pos2((x + 1) as f32 * 0.5, (y + 1) as f32 * 0.5)),
            );
        }
    }
}

fn paint_crosshair(app: &TextureCraftApp, draw: &Draw<'_>, cx: &ToolContext<'_>, target: ViewTarget) {
    let center = if app.viewport_tool.resize.active() {
        let Some(Gesture::Resize(adjust)) = &app.viewport_tool.gesture else { return };
        adjust.at
    } else {
        let Some(pointer) = cx.pointer else { return };
        pointer.pos
    };
    if !outline_shown(app, target, cx) || (target == ViewTarget::Scene && surface_at(app, cx.rect, center).is_none() && !app.viewport_tool.resize.active()) {
        return;
    }
    let reach = 7.0;
    let halo = draw.role(|colors| colors.overlay.halo);
    let line = draw.role(|colors| colors.overlay.stroke);
    for axis in [egui::vec2(reach, 0.0), egui::vec2(0.0, reach)] {
        let shape = PaintShape::Path(vec![center - axis, center + axis]);
        draw.stroke(&shape, StrokeWidth::Thick, halo);
        draw.stroke(&shape, StrokeWidth::Thin, line);
    }
}

/// One outline on the model at `position` with surface `normal` and world `radius`.
fn outline_at(app: &TextureCraftApp, draw: &Draw<'_>, rect: Rect, position: Vec3, normal: Vec3, radius: f32) {
    let halo = draw.role(|colors| colors.overlay.halo);
    let line = draw.role(|colors| colors.overlay.stroke);
    let outline = PaintShape::Path(outline_3d(app, rect, position, normal, radius, 1.0));
    draw.stroke(&outline, StrokeWidth::Thick, halo);
    draw.stroke(&outline, StrokeWidth::Thin, line);

    let hardness = app.session.tool.brush.hardness;
    if hardness > MIN_RING_HARDNESS {
        draw.dashed(&outline_3d(app, rect, position, normal, radius, hardness), draw.dashes(), StrokeWidth::Thin, line);
    }

    // The centre mark is the 2D cursor's: a crosshair of the framework's centre arm.
    if let Some(centre) = project(app, rect, position) {
        let arm = PaintedCursor::CENTRE_ARM;
        for (dx, dy) in [(arm, 0.0), (0.0, arm)] {
            let mark = PaintShape::Path(vec![centre - egui::vec2(dx, dy), centre + egui::vec2(dx, dy)]);
            draw.stroke(&mark, StrokeWidth::Thin, line);
        }
    }
}

/// The world radius of the brush on the model: its size as a share of the mesh's diagonal, as the stroke stamps it.
pub(crate) fn surface_radius(app: &TextureCraftApp) -> f32 {
    let (lo, hi) = app.viewport_mesh_bounds.get(&app.session.mesh);
    app.session.tool.brush.size * (hi - lo).length()
}

/// The model under the screen point `at` of the 3D view `rect`: its position, normal and texture coordinates.
pub(crate) fn surface_at(app: &TextureCraftApp, rect: Rect, at: Pos2) -> Option<(Vec3, Vec3, Vec2)> {
    let hit = app.session.pick(Vec2::new(at.x - rect.left(), at.y - rect.top()), app.session.viewport)?;
    Some((hit.pos, hit.nrm, hit.uv))
}

/// The stamp's outline laid on the surface at `position` (normal `normal`, world `radius`) and projected into the 3D
/// view `rect`, scaled by `scale` (the hardness ring's share of the radius). The stamp's frame is the one the stroke
/// builds: the camera's up direction seen along the surface. Points behind the camera are left out.
pub(crate) fn outline_3d(app: &TextureCraftApp, rect: Rect, position: Vec3, normal: Vec3, radius: f32, scale: f32) -> Vec<Pos2> {
    let forward = app.session.camera.forward();
    let camera_up = forward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X).cross(forward);
    let up = (camera_up - normal * normal.dot(camera_up)).try_normalize().unwrap_or_else(|| normal.any_orthonormal_vector());
    let tangent = up.cross(normal).try_normalize().unwrap_or_else(|| normal.any_orthonormal_vector());
    let bitangent = normal.cross(tangent);
    cursor_outline(&app.session.tool.brush, scale)
        .into_iter()
        .filter_map(|local| project(app, rect, position + (tangent * local.x + bitangent * local.y) * radius))
        .collect()
}

/// The brush tip of the 2D view at pen `pressure`, in texels of the active texture set's atlas: the stamp radius
/// painting uses (`uv_stamp_radius`, a share of the atlas width), as a circle when the outline is one and otherwise
/// as the traced outline (y down, as the document runs).
pub(crate) fn brush_tip(app: &TextureCraftApp, pressure: f32) -> BrushTip {
    let brush = &app.session.tool.brush;
    let radius = f64::from(brush.uv_stamp_radius(pressure)) * f64::from(atlas(app).0);
    let diameter = 2.0 * radius;
    if cursor_is_circle(brush) {
        let ring = radius * f64::from(brush.alpha_params.size_x);
        BrushTip::new(diameter, BrushTipOutline::round(ring, ring))
    } else {
        let ring = cursor_outline(brush, 1.0).into_iter().map(|point| [point.x, -point.y]).collect();
        let rings = TipRings::new(vec![ring]);
        BrushTip::new(diameter, BrushTipOutline::traced(rings.clone(), rings))
    }
}

/// The radius of the hardness ring for a tip of stamp `radius`, or `None` below [`MIN_RING_HARDNESS`]. The ring is
/// round; it fits inside the alpha's narrower side.
fn hardness_ring(brush: &BrushSettings, radius: f64) -> Option<f64> {
    let side = brush.alpha_params.size_x.min(brush.alpha_params.size_y);
    (brush.hardness > MIN_RING_HARDNESS).then(|| radius * f64::from(brush.hardness * side))
}

/// The active texture set's atlas in texels: the 2D view's document size.
pub(crate) fn atlas(app: &TextureCraftApp) -> (u32, u32) {
    app.session.doc.project.texture_sets.get(app.session.ts()).map_or((1, 1), |set| set.size())
}

/// The Clone tool's source marker over the canvas of `target` in `space`: where the tool reads from for the pointer's
/// place. 3D: the source point of the model under the pointer, projected. 2D: the engine's marker point, which also
/// shows a source on the far edge of the texture (`clone_source_marker_uv`), through the view in texels. Nothing
/// while another tool is equipped or the tool cannot act.
pub(crate) fn clone_marker(app: &TextureCraftApp, ui: &mut Ui, target: ViewTarget, space: &CanvasSpace) {
    if !tool_acts(app) || app.session.tool.tool != Tool::Clone {
        return;
    }
    let view = &space.view;
    let hover = ui.input(|input| input.pointer.hover_pos()).filter(|at| view.rect.contains(*at));
    let at = match target {
        ViewTarget::Scene => {
            let Some((_, _, uv)) = hover.and_then(|pointer| surface_at(app, view.rect, pointer)) else { return };
            let Some(source) = app.session.clone_source_point(Some(uv)) else { return };
            let Some(screen) = project(app, view.rect, source) else { return };
            view.to_doc(screen)
        }
        ViewTarget::Uv => {
            let layout = UvLayout::of(app.session.doc.project.texture_sets.get(app.session.ts()));
            let pointer_uv = hover.map(|pointer| layout.uv_at(view.to_doc(pointer)));
            let Some(source) = app.session.clone_source_marker_uv(pointer_uv) else { return };
            layout.point_of(source)
        }
    };
    let _ = SourceMarker::new(tr("Clone source").to_owned(), at).show_at(ui, view.rect);
}

/// The roundness the cursor shows: only the procedural Round alpha has one
fn cursor_roundness(brush: &BrushSettings) -> f32 {
    let round = brush.alpha == BrushAlpha::Round && brush.alpha_image.is_none() && brush.alpha_library.is_none();
    if round { brush.alpha_params.roundness } else { 1.0 }
}

/// Whether the outline is a plain circle (equal sizes, full roundness), drawn as one
fn cursor_is_circle(brush: &BrushSettings) -> bool {
    brush.alpha_params.size_x == brush.alpha_params.size_y && cursor_roundness(brush) >= 1.0
}

/// The stamp's outline scaled by `scale` (the hardness ring's share of the radius), as points around the
/// stamp center in a y-up frame in units of the stamp radius: the alpha's extent (Size X and Y), the
/// squarer corners of a Round alpha with low roundness, then turned by the brush and alpha angles.
fn cursor_outline(brush: &BrushSettings, scale: f32) -> Vec<Vec2> {
    let params = brush.alpha_params;
    let roundness = cursor_roundness(brush);
    let (sin, cos) = (brush.angle + params.rotation).to_radians().sin_cos();
    (0..=CURSOR_OUTLINE_SEGMENTS)
        .map(|segment| {
            let angle = segment as f32 / CURSOR_OUTLINE_SEGMENTS as f32 * std::f32::consts::TAU;
            let direction = Vec2::new(angle.cos(), angle.sin());

            // Distance of the unit direction in the Round alpha's metric: between the square's and the circle's
            let square = direction.x.abs().max(direction.y.abs());
            let reach = 1.0 / (square + (1.0 - square) * roundness);
            let point = direction * reach * scale * Vec2::new(params.size_x, params.size_y);
            Vec2::new(point.x * cos - point.y * sin, point.x * sin + point.y * cos)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use texturecraft_engine::compose::ImageRes;
    use texturecraft_engine::paint::AlphaParams;

    fn extent(points: &[Vec2]) -> Vec2 {
        let (low, high) = points.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(low, high), point| (low.min(*point), high.max(*point)));
        high - low
    }

    #[test]
    fn the_cursor_outline_follows_size_roundness_and_angle() {
        let plain = cursor_outline(&BrushSettings::default(), 1.0);
        assert!(extent(&plain).abs_diff_eq(Vec2::splat(2.0), 1e-3), "a circle at the defaults: {:?}", extent(&plain));
        assert!(plain.iter().all(|point| (point.length() - 1.0).abs() < 1e-3));

        let params = AlphaParams { size_x: 0.5, size_y: 0.25, ..AlphaParams::default() };
        let narrow = BrushSettings { alpha_params: params, ..BrushSettings::default() };
        assert!(extent(&cursor_outline(&narrow, 1.0)).abs_diff_eq(Vec2::new(1.0, 0.5), 1e-3));
        assert!(extent(&cursor_outline(&narrow, 0.5)).abs_diff_eq(Vec2::new(0.5, 0.25), 1e-3), "the hardness ring scales with it");

        let turned = BrushSettings { angle: 90.0, ..narrow.clone() };
        assert!(extent(&cursor_outline(&turned, 1.0)).abs_diff_eq(Vec2::new(0.5, 1.0), 1e-3), "the brush angle turns the extent");

        let square = BrushSettings { alpha_params: AlphaParams { roundness: 0.0, ..AlphaParams::default() }, ..BrushSettings::default() };
        let corner = cursor_outline(&square, 1.0).into_iter().map(Vec2::length).fold(0.0, f32::max);
        assert!((corner - 2f32.sqrt()).abs() < 0.05, "roundness 0 reaches the corners: {corner}");

        let star = BrushSettings { alpha: BrushAlpha::Star, ..square };
        assert!(cursor_outline(&star, 1.0).iter().all(|point| (point.length() - 1.0).abs() < 1e-3), "only the Round alpha has a roundness");
    }

    #[test]
    fn the_textured_cursor_samples_imported_alpha_and_uses_the_accent() {
        let image = ImageRes::new(8, 8, (0..64).map(|index| [1.0, 1.0, 1.0, if index % 8 < 4 { 1.0 } else { 0.0 }]).collect(), false);
        let brush = BrushSettings::default();
        let tint = Color32::from_rgb(220, 100, 40);
        let picture = stamp_image(&brush, Some(&image), tint);
        let y = STAMP_TEXTURE_SIDE / 2;
        let left = picture.pixels[y * STAMP_TEXTURE_SIDE + STAMP_TEXTURE_SIDE / 4];
        let right = picture.pixels[y * STAMP_TEXTURE_SIDE + 3 * STAMP_TEXTURE_SIDE / 4];

        assert!(left.a() > 140, "the imported alpha covers the left side at cursor opacity");
        assert_eq!(right.a(), 0, "the transparent half stays transparent");
        assert!(left.r() > left.g() && left.g() > left.b(), "the accent tints the cursor texture");
    }
}
