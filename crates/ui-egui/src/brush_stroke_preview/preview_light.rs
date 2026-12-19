use egui::{EventFilter, Key, Modifiers, PointerButton, Response, Ui, Vec2, vec2};
use texturecraft_engine::geom::glam::{Quat, Vec3};

use super::PreviewPointer;
use crate::i18n::{tr, trf};
use crate::preview_image::DEFAULT_PREVIEW_LIGHT;

const RADIANS_PER_POINT: f32 = 0.025;
const KEY_STEP_RADIANS: f32 = std::f32::consts::PI / 12.0;

/// Update the studio light of one preview surface, leaving the painted material alone.
pub(crate) fn update(ui: &Ui, response: &Response, reset: bool) -> [f32; 3] {
    let gesture = PreviewPointer::read(ui, response);
    let mut delta = Vec2::ZERO;
    if gesture.held && response.dragged_by(PointerButton::Primary) {
        delta = response.drag_delta() * RADIANS_PER_POINT;
    }
    let captured_drag = gesture.held && response.drag_started_by(PointerButton::Primary);
    let captured_click = (gesture.started || gesture.finished) && response.clicked_by(PointerButton::Primary);
    if captured_drag || captured_click {
        response.request_focus();
    }
    if response.has_focus() {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(response.id, EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() });
        });
        let arrows = [(Key::ArrowLeft, vec2(-1.0, 0.0)), (Key::ArrowRight, vec2(1.0, 0.0)), (Key::ArrowUp, vec2(0.0, -1.0)), (Key::ArrowDown, vec2(0.0, 1.0))];
        for (key, step) in arrows {
            if ui.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                delta += step * KEY_STEP_RADIANS;
            }
        }
        ui.painter().rect_stroke(response.rect, 2.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
    }

    let reset_key = response.has_focus() && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
    let reset_light = reset || reset_key || (response.clicked() && !response.clicked_by(PointerButton::Primary));
    let angles = ui.data_mut(|data| {
        let angles = data.get_temp_mut_or_default::<Vec2>(response.id);
        if reset_light {
            *angles = Vec2::ZERO;
        } else if delta.is_finite() {
            *angles += delta;
            angles.x = angles.x.rem_euclid(std::f32::consts::TAU);
            angles.y = angles.y.clamp(-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);
        }
        *angles
    });
    let yaw = (angles.x + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let horizontal = yaw.to_degrees().round() as i32;
    let vertical = angles.y.to_degrees().round() as i32;
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::Role::Button, response.enabled(), tr("Preview light"));
        info.current_text_value = Some(trf(
            "Horizontal rotation {horizontal} degrees, vertical rotation {vertical} degrees",
            &[("horizontal", &horizontal), ("vertical", &vertical)],
        ));
        info
    });
    response.clone().on_hover_text(tr("Drag or use the arrow keys to turn the preview light. Press Enter to reset it."));

    let light = Quat::from_rotation_y(angles.x) * Quat::from_rotation_x(angles.y) * Vec3::from_array(DEFAULT_PREVIEW_LIGHT);
    light.to_array()
}
