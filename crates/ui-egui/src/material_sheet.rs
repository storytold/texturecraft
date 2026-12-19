//! The Material section of a brush tool's Properties: the channel strip, then one card per channel that is on with the value the brush paints there

use craft::ui::patterns::presets::PickerField;
use std::cell::Cell;
use std::ops::RangeInclusive;
use std::sync::Arc;
use texturecraft_engine::materials;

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
use texturecraft_engine::core::{Channel, ChannelKind, Source};

use crate::TextureCraftApp;
use crate::edit_merge::merged;
use crate::fill_material_panel::{material_tabs, shown_color, source_line};
use crate::i18n::tr;
use crate::source_slot::SourceSlot;

/// The channel strip (the tool's pills), then a card per channel that is on; the eraser only picks channels
pub(crate) fn material_section(app: &mut TextureCraftApp, ui: &mut Ui) {
    // PLAN: assumed show(app, ui, label, caption: Option<Label>) (decision 11, tools-w4); the strip has no caption here
    let enabled = crate::tool_channel_pills::show(app, ui, tr("Channels"), None);
    if app.session.tool.tool == Tool::Eraser {
        return;
    }
    let material = app.session.tool.tool == Tool::Paint && !app.session.quick_mask.editing;
    if material {
        material_slot(app, ui);
    }
    let sources = if material { app.session.tool.material.as_deref().map(|id| material_sources(ui, id)) } else { None };
    for channel in enabled {
        let source = sources.as_ref().and_then(|sources| sources.iter().find(|(key, _)| *key == channel).map(|(_, source)| source));
        channel_card(app, ui, channel, source);
    }
}

fn material_slot(app: &mut TextureCraftApp, ui: &mut Ui) {
    let current = app.session.tool.material.as_deref().and_then(materials::find).map(|m| m.id);
    let picker = crate::resource_picker::show(ui, tr("Brush material"), Bind::given(current), &material_tabs(), &app.thumbs, |picker| {
        let picker = picker
            .field(PickerField::Card)
            .placeholder(tr("No material"))
            .detail(tr("Brush material"))
            .tooltip(tr("Choose a material to paint. Editing a channel value clears the material."));
        if current.is_some() { picker.clear_part(tr("Clear")) } else { picker }
    });
    if picker.cleared {
        app.run("tool.material", json!({"material": null}));
    } else if let Some(id) = picker.picked.filter(|id| Some(*id) != current) {
        app.run("tool.material", json!({"material": id}));
    }
}

/// Built-in materials have fixed sources. Avoid rebuilding their scratch project every frame
fn material_sources(ui: &egui::Ui, id: &str) -> Arc<Vec<(Channel, Source)>> {
    let key = ui.make_persistent_id(("brush_material_sources", id));
    if let Some(sources) = ui.data(|data| data.get_temp(key)) {
        return sources;
    }
    let sources = Arc::new(materials::brush_sources(id).unwrap_or_default());
    ui.data_mut(|data| data.insert_temp(key, sources.clone()));
    sources
}

/// One channel's card: its swatch, name and source, the reset to the channel's default, then its colour bar or gray ramp (a normal paints flat and has none)
fn channel_card(app: &mut TextureCraftApp, ui: &mut Ui, channel: Channel, material_source: Option<&Source>) {
    let slot = SourceSlot::Channel(channel);
    let default = channel.default_value();
    let value = app.session.tool.values.get(&channel).copied().unwrap_or(default);
    let uniform = Source::Uniform(value);
    let source = material_source.unwrap_or(&uniform);
    let flat = channel.kind() == ChannelKind::NormalMap && matches!(source, Source::Uniform(normal) if *normal == default);
    let line = if flat { tr("Flat").to_owned() } else { source_line(app, source) };
    let changed = value != default || matches!(source, Source::Procedural { .. });
    let mut reset = false;
    Row::new().fill_width().show(ui, |ui, _| {
        if let Source::Procedural { pattern, .. } = source
            && let Some(key) = crate::tile_picture::TilePicture::Procedural(pattern.kind).thumb_key()
        {
            app.thumbs.picture("", key).show(ui);
        } else {
            Picture::painter("", ThumbAspect::new(1, 1), |cx, rect| {
                cx.data_shapes(vec![Shape::rect_filled(rect, CornerRadius::ZERO, shown_color(value))]);
            })
            .show(ui);
        }
        Stack::new().fill_width().show(ui, |ui, _| {
            Text::new(slot.name()).show(ui);
            Text::new(line.clone()).shade(Shade::Muted).show(ui);
        });
        let button = IconButton::new(IconId::new("reset")).label(tr("Restore defaults")).enabled(changed).show(ui);
        reset |= clicked(&button);
    });
    if reset {
        app.run("tool.material", json!({"channel": channel.id(), "value": default}));
    }
    channel_value(app, ui, channel);
}

/// The control of one channel's value: a colour bar for a colour, a gray ramp with an invert button for a scalar; a normal paints flat and has none
pub(crate) fn channel_value(app: &mut TextureCraftApp, ui: &mut Ui, channel: Channel) {
    let slot = SourceSlot::Channel(channel);
    let kind = channel.kind();
    let default = channel.default_value();
    let value = app.session.tool.values.get(&channel).copied().unwrap_or(default);
    match kind {
        ChannelKind::Color => {
            if let Some(changed) = crate::color_bar::color_bar(app, ui, slot.name(), None, value, ColorPopoverKind::Hanging) {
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
