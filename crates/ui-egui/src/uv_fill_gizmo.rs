//! Editing a UV fill in the 2D view through the same placement command as Properties.

use egui::{CursorIcon, Pos2, Rect, Stroke, Ui};
use serde_json::{Value, json};
use texturecraft_engine::StackTarget;
use texturecraft_engine::core::{BlockScales, ContentsOffset, EffectKind, LayerId, LayerKind, Projection, TextureSet, TileGrid};
use texturecraft_engine::geom::glam::{Mat2, Vec2};
use texturecraft_engine::layer_cmds::{MAX_PLACEMENT, MIN_SCALE};

use crate::TextureCraftApp;
use crate::frame_gizmo::{dashed_outline, handle_dot};
use crate::projection_gizmo::{self, Gizmo};
use crate::state::Mode;
use crate::theme::Tokens;
use crate::uv_view_map::UvViewMap;

mod properties;
#[cfg(test)]
mod tests;

pub(crate) use properties::controls;

const FRAME_CORNERS: [Vec2; 4] = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
const ROTATE_HANDLE_GAP: f32 = 22.0;
const MIN_TURN_LEVER: f32 = 4.0;
// A direction within one eighth-turn sector of a cardinal axis gets that axis's cursor
const RESIZE_CURSOR_AXIS_CUTOFF: f32 = 0.382_683_43;

fn closed_outline(corners: [Pos2; 4]) -> [Pos2; 5] {
    [corners[0], corners[1], corners[2], corners[3], corners[0]]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grab {
    Move,
    Scale(usize),
    Rotate,
    Pivot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Target {
    selected: LayerId,
    owner: LayerId,
    effect: Option<LayerId>,
    texture_set: usize,
}

impl Target {
    fn projection(app: &TextureCraftApp) -> Option<(Self, &Projection)> {
        let session = &app.session;
        let project = &session.doc.project;
        let selected = session.selected_layer()?;
        let content = project.content_layer(selected)?;
        let (owner, effect, projection) = match session.target {
            StackTarget::Content => {
                let LayerKind::Fill(fill) = &content.kind else { return None };
                (content.id, None, &fill.projection)
            }
            StackTarget::Effect(id) => {
                let mask_owner = project.mask_owner(selected);
                let mask = project.layer(mask_owner).ok().and_then(|layer| layer.mask.as_ref());
                if let Some(effect) = content.content_effects.iter().find(|effect| effect.id == id) {
                    let EffectKind::Material(fill) = &effect.kind else { return None };
                    (content.id, Some(id), &fill.projection)
                } else {
                    let effect = mask?.effects.iter().find(|effect| effect.id == id)?;
                    let EffectKind::Fill { projection, .. } = &effect.kind else { return None };
                    (mask_owner, Some(id), projection)
                }
            }
            StackTarget::Mask => return None,
        };
        Some((Self { selected, owner, effect, texture_set: session.ts() }, projection))
    }

    fn params(self, mut edit: Value) -> Value {
        if let Some(effect) = self.effect {
            edit["effect"] = json!(effect.0);
        } else {
            edit["layer"] = json!(self.owner.0);
        }
        edit
    }
}

/// The sample coordinates of a fill come from mesh UVs, before any atlas packing.
#[derive(Clone)]
struct ProjectionView {
    map: UvViewMap,
    tiles: Option<(TileGrid, BlockScales)>,
}

impl ProjectionView {
    fn new(map: UvViewMap, set: Option<&TextureSet>, full_size_tiles: bool) -> Self {
        let tiles = set.and_then(|set| {
            let grid = set.tile_grid()?;
            let scales = if full_size_tiles { BlockScales::default() } else { set.block_scales() };
            Some((grid, scales))
        });
        Self { map, tiles }
    }

    fn block_scale(grid: &TileGrid, scales: &BlockScales, mesh_origin: Vec2) -> f32 {
        let block = grid.to_atlas(mesh_origin.to_array());
        if block.into_iter().all(|value| (0.0..1.0).contains(&value)) {
            let (side, _, _) = scales.layout();
            let [column, row] = [mesh_origin.x - grid.col as f32, mesh_origin.y + grid.row as f32].map(|index| index as u32);
            scales.at(column * side, row * side)
        } else {
            1.0
        }
    }

    /// Invert the point using the tile whose compacted pixels are under it.
    /// This is the correct mapping for an initial hit test.
    fn rendered_mesh_uv(&self, pointer: Pos2) -> Option<(Vec2, Vec2)> {
        let view_uv = self.map.to_uv(pointer);
        let Some((grid, scales)) = &self.tiles else { return Some((view_uv, view_uv.floor())) };
        let packed = Vec2::from_array(grid.from_atlas(view_uv.to_array()));
        let tile_origin = packed.floor();
        let local = packed - tile_origin;
        let scale = Self::block_scale(grid, scales, tile_origin);
        // Compact tiles use only the leading part of their atlas block. Do not
        // let pointer hits in the unused padding masquerade as mesh UVs.
        let extent = Vec2::splat(scale);
        let tolerance = 1e-5;
        if local.cmpgt(extent + Vec2::splat(tolerance)).any() {
            return None;
        }

        Some((tile_origin + local.min(extent) / scale, tile_origin))
    }

    /// Invert both endpoints with the press tile's scale so an owned drag stays continuous.
    fn mesh_uv_on_tile(&self, pointer: Pos2, tile_origin: Vec2) -> Vec2 {
        let view_uv = self.map.to_uv(pointer);
        let Some((grid, scales)) = &self.tiles else { return view_uv };
        let packed = Vec2::from_array(grid.from_atlas(view_uv.to_array()));
        tile_origin + (packed - tile_origin) / Self::block_scale(grid, scales, tile_origin)
    }

    fn tile_origin_for_mesh(&self, mesh: Vec2, anchor: Vec2) -> Vec2 {
        let frame_origin = anchor.floor();
        let local = mesh - frame_origin;
        if local.cmpge(Vec2::ZERO).all() && local.cmple(Vec2::ONE).all() { frame_origin } else { mesh.floor() }
    }

    fn screen(&self, mesh: Vec2, anchor: Vec2) -> Pos2 {
        let view_uv = match &self.tiles {
            None => mesh.to_array(),
            Some((grid, scales)) => {
                // At a shared edge, keep this frame's own tile, including its packed right/bottom edge
                let origin = self.tile_origin_for_mesh(mesh, anchor);
                let packed = origin + (mesh - origin) * Self::block_scale(grid, scales, origin);
                grid.to_atlas(packed.to_array())
            }
        };
        self.map.to_screen(view_uv[0], view_uv[1])
    }
}

#[derive(Clone, Copy)]
struct Placement {
    tiling: Vec2,
    rotation: f32,
    offset: Vec2,
    pivot: Vec2,
    parent: ContentsOffset,
}

impl Placement {
    fn linear(self, mesh: Vec2) -> Vec2 {
        (Mat2::from_angle((self.rotation + self.parent.rotation).to_radians()) * mesh) * self.tiling * self.parent.scale
    }

    fn mesh(self, source: Vec2) -> Vec2 {
        let unscaled = (source - self.offset) / (self.tiling * self.parent.scale);
        Mat2::from_angle(-(self.rotation + self.parent.rotation).to_radians()) * unscaled
    }

    fn scaled(self, handle: Vec2, pointer_delta: Vec2) -> Option<Self> {
        let anchor = Vec2::ONE - handle;
        let mesh_anchor = self.mesh(anchor);
        let mesh_handle = self.mesh(handle);
        let rotation = Mat2::from_angle((self.rotation + self.parent.rotation).to_radians());
        let reach = rotation * ((mesh_handle + pointer_delta) - mesh_anchor);
        let source_delta = handle - anchor;

        // Keep the mirror sign as the pointer passes the fixed side
        let mut tiling = self.tiling.to_array();
        for axis in 0..2 {
            if source_delta[axis] != 0.0 {
                let minimum_reach = (MAX_PLACEMENT * self.parent.scale).recip();
                let reach = reach[axis].abs().max(minimum_reach).copysign(reach[axis]);
                let new_scale = source_delta[axis] / reach / self.parent.scale;
                if new_scale.is_sign_negative() != tiling[axis].is_sign_negative() {
                    return None;
                }
                tiling[axis] = new_scale.abs().clamp(MIN_SCALE, MAX_PLACEMENT).copysign(tiling[axis]);
            }
        }

        let mut scaled = Self { tiling: Vec2::from_array(tiling), ..self };
        scaled.offset = anchor - scaled.linear(mesh_anchor);
        Some(scaled)
    }
}

/// One selected fill's frame and handles in the 2D view.
#[derive(Clone)]
pub(crate) struct UvFillGizmo {
    target: Target,
    view: ProjectionView,
    placement: Placement,
    corners: [Pos2; 4],
    handles: [Pos2; 8],
    pivot: Pos2,
    rotate: Pos2,
    radius: f32,
}

impl UvFillGizmo {
    /// Supply the mapping used to draw the current 2D view. Packed atlases use `false`.
    pub(crate) fn of(app: &TextureCraftApp, ui: &Ui, map: UvViewMap, full_size_tiles: bool) -> Option<Self> {
        Self::for_view(app, ui.ctx(), map, full_size_tiles)
    }

    fn for_view(app: &TextureCraftApp, ctx: &egui::Context, map: UvViewMap, full_size_tiles: bool) -> Option<Self> {
        let settings = properties::Settings::get(ctx);
        if !settings.visible || app.ui.mode != Mode::Painting || app.session.quick_mask.editing {
            return None;
        }

        let (target, projection) = Target::projection(app)?;
        let Projection::Uv { scale, rotation, offset, pivot } = projection else { return None };
        let placement = Placement {
            tiling: Vec2::from_array(*scale),
            rotation: *rotation,
            offset: Vec2::from_array(*offset),
            pivot: Vec2::from_array(*pivot),
            parent: app.session.doc.project.contents_around(target.selected),
        };
        if !placement.tiling.is_finite() || placement.tiling.abs().min_element() < f32::EPSILON {
            return None;
        }

        let view = ProjectionView::new(map, app.session.doc.project.texture_sets.get(target.texture_set), full_size_tiles);
        let anchor = placement.mesh(Vec2::splat(0.5));
        let at = |source| view.screen(placement.mesh(source), anchor);
        let corners = FRAME_CORNERS.map(at);
        let center = at(Vec2::splat(0.5));
        let handles = std::array::from_fn(|index| at(Self::scale_source(index)));
        let pivot = at(placement.pivot);
        let axis = (handles[4] - center).normalized();
        let radius = settings.size.radius();
        let rotate = handles[4] + axis * (ROTATE_HANDLE_GAP + radius);
        if corners.into_iter().any(|point| !point.is_finite()) || !pivot.is_finite() || !rotate.is_finite() {
            return None;
        }

        Some(Self { target, view, placement, corners, handles, pivot, rotate, radius })
    }

    fn scale_source(index: usize) -> Vec2 {
        if index < 4 {
            FRAME_CORNERS[index]
        } else {
            let edge = index - 4;
            (FRAME_CORNERS[edge] + FRAME_CORNERS[(edge + 1) % 4]) * 0.5
        }
    }

    /// Whether a press at this point belongs to the fill instead of the current painting tool.
    pub(crate) fn on_handle(&self, at: Pos2) -> bool {
        self.view.map.rect.contains(at) && self.grab(at).is_some()
    }

    /// Update or end an owned gesture through the shared projection drag path.
    pub(crate) fn input(app: &mut TextureCraftApp, ui: &Ui, response: &egui::Response, rect: Rect, gizmo: Option<&Self>) -> bool {
        projection_gizmo::input(app, ui.ctx(), response, rect, gizmo)
    }

    pub(crate) fn overlay(&self, ui: &Ui) {
        let painter = ui.painter_at(self.view.map.rect);
        let tokens = Tokens::get(ui.ctx());
        let accent = tokens.viewport_accent;
        dashed_outline(&painter, &closed_outline(self.corners));
        painter.line_segment([self.handles[4], self.rotate], Stroke::new(1.0, accent));
        for (index, point) in self.handles.iter().copied().enumerate() {
            let radius = if index < 4 { self.radius } else { self.radius * 0.8 };
            handle_dot(&painter, point, radius, accent);
        }
        handle_dot(&painter, self.rotate, self.radius, accent);
        painter.circle_stroke(self.pivot, self.radius, Stroke::new(1.5, accent));
        for axis in [egui::vec2(1.0, 0.0), egui::vec2(0.0, 1.0)] {
            let arm = axis * (self.radius + 2.0);
            painter.line_segment([self.pivot - arm, self.pivot + arm], Stroke::new(1.0, accent));
        }

        // The viewport handles are drawn rather than built from widgets. Give
        // each drawn target a truthful named node and point users to its
        // editable Properties control, which remains the keyboard alternative.
        let tiling_value = format!("{:.3}, {:.3}", self.placement.tiling.x, self.placement.tiling.y);
        let rotation_value = format!("{:.3}°", self.placement.rotation);
        let pivot_value = format!("{:.3}, {:.3}", self.placement.pivot.x, self.placement.pivot.y);
        let handles = [
            (self.handles[0], "Tiling", "top-left scale handle", tiling_value.as_str()),
            (self.handles[1], "Tiling", "top-right scale handle", tiling_value.as_str()),
            (self.handles[2], "Tiling", "bottom-right scale handle", tiling_value.as_str()),
            (self.handles[3], "Tiling", "bottom-left scale handle", tiling_value.as_str()),
            (self.handles[4], "Tiling", "top scale handle", tiling_value.as_str()),
            (self.handles[5], "Tiling", "right scale handle", tiling_value.as_str()),
            (self.handles[6], "Tiling", "bottom scale handle", tiling_value.as_str()),
            (self.handles[7], "Tiling", "left scale handle", tiling_value.as_str()),
            (self.rotate, "Rotation", "handle", rotation_value.as_str()),
            (self.pivot, "Pivot", "handle", pivot_value.as_str()),
        ];
        for (index, (center, control, handle, value)) in handles.into_iter().enumerate() {
            let rect = Rect::from_center_size(center, egui::vec2(self.radius * 2.0, self.radius * 2.0));
            let id = ui.make_persistent_id(("uv_fill_gizmo_accessible_handle", self.target.selected.0, self.target.effect.map(|effect| effect.0), index));
            let response = ui.interact(rect, id, egui::Sense::hover());
            let control = crate::i18n::tr(control);
            let handle = crate::i18n::tr(handle);
            let name = crate::i18n::trf("{control} {handle}", &[("control", &control), ("handle", &handle)]);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, name));
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_value(crate::i18n::trf("Current value: {value}", &[("value", &value)]));
                node.set_read_only(true);
                node.set_description(crate::i18n::trf(
                    "Pointer-draggable handle. Use the {control} control in Properties for keyboard editing.",
                    &[("control", &control)],
                ));
            });
        }
    }
}

impl Gizmo for UvFillGizmo {
    type Grab = Grab;

    fn drag_id() -> egui::Id {
        egui::Id::unique("uv_fill_gizmo_drag")
    }

    fn grab(&self, at: Pos2) -> Option<Grab> {
        let hit = self.radius + 3.0;
        if self.pivot.distance(at) <= hit {
            return Some(Grab::Pivot);
        }
        if self.rotate.distance(at) <= hit {
            return Some(Grab::Rotate);
        }
        if let Some((index, _)) = self
            .handles
            .iter()
            .enumerate()
            .map(|(index, handle)| (index, handle.distance(at)))
            .filter(|(_, distance)| *distance <= hit)
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
        {
            return Some(Grab::Scale(index));
        }

        let (mesh_uv, _) = self.view.rendered_mesh_uv(at)?;
        let source = self.placement.linear(mesh_uv) + self.placement.offset;
        (source.cmpge(Vec2::ZERO).all() && source.cmple(Vec2::ONE).all()).then_some(Grab::Move)
    }

    fn same_projection(&self, other: &Self) -> bool {
        self.target == other.target
            && self.placement.parent == other.placement.parent
            && self.view.map.rect == other.view.map.rect
            && self.view.map.pan == other.view.map.pan
            && self.view.map.rotation == other.view.map.rotation
            && self.view.map.scale == other.view.map.scale
            && self.view.tiles == other.view.tiles
    }

    fn edit(&self, _app: &TextureCraftApp, _rect: Rect, grab: Grab, from: Pos2, to: Pos2) -> Option<(&'static str, Value)> {
        let frame_anchor = self.placement.mesh(Vec2::splat(0.5));
        let tile_origin = match grab {
            Grab::Move => self.view.rendered_mesh_uv(from)?.1,
            Grab::Scale(index) => self.view.tile_origin_for_mesh(self.placement.mesh(Self::scale_source(index)), frame_anchor),
            Grab::Rotate => self.view.tile_origin_for_mesh(self.placement.mesh(Self::scale_source(4)), frame_anchor),
            Grab::Pivot => self.view.tile_origin_for_mesh(self.placement.mesh(self.placement.pivot), frame_anchor),
        };
        let start = self.view.mesh_uv_on_tile(from, tile_origin);
        let end = self.view.mesh_uv_on_tile(to, tile_origin);
        let delta = end - start;
        if !delta.is_finite() {
            return None;
        }

        let placement = self.placement;
        let edit = match grab {
            Grab::Move => json!({"offset": bounded(placement.offset - placement.linear(delta))?}),
            Grab::Pivot => json!({"uvPivot": bounded(placement.pivot + placement.linear(delta))?}),
            Grab::Scale(index) => {
                let scaled = placement.scaled(Self::scale_source(index), delta)?;
                json!({"tiling": scaled.tiling.abs().to_array(), "offset": bounded(scaled.offset)?})
            }
            Grab::Rotate => {
                if from.distance(self.pivot) < MIN_TURN_LEVER || to.distance(self.pivot) < MIN_TURN_LEVER {
                    return None;
                }

                let fixed = placement.mesh(placement.pivot);
                let a = start - fixed;
                let b = end - fixed;
                let turned = a.perp_dot(b).atan2(a.dot(b)).to_degrees();
                let next = Placement { rotation: (placement.rotation - turned).rem_euclid(360.0), ..placement };
                json!({"rotation": next.rotation, "offset": bounded(placement.pivot - next.linear(fixed))?})
            }
        };
        Some(("layer.fill.projection", self.target.params(edit)))
    }

    fn cursor(&self, grab: Grab, dragging: bool) -> CursorIcon {
        match grab {
            Grab::Move if dragging => CursorIcon::Grabbing,
            Grab::Move => CursorIcon::Grab,
            Grab::Pivot => CursorIcon::Move,
            Grab::Rotate => CursorIcon::Crosshair,
            Grab::Scale(index) => {
                let mesh_center = self.placement.mesh(Vec2::splat(0.5));
                let center = self.view.screen(mesh_center, mesh_center);
                let direction = (self.handles[index] - center).normalized();
                if direction.y.abs() < RESIZE_CURSOR_AXIS_CUTOFF {
                    CursorIcon::ResizeHorizontal
                } else if direction.x.abs() < RESIZE_CURSOR_AXIS_CUTOFF {
                    CursorIcon::ResizeVertical
                } else if direction.x.is_sign_positive() == direction.y.is_sign_positive() {
                    CursorIcon::ResizeNwSe
                } else {
                    CursorIcon::ResizeNeSw
                }
            }
        }
    }
}

/// Only emit a placement the command can store, so a clamped offset cannot move the fixed handle.
fn bounded(value: Vec2) -> Option<[f32; 2]> {
    let value = value.to_array();
    value.into_iter().all(|axis| (-MAX_PLACEMENT..=MAX_PLACEMENT).contains(&axis)).then_some(value)
}
