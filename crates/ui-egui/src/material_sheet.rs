//! The Material section of a brush tool's Properties: the channel strip, then one card per channel that is on with the value the brush paints there

use std::cell::Cell;
use std::ops::RangeInclusive;

use craft::behavior::IconId;
use craft::color_ui::ui::{ColorPopoverKind, TrackRamp};
use craft::theme::Srgba;
use craft::ui::buttons::IconButton;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, clicked};
use craft::ui::display::{Picture, Shade, Text};
use craft::ui::form::{Field, FieldDecimals, SliderField, SliderFieldLayout};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::ThumbAspect;
use craft::ui::runtime::env::Label;
use craft::ui::value_drag::TrackFace;
use egui::{CornerRadius, Shape, Ui};
use serde_json::json;
use texturecraft_engine::Tool;
use texturecraft_engine::core::{Channel, ChannelKind};

use crate::TextureCraftApp;
use crate::app_icons::RESTORE_DEFAULTS;
use crate::color_bar::{color_bar, material_color_bar};
use crate::edit_merge::merged;
use crate::fill_material_panel::shown_color;
use crate::i18n::tr;
use crate::reset_tip;
use crate::source_slot::SourceSlot;

/// The side of a channel card's reset, in points: its tooltip lines up with it
const CARD_RESET: f32 = 18.0;
/// The side of the cell it stands in, in points
const RESET_CELL: f32 = 24.0;

/// The channel strip (the tool's pills), then a card per channel that is on; the eraser only picks channels
pub(crate) fn material_section(app: &mut TextureCraftApp, ui: &mut Ui) {
    // PLAN: assumed show(app, ui, label, caption: Option<Label>) (decision 11, tools-w4); the strip has no caption here
    let enabled = crate::tool_channel_pills::show(app, ui, tr("Channels"), None);
    if app.session.tool.tool == Tool::Eraser {
        return;
    }
    for channel in enabled {
        channel_card(app, ui, channel);
    }
}

/// One channel's card: its swatch, name and source, the reset to the channel's default, then its colour bar or gray ramp (a normal paints flat and has none)
fn channel_card(app: &mut TextureCraftApp, ui: &mut Ui, channel: Channel) {
    let slot = SourceSlot::Channel(channel);
    let default = channel.default_value();
    let value = if channel.kind() == ChannelKind::NormalMap { default } else { app.session.tool.values.get(&channel).copied().unwrap_or(default) };
    let line = if channel.kind() == ChannelKind::NormalMap { tr("Flat") } else { tr("Uniform") };

    let mut reset = false;
    egui::Frame::group(ui.style()).fill(ui.visuals().extreme_bg_color).show(ui, |ui| {
        Row::new().fill_width().show(ui, |ui, _| {
            Picture::painter("", ThumbAspect::new(1, 1), |cx, rect| {
                cx.data_shapes(vec![Shape::rect_filled(rect, CornerRadius::ZERO, shown_color(value))]);
            })
            .show(ui);
            Stack::new().fill_width().show(ui, |ui, _| {
                Text::new(slot.name()).show(ui);
                Text::new(line).shade(Shade::Muted).show(ui);
            });

            // Leave space around the smaller reset button and align the tooltip with its edge
            let changed = value != default;
            let (_, cell) = ui.allocate_space(egui::Vec2::splat(RESET_CELL));
            let button = IconButton::new(RESTORE_DEFAULTS)
                .label(tr("Restore defaults"))
                .tooltip(reset_tip::on_band(changed))
                .enabled(changed)
                .show_at(ui, egui::Rect::from_center_size(cell.center(), egui::Vec2::splat(CARD_RESET)));
            reset |= clicked(&button);
        });
        channel_value_with_picker(app, ui, channel, ColorPopoverKind::Window);
    });
    if reset {
        app.run("tool.material", json!({"channel": channel.id(), "value": default}));
    }
}

/// A polygon fill channel's value, with a picker anchored to the colour bar
pub(crate) fn channel_value(app: &mut TextureCraftApp, ui: &mut Ui, channel: Channel) {
    channel_value_with_picker(app, ui, channel, ColorPopoverKind::Hanging);
}

/// The control of one channel's value: a colour bar for a colour, a gray ramp with an invert button for a scalar; a normal paints flat and has none
fn channel_value_with_picker(app: &mut TextureCraftApp, ui: &mut Ui, channel: Channel, picker_kind: ColorPopoverKind) {
    let slot = SourceSlot::Channel(channel);
    let kind = channel.kind();
    let default = channel.default_value();
    let value = app.session.tool.values.get(&channel).copied().unwrap_or(default);
    match kind {
        ChannelKind::Color => {
            let changed = if matches!(picker_kind, ColorPopoverKind::Window) {
                material_color_bar(app, ui, slot.name(), value)
            } else {
                color_bar(app, ui, slot.name(), None, value, picker_kind)
            };
            if let Some(changed) = changed {
                app.run("tool.material", json!({"channel": channel.id(), "color": changed.color, "merge": changed.merge}));
            }
        }
        ChannelKind::Scalar | ChannelKind::Signed => {
            if let Some((gray, merge)) = gray_ramp(ui, slot.name(), value[0], slot.range()) {
                app.run("tool.material", json!({"channel": channel.id(), "value": gray, "merge": merge}));
            }
        }
        ChannelKind::NormalMap => {
            Text::new(tr("Normal: painting uses the flat normal")).shade(Shade::Muted).show(ui);
        }
    }
}

/// A channel value with its name shown beside the control, for callers without a channel-card heading
pub(crate) fn labeled_channel_value(app: &mut TextureCraftApp, ui: &mut Ui, channel: Channel) {
    if channel.kind() != ChannelKind::Color {
        channel_value(app, ui, channel);
        return;
    }

    let slot = SourceSlot::Channel(channel);
    Field::new(slot.name()).show(ui, |ui, _| channel_value(app, ui, channel));
}

/// A black-to-white slider over `range` with an invert button at its end; the value an edit or the invert gives, if either happened, with whether it continues the undo step its gesture opened (the invert is a step of its own). The invert mirrors the value inside the range: `1 - v` over 0..1, `-v` over -1..1.
pub(crate) fn gray_ramp(ui: &mut Ui, label: impl Into<Label>, value: f32, range: RangeInclusive<f32>) -> Option<(f32, bool)> {
    let label: Label = label.into();
    let (low, high) = (*range.start(), *range.end());
    let edited = Cell::new(None);
    Field::new(label.clone())
        .trailing(|ui, _| {
            let invert = IconButton::new(IconId::new("contrast")).label(tr("Invert")).show(ui);
            if clicked(&invert) {
                edited.set(Some((low + high - value, false)));
            }
        })
        .show(ui, |ui, _| {
            let ramp = TrackFace::new(TrackRamp::new(vec![Srgba::rgb(0.0, 0.0, 0.0), Srgba::rgb(1.0, 1.0, 1.0)], false));
            let shown = SliderField::new(label.clone(), Bind::given(f64::from(value)), f64::from(low)..=f64::from(high))
                .layout(SliderFieldLayout::Inline)
                .step(0.01)
                .field_decimals(FieldDecimals::Fixed(2))
                .track_face(ramp)
                .show(ui);
            let events: Vec<_> = shown.events.iter().cloned().collect();
            let steps = merged(ui.ctx(), &events);
            if let Some(&(last, _)) = steps.last() {
                edited.set(Some((last as f32, steps.iter().all(|&(_, merge)| merge))));
            }
        });
    edited.get()
}
