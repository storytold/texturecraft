//! Polygon Fill's controls and 3D loop gestures.

use egui::{Color32, Event, Id, PointerButton, Pos2, Rect, Response, Sense, Stroke, Ui, WidgetInfo};
use egui_phosphor::regular as icon;
use serde_json::json;
use texturecraft_engine::core::{BlendMode, Channel};
use texturecraft_engine::geom::glam::Vec2;
use texturecraft_engine::{FillSelection, PolygonFillSettings, Tool};

use crate::TextureCraftApp;
use crate::color_picker::ColorPick;
use crate::i18n::{tr, trf};
use crate::keymap::Mouse;
use crate::theme::Tokens;
use crate::widgets::icon_button;

pub(crate) fn selection_buttons(app: &mut TextureCraftApp, ui: &mut Ui) {
    let size = ui.spacing().interact_size.y;
    for (selection, name, glyph, label) in [
        (FillSelection::Rectangle, "rectangle", icon::SELECTION, tr("Rectangle fill")),
        (FillSelection::WholeLoop, "wholeLoop", icon::CIRCLE, tr("Whole polygon loop")),
        (FillSelection::PartialLoop, "partialLoop", icon::LINE_SEGMENT, tr("Partial polygon loop")),
    ] {
        if icon_button(ui, glyph, label, app.session.tool.polygon_fill.selection == selection, size).clicked() {
            app.run("tool.fillSelection", json!({"shape": name}));
        }
    }
}

pub(crate) fn blend_menu(app: &mut TextureCraftApp, ui: &mut Ui) {
    let current = app.session.tool.polygon_fill.blend;
    let mut mode = current;
    egui::ComboBox::from_label(tr("Blend mode")).selected_text(tr(current.label())).show_ui(ui, |ui| {
        for mode_option in BlendMode::all().filter(|mode| PolygonFillSettings::supports_blend(*mode)) {
            ui.selectable_value(&mut mode, mode_option, tr(mode_option.label()));
        }
    });
    if mode != current {
        app.run("tool.fillBlending", json!({"mode": mode.label()}));
    }
}

/// Both displays edit the same value so they cannot disagree after a pick.
pub(crate) fn swatch(app: &mut TextureCraftApp, ui: &mut Ui, mask: bool) {
    let channel = Channel::BaseColor;
    let fill = &app.session.tool.polygon_fill;
    let id = picker_id(mask);
    let mut linear = if mask { [fill.mask_value; 3] } else { app.session.tool.values.get(&channel).copied().unwrap_or(channel.default_value()) };
    let label = if mask { tr("Fill gray") } else { tr("Fill color") };
    let changed = if mask {
        let mut gray = linear[0];
        let (chip, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
        let value = (texturecraft_engine::texel::linear_to_srgb(gray) * 255.0).round() as u8;
        let border = Stroke::new(1.0, Tokens::get(ui.ctx()).field_border);
        ui.painter().rect(chip, 3.0, Color32::from_gray(value), border, egui::StrokeKind::Inside);
        let changed = ui.add(egui::Slider::new(&mut gray, 0.0..=1.0).text(label)).changed();
        linear = [gray; 3];
        changed
    } else {
        fill_color_swatch(ui, label, &mut linear)
    };
    let label = if mask { tr("Pick fill gray") } else { tr("Pick fill color") };
    if icon_button(ui, icon::EYEDROPPER, label, app.picking_color == Some(id), ui.spacing().interact_size.y).clicked() {
        app.picking_color = (app.picking_color != Some(id)).then_some(id);
    }

    let sample = ColorPick::delivered(ui.ctx(), id);
    if let Some(color) = sample.or(changed.then_some(linear)) {
        if mask {
            // Model mask samples have equal components. External screen colors use luminance.
            let gray = texturecraft_engine::core::lum(color);
            app.run("tool.material", json!({"target": "polygonFill", "maskValue": gray}));
        } else {
            app.run("tool.material", json!({"target": "polygonFill", "channel": channel.id(), "color": color}));
        }
    }
}

fn fill_color_swatch(ui: &mut Ui, label: &str, linear: &mut [f32; 3]) -> bool {
    const PICKER_WIDTH: f32 = 275.0;

    let srgb = linear.map(texturecraft_engine::texel::linear_to_srgb);
    let [r, g, b] = crate::color_picker::eight_bit(srgb);
    let mut color = Color32::from_rgb(r, g, b);
    let (rect, response) = ui.allocate_exact_size(ui.spacing().interact_size, Sense::click());
    let response = response.on_hover_text(label);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let tokens = Tokens::get(ui.ctx());
    let border = if response.has_focus() { tokens.accent } else { tokens.field_border };
    ui.painter().rect(rect, 4.0, color, Stroke::new(1.0, border), egui::StrokeKind::Inside);

    let popup_id = response.id.with("fill_color");
    let ctx = ui.ctx();
    let was_open = egui::Popup::is_id_open(ctx, popup_id);
    let shown = egui::Popup::menu(&response)
        .id(popup_id)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| crate::widgets::color_picker(ui, popup_id.with("picker"), &mut color, PICKER_WIDTH));
    if egui::Popup::is_id_open(ctx, popup_id) {
        if let Some(popup) = &shown {
            crate::color_picker::remember_window(ctx, popup.response.rect);
        }
    } else if was_open {
        crate::color_picker::forget_window(ctx);
        if ui.input(|input| input.pointer.any_down() || input.pointer.any_released()) {
            crate::color_picker::closed_by_press(ctx);
        }
    }
    let value = crate::color_picker::hex([color.r(), color.g(), color.b()].map(|byte| f32::from(byte) / 255.0));
    ctx.accesskit_node_builder(response.id, |node| node.set_value(value));
    let changed = shown.is_some_and(|popup| popup.inner);
    if changed {
        *linear = [color.r(), color.g(), color.b()].map(|byte| texturecraft_engine::texel::srgb_to_linear(f32::from(byte) / 255.0));
    }
    changed
}

/// The existing viewport eyedropper samples the actual mask for the Polygon Fill gray swatch.
pub(crate) fn scene_picker_color(app: &TextureCraftApp, bar: Id, point: Vec2, viewport: Vec2) -> Option<[f32; 3]> {
    if bar == picker_id(true) || bar == picker_id(false) {
        let target = crate::dock::polygon_fill_paints_mask(app).ok()?;
        (app.session.tool.tool == Tool::PolygonFill && bar == picker_id(target)).then_some(())?;
        return app.session.polygon_fill_color_at(point, viewport).ok();
    }

    app.session.color_at(point, viewport).ok()?.get(&Channel::BaseColor).copied()
}

fn picker_id(mask: bool) -> Id {
    Id::unique(("polygon_fill_eyedropper", mask))
}

#[derive(Clone, Copy)]
struct Gesture {
    origin: Pos2,
    shape: FillSelection,
    interrupted: bool,
}

pub(crate) struct LoopPreview {
    start: Pos2,
    end: Pos2,
    polygons: usize,
}

/// Returns whether the current press owns a rectangle and, while dragging a partial loop, its preview.
pub(crate) fn scene_fill_input(app: &mut TextureCraftApp, ui: &Ui, response: &Response, viewport: Vec2, enabled: bool) -> (bool, Option<LoopPreview>) {
    let id = response.id.with("polygon_fill_loop");
    let (held, pointer) = ui.input(|input| (input.pointer.primary_down(), input.pointer.latest_pos()));
    if !enabled || app.session.tool.tool != Tool::PolygonFill {
        let interrupted = ui.data_mut(|data| {
            let Some(mut gesture) = data.get_temp::<Gesture>(id) else { return false };
            let rectangle = gesture.shape == FillSelection::Rectangle;
            if rectangle {
                data.remove::<Pos2>(crate::viewport::polygon_fill_box_id(response));
            }
            let first_interruption = !gesture.interrupted;
            if !held || rectangle {
                data.remove::<Gesture>(id);
            } else {
                gesture.interrupted = true;
                data.insert_temp(id, gesture);
            }
            first_interruption
        });
        if interrupted {
            app.session.end_polygon_fill_box();
        }
        return (false, None);
    }

    let press = ui.input(|input| {
        input.events.iter().find_map(|event| match event {
            Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers }
                if response.interact_rect.contains(*pos)
                    && (response.hovered() || response.is_pointer_button_down_on())
                    && !app.bindings.mouse(Mouse::Rotate, *modifiers)
                    && !app.bindings.mouse(Mouse::SnapRotate, *modifiers)
                    && app.bindings.pan_button(*modifiers) != Some(PointerButton::Primary) =>
            {
                Some((*pos, modifiers.shift))
            }
            _ => None,
        })
    });
    if let Some((origin, shift)) = press {
        if ui.data(|data| data.get_temp::<Gesture>(id)).is_some_and(|previous| previous.shape != FillSelection::Rectangle) {
            app.session.end_polygon_fill_box();
        }
        let chosen = app.session.tool.polygon_fill.selection;
        let shape = if shift && chosen == FillSelection::Rectangle { FillSelection::WholeLoop } else { chosen };
        ui.data_mut(|data| data.insert_temp(id, Gesture { origin, shape, interrupted: false }));
    }

    let Some(gesture) = ui.data(|data| data.get_temp::<Gesture>(id)) else { return (false, None) };
    if !held {
        ui.data_mut(|data| data.remove::<Gesture>(id));
    }
    if gesture.shape == FillSelection::Rectangle {
        return (true, None);
    }
    if gesture.interrupted {
        return (false, None);
    }

    let local = |point: Pos2| Vec2::new(point.x - response.rect.left(), point.y - response.rect.top());
    let dragging = response.dragged_by(PointerButton::Primary);
    let released = response.drag_stopped_by(PointerButton::Primary);
    let mut preview = None;
    if response.clicked_by(PointerButton::Primary) && gesture.shape == FillSelection::WholeLoop {
        let point = local(gesture.origin);
        if let Err(error) = app.session.polygon_fill_loop(point, point, viewport, gesture.shape) {
            app.toast(error.to_string(), true);
        }
    } else if (dragging || released)
        && let Some(point) = pointer
    {
        match app.session.drag_polygon_fill_loop(local(gesture.origin), local(point), viewport, gesture.shape) {
            Ok((_, polygons)) if dragging && gesture.shape == FillSelection::PartialLoop => {
                preview = Some(LoopPreview { start: gesture.origin, end: point, polygons });
            }
            Ok(_) => {}
            Err(error) => app.toast(error.to_string(), true),
        }
    }

    if !held || released {
        app.session.end_polygon_fill_box();
    }

    (false, preview)
}

/// Draw the partial span and announce its current face count.
pub(crate) fn paint_loop_preview(ui: &Ui, rect: Rect, preview: Option<LoopPreview>) {
    let Some(preview) = preview else { return };
    let tokens = Tokens::get(ui.ctx());
    let painter = ui.painter_at(rect);
    painter.line_segment([preview.start, preview.end], Stroke::new(2.0, tokens.viewport_accent));
    let label = trf("{count} polygons", &[("count", &preview.polygons)]);
    let label_box = painter.layout_no_wrap(label.clone(), egui::TextStyle::Body.resolve(ui.style()), tokens.viewport_text);
    let label_size = label_box.size() + egui::vec2(12.0, 8.0);
    let anchor = (preview.end + egui::vec2(12.0, 12.0)).clamp(rect.min, rect.min.max(rect.max - label_size));
    let background = Rect::from_min_size(anchor, label_size);
    painter.rect_filled(background, 4.0, tokens.viewport);
    painter.galley(anchor + egui::vec2(6.0, 4.0), label_box, tokens.viewport_text);
    let notice = ui.interact(background, Id::unique("polygon_fill_preview_count"), Sense::empty());
    notice.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, label.as_str()));
    ui.ctx().accesskit_node_builder(notice.id, |node| node.set_live(egui::accesskit::Live::Polite));
}
