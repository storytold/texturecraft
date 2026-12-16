use egui::{Id, Pos2};

use super::{SampledSlot, request_sample};

type Buttons = Vec<(u64, egui::LayerId, egui::Rect)>;

const BUTTONS_KEY: &str = "active_eyedroppers";

/// Clicking the active eyedropper again must still cancel the pick
pub(crate) fn remember_button(response: &egui::Response) {
    let ctx = &response.ctx;
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        let buttons = data.get_temp_mut_or_default::<Buttons>(Id::unique(BUTTONS_KEY));
        buttons.retain(|(drawn, ..)| *drawn == pass);
        buttons.push((pass, response.layer_id, response.interact_rect));
    });
}

/// Capture a panel click before it activates a control or dismisses the colour window
#[derive(Default)]
pub(crate) struct PanelPick {
    release: bool,
    delivered: Option<Id>,
    target: Option<(u64, Id)>,
    point: Option<Pos2>,
    sampled: SampledSlot,
}

impl PanelPick {
    /// A modal owns the next click. Ignore any sample that has not reached the property yet
    pub(crate) fn cancel(&mut self) {
        self.release = false;
        self.target = None;
        self.point = None;
    }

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
            let views = [crate::viewport::view_3d_id(), crate::viewport::view_2d_id()];
            if views.into_iter().any(|id| ctx.read_response(id).is_some_and(|view| view.interact_rect.contains(*pos) && layer == Some(view.layer_id))) {
                return true;
            }

            let pass = ctx.cumulative_pass_nr();
            let cancel = ctx
                .data(|data| data.get_temp::<Buttons>(Id::unique(BUTTONS_KEY)))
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
        // Discard a hidden bar's uncollected pick before a new project can reuse its ID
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
