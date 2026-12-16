//! An eyedropper button: after it is pressed, the next click anywhere in the window picks the color shown there

use std::sync::{Arc, Mutex};

use egui::{Id, Pos2, Ui};
use egui_phosphor::regular as icon;

use crate::widgets::{icon_button, icon_button_without_tooltip};

/// Where the pick in progress is kept between frames
const PICK_ID: &str = "screen_color_pick";

/// Where a screenshot callback leaves the sampled sRGB color for the button that asked for it
type SampledSlot = Arc<Mutex<Option<(Id, [u8; 3])>>>;

/// The pick in progress: which button started it, and the color its screenshot sampled once that arrives
#[derive(Clone, Default)]
struct ScreenColorPick {
    target: Option<Id>,
    /// Filled by the screenshot callback with the target and the sRGB color under the click
    sampled: SampledSlot,
}

/// While a bar is waiting, clicking its own eyedropper again must still cancel the pick.
pub(crate) fn remember_button(response: &egui::Response) {
    let ctx = &response.ctx;
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        let buttons = data.get_temp_mut_or_default::<Vec<(u64, egui::LayerId, egui::Rect)>>(Id::unique("active_eyedroppers"));
        buttons.retain(|(drawn, ..)| *drawn == pass);
        buttons.push((pass, response.layer_id, response.interact_rect));
    });
}

/// One main-window click for a property bar. Capture the panel before the click can
/// move a selection, press a button, or dismiss the colour window.
#[derive(Default)]
pub(crate) struct PanelPick {
    release: bool,
    delivered: Option<Id>,
    target: Option<(u64, Id)>,
    point: Option<Pos2>,
    sampled: SampledSlot,
}

impl PanelPick {
    pub(crate) fn input(&mut self, ctx: &egui::Context, input: &mut egui::RawInput, waiting: &mut Option<Id>, project: u64) {
        if waiting.is_none() && !self.release {
            return;
        }

        input.events.retain(|event| {
            let egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers } = event else { return true };
            if !pressed {
                return !std::mem::take(&mut self.release);
            }
            self.release = false;
            let Some(bar) = *waiting else { return true };
            if modifiers.alt || !ctx.content_rect().contains(*pos) {
                return true;
            }

            let layer = ctx.layer_id_at(*pos);
            if ctx.read_response(crate::viewport::view_3d_id()).is_some_and(|view| view.interact_rect.contains(*pos) && layer == Some(view.layer_id)) {
                return true;
            }

            let pass = ctx.cumulative_pass_nr();
            let cancel = ctx.data(|data| data.get_temp::<Vec<(u64, egui::LayerId, egui::Rect)>>(Id::unique("active_eyedroppers")))
                .is_some_and(|buttons| buttons.iter().any(|(drawn, id, rect)| drawn.saturating_add(1) >= pass && Some(*id) == layer && rect.contains(*pos)));
            if cancel {
                return true;
            }

            self.release = true;
            self.target = Some((project, bar));
            self.point = Some(*pos);
            self.sampled = SampledSlot::default();
            *waiting = None;
            false
        });
    }

    pub(crate) fn update(&mut self, ctx: &egui::Context, project: u64, rearmed: bool) {
        // A hidden bar may never have collected the last pick. Discard it before
        // another frame (possibly a new project) can reuse the same widget ID.
        if let Some(bar) = self.delivered.take() {
            crate::color_picker::ColorPick::delivered(ctx, bar);
        }
        let Some((owner, bar)) = self.target else { return };
        if owner != project || rearmed {
            self.target = None;
            return;
        }

        if let Some(point) = self.point.take() {
            request_sample(ctx, bar, point, self.sampled.clone());
        } else if let Some((_, srgb)) = self.sampled.lock().ok().and_then(|mut slot| slot.take()) {
            self.target = None;
            self.delivered = Some(bar);
            crate::color_picker::ColorPick::deliver(ctx, bar, srgb.map(egui::ecolor::linear_f32_from_gamma_u8));
        }
    }
}

/// An eyedropper button for the linear RGB color `linear`, `size` points square; a picked color lands in `linear` a frame or two after the click
pub fn eyedropper(ui: &mut Ui, id: Id, linear: &mut [f32; 3], tooltip: &str, size: f32) {
    let button = |ui: &mut Ui, picking| icon_button(ui, icon::EYEDROPPER, tooltip, picking, size);
    pick_with(ui, id, linear, button);
}

/// An `eyedropper` with no tooltip, where the reference shows none; `label` still names it for screen readers
pub fn eyedropper_without_tooltip(ui: &mut Ui, id: Id, linear: &mut [f32; 3], label: &str, size: f32) {
    let button = |ui: &mut Ui, picking| icon_button_without_tooltip(ui, icon::EYEDROPPER, label, picking, size);
    pick_with(ui, id, linear, button);
}

/// The eyedropper behaviour behind `button`, which draws the button and gets whether a pick is waiting
fn pick_with(ui: &mut Ui, id: Id, linear: &mut [f32; 3], button: impl FnOnce(&mut Ui, bool) -> egui::Response) {
    let key = Id::unique(PICK_ID);
    let mut pick: ScreenColorPick = ui.data(|data| data.get_temp(key)).unwrap_or_default();
    let picking = pick.target == Some(id);

    let button = button(ui, picking);
    if button.clicked() {
        pick.target = if picking { None } else { Some(id) };
    } else if picking {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        let (clicked, pointer) = ui.input(|input| (input.pointer.primary_clicked(), input.pointer.interact_pos()));
        let escaped = crate::framework::escape_pressed(ui.ctx());
        if escaped {
            pick.target = None;
        } else if clicked && let Some(point) = pointer {
            request_sample(ui.ctx(), id, point, pick.sampled.clone());
            pick.target = None;
        }
    }

    let landed = pick.sampled.lock().ok().and_then(|mut sampled| sampled.take_if(|(target, _)| *target == id));
    if let Some((_, srgb)) = landed {
        *linear = srgb.map(|channel| texturecraft_engine::texel::srgb_to_linear(f32::from(channel) / 255.0));
    }

    ui.data_mut(|data| data.insert_temp(key, pick));
}

/// Screenshot the next frame and put the color at `point` (in points) into `sampled` for `target`
fn request_sample(ctx: &egui::Context, target: Id, point: Pos2, sampled: SampledSlot) {
    let pixels_per_point = ctx.pixels_per_point();
    let repaint = ctx.clone();
    let callback = egui::ScreenshotCallback::new(move |image| {
        if let (Some(color), Ok(mut slot)) = (pixel_at(&image, point, pixels_per_point), sampled.lock()) {
            *slot = Some((target, color));
        }
        repaint.request_repaint();
    });
    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(callback));
    ctx.request_repaint();
}

/// The sRGB color of `image` under `point` (in points at `pixels_per_point`); `None` outside it
fn pixel_at(image: &egui::ColorImage, point: Pos2, pixels_per_point: f32) -> Option<[u8; 3]> {
    let (x, y) = ((point.x * pixels_per_point).floor(), (point.y * pixels_per_point).floor());
    let [width, height] = image.size;
    if !(x >= 0.0 && y >= 0.0 && (x as usize) < width && (y as usize) < height) {
        return None;
    }

    let color = image.pixels.get(y as usize * width + x as usize)?;
    Some([color.r(), color.g(), color.b()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pixel_under_the_point_is_sampled_at_the_display_scale() {
        let mut image = egui::ColorImage::filled([4, 2], egui::Color32::BLACK);
        image.pixels[4 + 3] = egui::Color32::from_rgb(10, 20, 30);

        assert_eq!(pixel_at(&image, egui::pos2(1.6, 0.6), 2.0), Some([10, 20, 30]));
        assert_eq!(pixel_at(&image, egui::pos2(0.2, 0.2), 2.0), Some([0, 0, 0]));
        for outside in [egui::pos2(-0.1, 0.0), egui::pos2(2.0, 0.0), egui::pos2(0.0, 1.0), egui::pos2(f32::NAN, 0.0)] {
            assert_eq!(pixel_at(&image, outside, 2.0), None, "{outside:?}");
        }
    }
}
