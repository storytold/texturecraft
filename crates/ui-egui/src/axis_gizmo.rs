//! The axis gizmo in a view's corner: which way the scene's X, Y and Z, or the texture's U and V, point on screen.

use craft::behavior::kurbo::Vec2 as DocVec;
use craft::behavior::{CanvasView, Metrics};
use craft::ui::contract::{Common, Component, Cx, MeasureCx, PaintUi, Props as _, Role};
use craft::ui::primitives::{PaintShape, StrokeWidth, TextRun};
use craft::ui::style::{ComponentStyle, StyleColor, StyleCx, TypeRole};
use egui::{Response, Vec2, vec2};
use texturecraft_engine::geom::glam::{Mat4, Vec3};

use crate::i18n::tr;

/// The gizmo's look: its side and the data colours of its axes.
#[derive(Clone, Debug, PartialEq, ComponentStyle)]
#[non_exhaustive]
pub struct AxisGizmoStyle {
    #[style(metrics)]
    metrics: Metrics,
    /// The side of the square the gizmo takes.
    side: f32,
    /// X and U.
    red: StyleColor,
    /// Y and V.
    green: StyleColor,
    /// Z.
    blue: StyleColor,
    /// The axis letters.
    text: StyleColor,
}

/// Which data colour an axis takes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hue {
    Red,
    Green,
    Blue,
}

/// One axis as the gizmo draws it: its colour, its letter and its screen direction, at most one point long (a scene
/// axis seen end on is shorter).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Axis {
    hue: Hue,
    letter: &'static str,
    direction: Vec2,
}

/// A display-only gizmo naming the directions of a view's axes: X, Y and Z of the 3D view's camera, or U and V of the
/// 2D view's texture, turned and mirrored with the view.
#[derive(craft::ui::contract::Component, craft::ui::contract::Props)]
#[component(canvas_control, content_painter, sample = AxisGizmo::sample)]
pub(crate) struct AxisGizmo {
    #[common]
    common: Common,
    axes: Vec<Axis>,
}

impl AxisGizmo {
    /// The scene's X, Y and Z axes as the camera `view` (world to view) shows them: foreshortened as they turn
    /// towards or away from the viewer.
    pub(crate) fn scene(view: Mat4) -> Self {
        let axes = [(Vec3::X, Hue::Red, "X"), (Vec3::Y, Hue::Green, "Y"), (Vec3::Z, Hue::Blue, "Z")]
            .into_iter()
            .map(|(axis, hue, letter)| {
                let d = view.transform_vector3(axis);
                // View space has y up; the screen has y down
                Axis { hue, letter, direction: finite_or_zero(vec2(d.x, -d.y)) }
            })
            .collect();
        AxisGizmo { common: Common::new(), axes }.label(tr("World axes").to_owned())
    }

    /// The texture's U and V axes as the 2D `view` shows them.
    pub(crate) fn uv(view: &CanvasView) -> Self {
        let (u, v) = uv_directions(view);
        let axes = vec![Axis { hue: Hue::Red, letter: "U", direction: u }, Axis { hue: Hue::Green, letter: "V", direction: v }];
        AxisGizmo { common: Common::new(), axes }.label(tr("Texture axes").to_owned())
    }

    /// The gizmo of an upright camera, for the suite.
    fn sample() -> Self {
        AxisGizmo::scene(Mat4::IDENTITY)
    }
}

/// The screen directions, one point long, of the texture's U axis (along the atlas's top edge, document +x) and V axis
/// (up the atlas, document −y, since texels count down from the top) in the 2D `view`: they follow the view's turn,
/// which is clockwise degrees, and its mirror.
pub(crate) fn uv_directions(view: &CanvasView) -> (Vec2, Vec2) {
    let unit = |doc: DocVec| finite_or_zero(view.map_vec(doc).normalized());
    (unit(DocVec::new(1.0, 0.0)), unit(DocVec::new(0.0, -1.0)))
}

/// `v`, or zero when a degenerate view made it not a number.
fn finite_or_zero(v: Vec2) -> Vec2 {
    if v.is_finite() { v } else { Vec2::ZERO }
}

impl Component for AxisGizmo {
    const ROLE: Role = Role::IMAGE;
    const PARTS: bool = false;
    const STOPS: bool = false;
    const INPUT: craft::behavior::Input = craft::behavior::Input::Display;
    const SHOWS_LABEL: bool = false;
    const OVERLAYS: bool = false;
    type Style = AxisGizmoStyle;
    type Output = Response;

    fn style(cx: &StyleCx<'_>, _: AxisGizmoStyleKey) -> AxisGizmoStyle {
        let side = cx.tokens.size.control.md;
        AxisGizmoStyle {
            metrics: Metrics::new().min_size(Vec2::splat(side)),
            side,
            red: cx.color(cx.tokens.color.data.red),
            green: cx.color(cx.tokens.color.data.green),
            blue: cx.color(cx.tokens.color.data.blue),
            text: cx.color(cx.tokens.color.text.normal),
        }
    }

    fn measure(&mut self, cx: &MeasureCx<'_, Self>) -> Vec2 {
        Vec2::splat(cx.style.side)
    }

    fn paint(&mut self, ui: &mut PaintUi<'_>, cx: &Cx<'_, Self>) {
        let rect = cx.core.rect;
        let draw = ui.draw();
        let center = rect.center();
        let reach = rect.width().min(rect.height()) * 0.5;
        for axis in &self.axes {
            let color = match axis.hue {
                Hue::Red => cx.style.red,
                Hue::Green => cx.style.green,
                Hue::Blue => cx.style.blue,
            };
            let letter = draw.layout(&TextRun::new(axis.letter).role(TypeRole::Caption).color(cx.style.text), f32::INFINITY);
            // The letter sits at the end of the axis inside the square; the line stops short of it
            let letter_radius = letter.size().max_elem() * 0.5;
            let arm = (reach - 2.0 * letter_radius).max(0.0);
            let end = center + axis.direction * arm;
            draw.stroke(&PaintShape::Path(vec![center, end]), StrokeWidth::Medium, color);
            let letter_center = center + axis.direction * (arm + letter_radius);
            draw.galley(letter_center - letter.size() * 0.5, &letter);
        }
    }

    fn finish(self, cx: Cx<'_, Self>) -> Response {
        cx.response.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::behavior::kurbo::Point;
    use egui::{Pos2, Rect};

    #[test]
    fn the_axis_gizmo_points_along_the_texture_s_u_and_v_edges_at_any_rotation() {
        let atlas = (2048.0, 1024.0);
        for rotation in [0.0, 34.0, 90.0, 143.0, 229.0, 300.0] {
            for flip in [false, true] {
                let view =
                    CanvasView::new(Rect::from_min_size(Pos2::ZERO, egui::vec2(500.0, 300.0)), Point::new(900.0, 400.0), 0.3).rotation(rotation).flip_x(flip);
                let (u, v) = uv_directions(&view);
                let u_edge = (view.to_screen(Point::new(atlas.0, 0.0)) - view.to_screen(Point::new(0.0, 0.0))).normalized();
                let v_edge = (view.to_screen(Point::new(0.0, 0.0)) - view.to_screen(Point::new(0.0, atlas.1))).normalized();
                assert!((u - u_edge).length() < 1e-4, "{rotation}° {flip}: U {u:?} runs along the top edge {u_edge:?}");
                assert!((v - v_edge).length() < 1e-4, "{rotation}° {flip}: V {v:?} runs up the atlas {v_edge:?}");
            }
        }
    }
}
