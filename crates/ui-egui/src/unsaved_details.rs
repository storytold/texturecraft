//! The unsaved-changes question's details: the steps since the last save, newest first

use egui::{Context, Id, RichText, Ui};
use texturecraft_engine::steps_since_save::StepsSinceSave;

use crate::i18n::{tr, tr_history, trf};
use crate::theme::Tokens;

/// The list scrolls past this height, so the question keeps its buttons on a short screen
const LIST_MAX_HEIGHT: f32 = 132.0;
/// Text size of the steps
const STEP_TEXT_SIZE: f32 = 12.0;
/// Text size of the count and the notes under the steps
const NOTE_TEXT_SIZE: f32 = 11.0;
/// Space between the count and the list
const COUNT_GAP: f32 = 4.0;
/// The list frame's corner radius
const LIST_CORNER_RADIUS: f32 = 4.0;
/// The list frame's inner margin (horizontal, vertical)
const LIST_MARGIN: egui::Margin = egui::Margin::symmetric(8, 6);

fn open_id() -> Id {
    Id::unique("unsaved_details_open")
}

/// Whether the details are shown
pub fn is_open(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(open_id())).unwrap_or(false)
}

/// Keep the details shown or hidden; the next question starts hidden after `closed`
pub fn store(ctx: &Context, open: bool, closed: bool) {
    ctx.data_mut(|data| data.insert_temp(open_id(), open && !closed));
}

/// The Show Details / Hide Details button
pub fn toggle(ui: &mut Ui, open: &mut bool) {
    let text = if *open { tr("Hide Details") } else { tr("Show Details") };
    if ui.button(text).clicked() {
        *open = !*open;
    }
}

/// The count, then a framed list of the steps since the save, newest first
pub fn list(ui: &mut Ui, steps: &StepsSinceSave) {
    let tokens = Tokens::get(ui.ctx());
    let count = steps.len();
    ui.label(RichText::new(trf("Changes since the last save: {count}", &[("count", &count)])).size(NOTE_TEXT_SIZE).color(tokens.text_dim));
    ui.add_space(COUNT_GAP);
    egui::Frame::NONE.fill(tokens.field).stroke(egui::Stroke::new(1.0, tokens.field_border)).corner_radius(LIST_CORNER_RADIUS).inner_margin(LIST_MARGIN).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().max_height(LIST_MAX_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
                for label in steps.done.iter().rev() {
                    ui.label(RichText::new(tr_history(label)).size(STEP_TEXT_SIZE));
                }
                for label in steps.undone.iter().rev() {
                    ui.label(RichText::new(trf("Undone: {step}", &[("step", &tr_history(label))])).size(STEP_TEXT_SIZE));
                }
                if steps.older_left_out {
                    ui.label(RichText::new(tr("Older changes are no longer in the history")).size(NOTE_TEXT_SIZE).color(tokens.text_dim));
                } else if steps.is_empty() {
                    ui.label(RichText::new(tr("These changes are not undo steps")).size(NOTE_TEXT_SIZE).color(tokens.text_dim));
                }
            });
        },
    );
}
