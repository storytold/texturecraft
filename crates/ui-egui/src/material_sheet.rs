//! The Material section of a brush tool's Properties: the channel strip, then one card per channel that is on with the value the brush paints there

use std::sync::Arc;

use egui_phosphor::regular as ic;
use serde_json::json;
use texturecraft_engine::Tool;
use texturecraft_engine::core::{Channel, ChannelKind, Source};
use texturecraft_engine::materials::{self, MATERIALS};

use crate::TextureCraftApp;
use crate::fill_material_panel::{pill_name, source_line, take_color_pick};
use crate::i18n::tr;
use crate::picker_group::PickerGroup;
use crate::picker_tab::PickerTab;
use crate::property_sheet::PropertySheet;
use crate::resource_picker;
use crate::resource_picker_item::ResourcePickerItem;
use crate::slot_thumbnail::{SlotThumbnail, paint_empty_slot, paint_thumbnail, thumbnail};
use crate::source_slot::SourceSlot;
use crate::theme::Tokens;
use crate::tile_picture::TilePicture;

/// The channel strip (the fill layer's pills), then a card per channel that is on; the eraser only picks channels
pub(crate) fn material_section(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>) {
    let channels = app.session.doc.project.texture_set(app.session.ts()).map(|texture_set| texture_set.channel_list()).unwrap_or_default();
    let names: Vec<&str> = channels.iter().map(|channel| tr(pill_name(*channel))).collect();
    let enabled: Vec<bool> = channels.iter().map(|channel| app.session.tool.enabled.contains(channel)).collect();
    if let Some((index, solo)) = sheet.channel_pills(&names, &enabled)
        && let Some(channel) = channels.get(index)
    {
        let enable = solo || !enabled.get(index).copied().unwrap_or(false);
        app.run("tool.material", json!({"channel": channel.id(), "enabled": enable, "solo": solo}));
    }
    if app.session.tool.tool == Tool::Eraser {
        return;
    }

    let material = app.session.tool.tool == Tool::Paint && !app.session.quick_mask.editing;
    if material {
        material_slot(app, sheet);
    }
    let sources = if material {
        app.session.tool.material.as_deref().map(|id| material_sources(sheet.ui, id))
    } else {
        None
    };
    let shown: Vec<Channel> = channels.into_iter().filter(|channel| app.session.tool.enabled.contains(channel)).collect();
    for channel in shown {
        let source = sources.as_ref().and_then(|sources| sources.iter().find(|(key, _)| *key == channel).map(|(_, source)| source));
        channel_card(app, sheet, channel, source);
    }
}

/// Only Paint on content uses the pattern. Other tools can share its channel values
fn material_slot(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>) {
    let current = app.session.tool.material.as_deref().and_then(|id| MATERIALS.iter().find(|m| m.id == id));
    let ctx = sheet.ui.ctx().clone();
    let tokens = Tokens::get(&ctx);
    let picture = current.and_then(|m| app.thumbs.material(&ctx, m.id)).map(SlotThumbnail::Texture);
    let thumb = |painter: &egui::Painter, rect: egui::Rect| match &picture {
        Some(image) => paint_thumbnail(painter, rect, image, &tokens),
        None => paint_empty_slot(painter, rect, &tokens),
    };
    let label = current.map_or_else(|| tr("No material"), |m| tr(m.label));
    let slot = sheet.slot(&thumb, tr("Brush material"), label, None, current.is_some(), false);
    sheet.close_card();
    let popup = sheet.ui.make_persistent_id("brush_material_source");
    if slot.pick.clicked() {
        resource_picker::toggle(&ctx, popup);
    }
    let active = current.map(|m| m.id);
    if slot.clear {
        app.run("tool.material", json!({"material": null}));
    } else if let Some(id) = resource_picker::show(&slot.pick, popup, &mut app.thumbs, active.as_ref(), true, material_tabs)
        && Some(id) != active
    {
        app.run("tool.material", json!({"material": id}));
    }
    slot.pick.on_hover_text(tr("Choose a material to paint. Editing a channel value clears the material."));
}

fn material_tabs() -> Vec<PickerTab<&'static str>> {
    let items = MATERIALS
        .iter()
        .filter(|m| !m.smart)
        .map(|m| ResourcePickerItem {
            id: m.id,
            label: tr(m.label).to_owned(),
            caption: Some(tr(m.category)),
            picture: TilePicture::Material(m.id),
        })
        .collect();
    let groups = vec![PickerGroup { header: Some(tr("Materials")), items }];
    vec![PickerTab { icon: ic::SQUARES_FOUR, name: tr("Resources"), groups }]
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

/// One channel's card: its swatch, name and source, the ⟲ back to the channel's default, then its colour bar or gray ramp (a normal paints flat and has none)
fn channel_card(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>, channel: Channel, material_source: Option<&Source>) {
    let slot_of = SourceSlot::Channel(channel);
    let kind = channel.kind();
    let default = channel.default_value();
    let value = if kind == ChannelKind::NormalMap { default } else { app.session.tool.values.get(&channel).copied().unwrap_or(default) };

    let tokens = Tokens::get(sheet.ui.ctx());
    let uniform = Source::Uniform(value);
    let source = material_source.unwrap_or(&uniform);
    let picture = thumbnail(app, &sheet.ui.ctx().clone(), source);
    let thumb = |painter: &egui::Painter, rect: egui::Rect| paint_thumbnail(painter, rect, &picture, &tokens);
    let line = if kind == ChannelKind::NormalMap { tr("Flat").to_owned() } else { source_line(app, source) };
    let changed = value != default || matches!(source, Source::Procedural { .. });
    if sheet.slot_fixed(&thumb, slot_of.name(), &line, changed).reset {
        app.run("tool.material", json!({"channel": channel.id(), "value": default}));
    }

    match kind {
        ChannelKind::Color => {
            let pick = sheet.color_bar(slot_of.name(), value, app.picking_color, &app.session.doc.project.swatches);
            if let Some(color) = take_color_pick(app, pick) {
                app.run("tool.material", json!({"channel": channel.id(), "color": color}));
            }
        }
        ChannelKind::Scalar | ChannelKind::Signed => {
            let mut gray = value[0];
            let edit = sheet.ramp(slot_of.name(), &mut gray, slot_of.range());
            if edit.invert {
                let inverted = if kind == ChannelKind::Signed { -gray } else { 1.0 - gray };
                app.run("tool.material", json!({"channel": channel.id(), "value": inverted}));
            } else if edit.changed.is_some() {
                app.run("tool.material", json!({"channel": channel.id(), "value": gray}));
            }
        }
        ChannelKind::NormalMap => {}
    }
    sheet.close_card();
}
