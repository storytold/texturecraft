//! Tooltips as they are painted: one that fades out has left the accessibility tree already, so a label query misses it

use egui_kittest::Harness;
use texturecraft_ui_egui::TextureCraftApp;

/// Frames past the tooltip delay
pub(crate) const TOOLTIP_FRAMES: usize = 60;

/// Where the last frame painted `text`
pub(crate) fn painted_at(harness: &Harness<'_, TextureCraftApp>, text: &str) -> Vec<egui::Rect> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(found) if found.galley.text() == text => Some(found.visual_bounding_rect()),
            _ => None,
        })
        .collect()
}

pub(crate) fn paints(harness: &Harness<'_, TextureCraftApp>, text: &str) -> bool {
    !painted_at(harness, text).is_empty()
}

/// Rests the pointer at `at` until the tooltip `text` shows
pub(crate) fn rest_until_tooltip(harness: &mut Harness<'_, TextureCraftApp>, at: egui::Pos2, text: &str) {
    harness.hover_at(at);
    harness.run_steps(TOOLTIP_FRAMES);
    assert!(paints(harness, text), "the tooltip {text} shows under a resting pointer");
}

/// Runs the fades a user sees; the test harness turns them off
pub(crate) fn with_fades(harness: &mut Harness<'_, TextureCraftApp>) {
    harness.ctx.all_styles_mut(|style| style.animation_time = egui::Style::default().animation_time);
    harness.run_steps(2);
}
