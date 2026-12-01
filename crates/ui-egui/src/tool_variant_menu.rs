//! The tool shelf's variant menus: the button with its corner arrow, what opens the menu and the menu of variants

use egui::{Align2, Color32, CornerRadius, FontId, Id, Key, Modifiers, PointerButton, Rect, Response, Sense, Ui, vec2};
use serde_json::json;
use texturecraft_engine::Tool;
use texturecraft_engine::tool_variant::ToolVariant;

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};
use crate::theme::Tokens;
use crate::tool_variant_icon;
use crate::widgets::painted_icon_button;

/// The corner arrow's size, and its centre's inset from the button's lower-right corner, as fractions of the button height
const ARROW_SCALE: f32 = 0.32;
const ARROW_INSET_SCALE: f32 = 0.16;

/// The menu's distance from the button: past the shelf card's padding
const MENU_GAP: f32 = 6.0;

/// The menu's rows: their height (the icon's square), the inset around them, the space between them and their rounding
const ROW_HEIGHT: f32 = 24.0;
const ROW_INSET: i8 = 3;
const ROW_SPACING: f32 = 2.0;
const ROW_RADIUS: u8 = 4;

/// The gap between a row's icon and its label, and the space after the longest label
const ROW_LABEL_GAP: f32 = 4.0;
const ROW_END_PADDING: f32 = 12.0;

/// The accent bar at the current variant's left edge
const CURRENT_BAR_WIDTH: f32 = 3.0;

/// The keys a focused row takes from egui's focus moves: the menu moves between its rows, and Tab and Escape leave it
const ROW_KEYS: egui::EventFilter = egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true };

/// Temp-data keys under the menu's id: focus the current row on the next frame, and the last pass a row had the focus
const FOCUS_CURRENT_ROW: &str = "focus_current_row";
const FOCUS_IN_MENU: &str = "focus_in_menu";

/// Temp-data key of the shelf button a click gave the keyboard to
const CLICK_FOCUS: &str = "tool_variant_menu::click_focus";

/// A tool's shelf button, without a tooltip: its current variant's icon and the arrow; screen readers get the tool's `name` with the variant as its description
pub(crate) fn button(ui: &mut Ui, variant: ToolVariant, name: &str, selected: bool, size: f32) -> Response {
    let tokens = Tokens::get(ui.ctx());
    let variant_name = tr(variant.label());
    let response = painted_icon_button(ui, name, selected, size, |painter, rect, color, fill| {
        // Clear at rest over the shelf card, a greyed fill faded over it; the arrow stays quieter than the icon until the button lights up
        let (ground, arrow_color) =
            if fill == Color32::TRANSPARENT { (tokens.panel, tokens.text_dim) } else { (tokens.panel.lerp_to_gamma(fill, painter.opacity()), color) };
        tool_variant_icon::paint(painter, rect, variant, color, ground);
        let arrow_centre = rect.right_bottom() - vec2(size, size) * ARROW_INSET_SCALE;
        painter.text(arrow_centre, Align2::CENTER_CENTER, egui_phosphor::regular::CARET_DOWN, FontId::proportional(size * ARROW_SCALE), arrow_color);
    });
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_description(variant_name));
    response
}

/// Whether a shelf tool a click focused has the keyboard: it keeps only Alt+Down, so a shortcut on Enter or Space wins over it
pub(crate) fn click_focused(ctx: &egui::Context) -> bool {
    let focused = ctx.memory(|memory| memory.focused());
    focused.is_some() && ctx.data(|data| data.get_temp::<Id>(Id::unique(CLICK_FOCUS))) == focused
}

/// Opens, shows and closes `tool`'s variant menu beside its shelf `button`; true when this frame's click on the button was the menu's, not a selection
pub(crate) fn menu(app: &mut TextureCraftApp, button: &Response, tool: Tool, selected: bool) -> bool {
    let ctx = button.ctx.clone();
    let popup_id = button.id.with("variants");

    // A greyed tool offers no variants, and an open menu goes when its tool stops being usable
    if !button.enabled() {
        if egui::Popup::is_id_open(&ctx, popup_id) {
            egui::Popup::close_id(&ctx, popup_id);
        }
        return false;
    }

    // A click gives the tool the keyboard, so Alt+Down after it opens the variants; the shortcuts keep every other key (`click_focused`)
    let click_focus = Id::unique(CLICK_FOCUS);
    if button.clicked_by(PointerButton::Primary) {
        button.request_focus();
        ctx.data_mut(|data| data.insert_temp(click_focus, button.id));
    } else if !button.has_focus() && ctx.data(|data| data.get_temp::<Id>(click_focus)) == Some(button.id) {
        ctx.data_mut(|data| data.remove::<Id>(click_focus));
    }

    // A click selects a tool and a click on the selected tool offers its variants; so does Alt+Down on the focused tool
    let click_again = selected && button.clicked();
    let alt_down = button.has_focus() && ctx.input_mut(|input| input.consume_key(Modifiers::ALT, Key::ArrowDown));
    if alt_down || click_again && !button.clicked_by(PointerButton::Primary) {
        ctx.data_mut(|data| data.insert_temp(popup_id.with(FOCUS_CURRENT_ROW), true));
    }

    // A second click while the menu is open closes it: it started outside the open menu
    if click_again || alt_down {
        egui::Popup::open_id(&ctx, popup_id);
    }

    // The shelf comes here for every tool every frame, so only an open menu builds its frame and name
    if egui::Popup::is_id_open(&ctx, popup_id) {
        let frame = egui::Frame::menu(&ctx.global_style()).inner_margin(ROW_INSET);
        let name = trf("{tool} variants", &[("tool", &tr(tool.label()))]);
        egui::Popup::from_response(button)
            .id(popup_id)
            .kind(egui::PopupKind::Menu)
            .open_memory(None)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
            .align(egui::RectAlign::RIGHT_START)
            .gap(MENU_GAP)
            .frame(frame)
            .accessible_name(name)
            .show(|ui| rows(app, ui, tool, popup_id));
    }

    // The button says it has a menu and whether it is open; a menu the keyboard was in gives the focus back when it closes
    let open = egui::Popup::is_id_open(&ctx, popup_id);
    ctx.accesskit_node_builder(button.id, |node| {
        node.set_has_popup(egui::accesskit::HasPopup::Menu);
        node.set_expanded(open);
    });
    if !open && let Some(focus_pass) = ctx.data_mut(|data| data.remove_temp::<u64>(popup_id.with(FOCUS_IN_MENU))) {
        // Only a menu that just closed under the keyboard: not one left long ago, and not one a click went elsewhere from
        if focus_pass + 1 >= ctx.cumulative_pass_nr() && !ctx.input(|input| input.pointer.any_click()) {
            button.request_focus();
        }
    }
    click_again
}

/// One row per variant of `tool`, the current one lit; the menu moves the focus between its rows itself, and Tab leaves it for the button
fn rows(app: &mut TextureCraftApp, ui: &mut Ui, tool: Tool, popup_id: Id) {
    let tokens = Tokens::get(ui.ctx());
    let font = egui::TextStyle::Body.resolve(ui.style());
    let current = ToolVariant::current(&app.session.tool, tool);
    let variants = ToolVariant::of(tool);
    let label_width =
        variants.iter().map(|variant| ui.painter().layout_no_wrap(tr(variant.label()).to_owned(), font.clone(), tokens.text).size().x).fold(0.0, f32::max);
    let width = ROW_HEIGHT + ROW_LABEL_GAP + label_width + ROW_END_PADDING;
    ui.spacing_mut().item_spacing = vec2(0.0, ROW_SPACING);

    // A menu opened from the keyboard starts on the current variant
    let focus_current = ui.data_mut(|data| data.remove_temp::<bool>(popup_id.with(FOCUS_CURRENT_ROW))).unwrap_or_default();
    let mut rows = Vec::with_capacity(variants.len());
    for &variant in variants {
        let label = tr(variant.label());
        let is_current = current == Some(variant);
        let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), is_current, label));
        if focus_current && is_current {
            response.request_focus();
        }

        // The current variant is lit like the active tool and marked with the accent bar, so colour is not its only sign
        let lit = response.hovered() || response.has_focus();
        let fill = if is_current {
            tokens.tool_active
        } else if lit {
            tokens.row_hover
        } else {
            tokens.panel
        };
        let text_color = if is_current || lit { tokens.text_strong } else { tokens.text };
        let painter = ui.painter();
        painter.rect_filled(rect, ROW_RADIUS, fill);
        if is_current {
            let bar = Rect::from_min_size(rect.min, vec2(CURRENT_BAR_WIDTH, ROW_HEIGHT));
            painter.rect_filled(bar, CornerRadius { nw: ROW_RADIUS, sw: ROW_RADIUS, ne: 0, se: 0 }, tokens.accent);
        }
        let icon_rect = Rect::from_min_size(rect.min, vec2(ROW_HEIGHT, ROW_HEIGHT));
        tool_variant_icon::paint(painter, icon_rect, variant, text_color, fill);
        painter.text(icon_rect.right_center() + vec2(ROW_LABEL_GAP, 0.0), Align2::LEFT_CENTER, label, font.clone(), text_color);

        // The current row's fill does not change with the focus, so the keyboard's row is outlined
        if response.has_focus() {
            crate::property_sheet::paint_focus_outline(painter, rect, tokens.text_strong);
        }

        if response.clicked() {
            app.run(variant.command_id(), json!({}));
            egui::Popup::close_id(ui.ctx(), popup_id);
        }
        rows.push(response);
    }

    let Some(focused) = rows.iter().position(Response::has_focus) else { return };

    // egui's own arrow moves could leave the menu for any widget near it, and its Tab would skip past the button
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|data| data.insert_temp(popup_id.with(FOCUS_IN_MENU), pass));
    ui.memory_mut(|memory| memory.set_focus_lock_filter(rows[focused].id, ROW_KEYS));
    let (down, up, tab) = ui.input(|input| (input.key_pressed(Key::ArrowDown), input.key_pressed(Key::ArrowUp), input.key_pressed(Key::Tab)));
    if tab {
        egui::Popup::close_id(ui.ctx(), popup_id);
    } else if down {
        rows[(focused + 1).min(rows.len() - 1)].request_focus();
    } else if up {
        rows[focused.saturating_sub(1)].request_focus();
    }
}
