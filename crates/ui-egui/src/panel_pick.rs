//! Give an armed colour bar the first click over a panel. Canvas clicks use the viewport's colour sample.
use craft::color_ui::ui::ScreenPick;
use craft::theme::Srgba;
use craft::ui::runtime::overlay::{OpenFilter, any_open};
use craft::ui::runtime::pointer::press_winner_at;
use craft::ui::runtime::windows::{ScreenshotSlot, WindowHost};
use egui::{Context, Event, Id, PointerButton, RawInput};

use crate::TextureCraftApp;

/// Like the shared picker's drag sample, hold at most one frame.
const FRAME_BYTES: usize = 256 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct PanelPick {
    release: bool,
    sample: Option<Sample>,
    bar: Option<WaitingBar>,
}

struct Sample {
    project: u64,
    owner: u64,
    at: egui::Pos2,
    scale: f32,
    slot: ScreenshotSlot,
}

struct WaitingBar {
    pass: u64,
    project: u64,
    owner: u64,
    dropper: Id,
}

impl PanelPick {
    pub(crate) fn observe(&mut self, ctx: &Context, project: u64, owner: Id, dropper: Id) {
        self.bar = Some(WaitingBar { pass: ctx.cumulative_pass_nr(), project, owner: ScreenPick::key(owner), dropper });
    }
}

impl TextureCraftApp {
    pub(crate) fn panel_pick_input(&mut self, ctx: &Context, input: &mut RawInput) {
        let state = &mut self.panel_pick;
        if state.bar.is_none() && !state.release {
            return;
        }
        let pick = &mut self.screen_pick;
        let project = self.session.project_id;
        let views = [self.scene_canvas, self.uv_canvas];
        if let Some(bar) = &state.bar {
            if pick.armed() != Some(bar.owner) {
                state.sample = None;
                state.bar = None;
            } else if bar.project != project
                || bar.pass.saturating_add(1) < ctx.cumulative_pass_nr()
                || any_open(ctx, OpenFilter::Modal)
                || self.ui.windows.settings
            {
                state.sample = None;
                state.bar = None;
                pick.cancel();
            }
        }
        input.events.retain(|event| {
            if matches!(event, Event::Key { key: egui::Key::Escape, pressed: true, .. }) && state.bar.is_some() {
                state.sample = None;
                state.bar = None;
                pick.cancel();
                return false;
            }
            let Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers } = event else { return true };
            if !pressed {
                return !std::mem::take(&mut state.release);
            }
            state.release = false;
            let Some(owner) = pick.armed() else { return true };
            let Some(bar) = &state.bar else { return true };
            if modifiers.alt || !ctx.content_rect().contains(*pos) {
                return true;
            }
            if press_winner_at(ctx, *pos).is_some_and(|(id, _)| id == bar.dropper || views.contains(&Some(id))) {
                return true;
            }

            let host = WindowHost::of(ctx);
            let viewport = host.current();
            state.release = true;
            state.sample = Some(Sample { project, owner, at: *pos, scale: ctx.pixels_per_point(), slot: host.screenshot(viewport, FRAME_BYTES) });
            false
        });
    }

    pub(crate) fn deliver_panel_pick(&mut self, ctx: &Context) {
        let Some(Sample { project, owner, at, scale, slot }) = &self.panel_pick.sample else { return };
        if *project != self.session.project_id || self.screen_pick.armed() != Some(*owner) || any_open(ctx, OpenFilter::Modal) {
            self.panel_pick.sample = None;
            return;
        }
        let Some(frame) = slot.take() else { return };
        let pixel = frame.ok().and_then(|frame| {
            let (x, y) = ((at.x * scale).floor() as usize, (at.y * scale).floor() as usize);
            let [w, h] = frame.size;
            if x >= w || y >= h {
                return None;
            }
            frame.pixels.get(y * w + x).copied()
        });
        self.panel_pick.sample = None;
        if let Some(color) = pixel {
            let [r, g, b, _] = color.to_array().map(|value| f32::from(value) / 255.0);
            self.screen_pick.answer_armed(Srgba::rgb(r, g, b));
        } else {
            self.screen_pick.cancel();
        }
    }
}
