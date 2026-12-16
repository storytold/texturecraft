//! Keyboard helper: a card listing what the held Ctrl, Shift or Alt key does with the pointer over a view

use egui::{Align2, FontId, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use texturecraft_engine::Tool;

use crate::TextureCraftApp;
use crate::i18n::{n_, tr};
use crate::keymap::{BrushExtra, Mouse};
use crate::nav_view::NavView;
use crate::theme::Tokens;

/// Space round the card's rows and between a key chip and its text
const PADDING: f32 = 8.0;
const ROW_HEIGHT: f32 = 22.0;
const CHIP_HEIGHT: f32 = 18.0;
const CHIP_PADDING: f32 = 7.0;
const CHIP_FONT_SIZE: f32 = 11.0;
const TEXT_FONT_SIZE: f32 = 12.0;
const ROUNDING: f32 = 6.0;
const CHIP_ROUNDING: f32 = 4.0;
/// How much of the panel colour the card's background keeps: the view shows through a little, the lines stay readable
const CARD_OPACITY: f32 = 0.8;

/// The card's corner from the view's bottom left: clear of the axes drawn there
const CORNER_OFFSET: egui::Vec2 = vec2(12.0, 64.0);

/// What `action` does in `view` with `tool`, or `None` where the view or tool has no use for it
fn action_text(action: Mouse, view: NavView, tool: Tool) -> Option<&'static str> {
    let scene = view == NavView::Scene;
    let brush = crate::viewport::brush_tool(tool);
    Some(match action {
        Mouse::Rotate if scene => n_("Orbit"),
        Mouse::Rotate => n_("Turn the view"),
        Mouse::SnapRotate if scene => n_("Camera snap rotate"),
        Mouse::SnapRotate => n_("Turn the view in snapped steps"),
        Mouse::Translate => n_("Pan"),
        Mouse::Zoom => n_("Zoom"),
        Mouse::Environment if scene => n_("Turn the environment light (3D view)"),
        Mouse::Focus if scene => n_("Focus on the point under the cursor"),
        Mouse::TextureSet if scene => n_("Select the texture set under the cursor"),
        Mouse::Line if brush => n_("Paint a straight line from where the last stroke ended"),
        Mouse::SnapLine if brush => n_("Draw snapped straight lines"),
        Mouse::Size if brush => n_("Brush size (left/right) and hardness (up/down)"),
        Mouse::Flow if brush => n_("Brush flow (left/right) and angle (up/down)"),
        _ => return None,
    })
}

/// What a brush gesture outside the mouse bindings does
fn extra_text(extra: BrushExtra) -> &'static str {
    match extra {
        BrushExtra::Wheel => n_("Brush size"),
        BrushExtra::FineSize => n_("Brush size and hardness in fine steps"),
    }
}

/// The card's rows for what is held, from the mouse bindings in use: the pointer chord, then what it does
pub(crate) fn rows(app: &TextureCraftApp, held: egui::Modifiers, view: NavView) -> Vec<(String, &'static str)> {
    let tool = app.session.tool.tool;
    let mut rows: Vec<_> =
        app.bindings.gestures_with(held).into_iter().filter_map(|(action, chord)| action_text(action, view, tool).map(|text| (chord, tr(text)))).collect();
    if crate::viewport::brush_tool(tool) {
        rows.extend(app.bindings.brush_extras_with(held).into_iter().map(|(extra, chord)| (chord, tr(extra_text(extra)))));
    }
    rows
}

/// Draw the card at the bottom left of the view `rect` while a modifier is held over it
pub(crate) fn show(app: &TextureCraftApp, ui: &Ui, rect: Rect, view: NavView) {
    if !app.ui.prefs.show_keyboard_helper || !app.session.project_open || !ui.rect_contains_pointer(rect) {
        return;
    }

    let rows = rows(app, ui.input(|input| input.modifiers), view);
    if rows.is_empty() {
        return;
    }

    let tokens = Tokens::get(ui.ctx());
    let painter = ui.painter_at(rect);
    let (chip_font, text_font) = (FontId::proportional(CHIP_FONT_SIZE), FontId::proportional(TEXT_FONT_SIZE));
    let width_of = |text: &str, font: &FontId| painter.layout_no_wrap(text.to_owned(), font.clone(), tokens.text).size().x;
    let chip_width = rows.iter().map(|(chord, _)| width_of(chord, &chip_font)).fold(0.0, f32::max) + 2.0 * CHIP_PADDING;
    let text_width = rows.iter().map(|(_, text)| width_of(text, &text_font)).fold(0.0, f32::max);
    let size = vec2(PADDING + chip_width + PADDING + text_width + PADDING, 2.0 * PADDING + ROW_HEIGHT * rows.len() as f32);

    // A view too short for the card and the axes below it shows none
    if size.y + CORNER_OFFSET.y > rect.height() {
        return;
    }

    let card = Rect::from_min_size(pos2(rect.left() + CORNER_OFFSET.x, rect.bottom() - CORNER_OFFSET.y - size.y), size);
    painter.rect(card, ROUNDING, tokens.panel.gamma_multiply(CARD_OPACITY), Stroke::new(1.0, tokens.separator), StrokeKind::Inside);
    for (index, (chord, text)) in rows.iter().enumerate() {
        let y = card.top() + PADDING + ROW_HEIGHT * (index as f32 + 0.5);
        let chip = Rect::from_min_size(pos2(card.left() + PADDING, y - CHIP_HEIGHT * 0.5), vec2(chip_width, CHIP_HEIGHT));
        painter.rect(chip, CHIP_ROUNDING, tokens.button, Stroke::new(1.0, tokens.button_border), StrokeKind::Inside);
        painter.text(chip.center(), Align2::CENTER_CENTER, chord, chip_font.clone(), tokens.text);
        painter.text(pos2(chip.right() + PADDING, y), Align2::LEFT_CENTER, *text, text_font.clone(), tokens.text);
    }

    // Screen readers hear the lines once when the card appears or changes
    let spoken = rows.iter().map(|(chord, text)| format!("{chord}: {text}")).collect::<Vec<_>>().join("; ");
    let label = format!("{}: {spoken}", tr("Keyboard helper"));
    let announced = ui.interact(card, egui::Id::unique("keyboard_helper").with(view), egui::Sense::empty());
    announced.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &label));
    ui.ctx().accesskit_node_builder(announced.id, |node| node.set_live(egui::accesskit::Live::Polite));
}
