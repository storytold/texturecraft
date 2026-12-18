//! Polygon Fill's independent geometry, selection, and material settings.

use craft::behavior::IconId;
use craft::ui::buttons::IconButton;
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, SideLabel};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, SliderField};
use craft::ui::runtime::env::Label;
use craft::ui::sections::Section;
use egui::Ui;
use serde_json::json;
use texturecraft_engine::brush_ranges::PERCENT;
use texturecraft_engine::core::BlendMode;
use texturecraft_engine::core::{Channel, ChannelKind, LayerKind};
use texturecraft_engine::{FillHitTest, FillSelection, PolygonFillSettings, StackTarget};

use crate::TextureCraftApp;
use crate::channel_pills::{channel_pills, pill_name};
use crate::color_bar::color_bar;
use crate::i18n::{tr, trf};
use crate::layers_panel::targets_content;
use crate::material_sheet::gray_ramp;
use crate::source_slot::SourceSlot;

/// The Polygon Fill section. Its options are independent of the brush and are routed through the
/// `target: polygonFill` commands so a change here cannot silently alter brush state.
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut Ui) {
    Section::fixed(tr("Polygon fill")).show(ui, |ui, _| settings(app, ui));
}

/// The compact top-bar material editor. Detailed channel selection stays in Properties.
pub(crate) fn toolbar_controls(app: &mut TextureCraftApp, ui: &mut Ui) {
    match polygon_fill_paints_mask(app) {
        Ok(true) => {
            let value = app.session.tool.polygon_fill.mask_value;
            if let Some((value, _)) = gray_ramp(ui, tr("Fill gray"), value, 0.0..=1.0) {
                app.run("tool.material", json!({"target": "polygonFill", "maskValue": value}));
            }
        }
        Ok(false) => {
            let color = app.session.tool.values.get(&Channel::BaseColor).copied().unwrap_or(Channel::BaseColor.default_value());
            if let Some(edit) = color_bar(app, ui, tr("Fill color"), None, color, craft::color_ui::ui::ColorPopoverKind::Hanging) {
                app.run("tool.material", json!({"target": "polygonFill", "channel": Channel::BaseColor.id(), "color": edit.color, "merge": edit.merge}));
            }
        }
        Err(note) => {
            Text::new(note).shade(Shade::Muted).show(ui);
        }
    }
}

fn settings(app: &mut TextureCraftApp, ui: &mut Ui) {
    let fill = app.session.tool.polygon_fill.clone();

    let selections = [
        Entry::new(FillSelection::Rectangle, tr("Rectangle fill")).icon(IconId::new("rect_dashed")),
        Entry::new(FillSelection::WholeLoop, tr("Whole polygon loop")).icon(IconId::new("circle")),
        Entry::new(FillSelection::PartialLoop, tr("Partial polygon loop")).icon(IconId::new("line_segment")),
    ];
    let selection = Field::new(tr("Selection mode"))
        .side(SideLabel::new().info(tr("Click to fill under the pointer or drag to select a rectangle or polygon loop")))
        .show(ui, |ui, _| Segmented::new(tr("Selection mode"), Bind::given(fill.selection), &selections).show(ui).value().copied())
        .inner
        .flatten();
    if let Some(selection) = selection.filter(|selection| *selection != fill.selection) {
        let shape = match selection {
            FillSelection::Rectangle => "rectangle",
            FillSelection::WholeLoop => "wholeLoop",
            FillSelection::PartialLoop => "partialLoop",
        };
        app.run("tool.fillSelection", json!({"target": "polygonFill", "shape": shape}));
    }

    Field::new(tr("Fill mode"))
        .side(SideLabel::new().info(tr("Triangle fills single triangles, Polygon whole polygons, Mesh connected geometry, UV island the UV islands")))
        .show(ui, |ui, _| crate::toolbar::fill_modes(app, ui));

    let hit_tests = [
        Entry::new(FillHitTest::Intersection, tr("Intersection: fill polygons the rectangle touches")).icon(IconId::new("squares_subtract")),
        Entry::new(FillHitTest::ContainedCenter, tr("Contained center: fill polygons whose center is in the rectangle"))
            .icon(IconId::new("selection_foreground")),
    ];
    let hit_test = Field::new(tr("Hit-test"))
        .side(SideLabel::new().info(tr("How a rectangle selects polygons")))
        .show(ui, |ui, _| Segmented::new(tr("Hit-test"), Bind::given(fill.hit_test), &hit_tests).show(ui).value().copied())
        .inner
        .flatten();
    if let Some(hit_test) = hit_test.filter(|hit_test| *hit_test != fill.hit_test) {
        let name = match hit_test {
            FillHitTest::Intersection => "intersection",
            FillHitTest::ContainedCenter => "containedCenter",
        };
        app.run("tool.fillSelection", json!({"target": "polygonFill", "hitTest": name}));
    }

    let visible = Field::new(tr("Visible polygons only"))
        .side(SideLabel::new().info(tr("Fill only polygons the camera sees in the 3D view")))
        .show(ui, |ui, _| {
            let entries = [Entry::new(true, tr("On")), Entry::new(false, tr("Off"))];
            Segmented::new(tr("Visible polygons only"), Bind::given(fill.visible_only), &entries).show(ui).value().copied()
        })
        .inner
        .flatten();
    if let Some(visible) = visible.filter(|visible| *visible != fill.visible_only) {
        app.run("tool.fillSelection", json!({"target": "polygonFill", "visibleOnly": visible}));
    }

    let opacity = f64::from(fill.opacity * PERCENT);
    let blend_edits = Section::new(tr("Blending"))
        .initially_open(false)
        .show(ui, |ui, _| {
            let opacity = SliderField::new(tr("Opacity"), Bind::given(opacity), 0.0..=f64::from(PERCENT)).step(1.0).show(ui);
            let blend = blend_field(fill.blend, ui);
            (opacity.value().copied(), blend)
        })
        .inner;
    if let Some((Some(percent), _)) = blend_edits {
        app.run("tool.fillBlending", json!({"opacity": percent / f64::from(PERCENT)}));
    }
    if let Some((_, Some(blend))) = blend_edits {
        app.run("tool.fillBlending", json!({"mode": blend.label()}));
    }

    match polygon_fill_paints_mask(app) {
        Ok(false) => material_controls(app, ui),
        Ok(true) => mask_controls(app, ui, fill.mask_value),
        Err(note) => {
            Text::new(note).shade(Shade::Muted).show(ui);
        }
    }
}

fn blend_field(current: BlendMode, ui: &mut Ui) -> Option<BlendMode> {
    let mut picked = current;
    Field::new(tr("Blend mode")).show(ui, |ui, _| {
        egui::ComboBox::from_id_salt("polygon-fill-blend").selected_text(tr(current.label())).show_ui(ui, |ui| {
            for mode in BlendMode::all().filter(|mode| PolygonFillSettings::supports_blend(*mode)) {
                ui.selectable_value(&mut picked, mode, tr(mode.label()));
            }
        });
    });
    (picked != current).then_some(picked)
}

fn material_controls(app: &mut TextureCraftApp, ui: &mut Ui) {
    let channels = app.session.doc.project.texture_set(app.session.ts()).map(|set| set.channel_list()).unwrap_or_default();
    let names: Vec<_> = channels.iter().map(|&channel| Label::from(tr(pill_name(channel)))).collect();
    let enabled: Vec<_> = channels.iter().map(|channel| app.session.tool.polygon_fill.enabled.contains(channel)).collect();
    if let Some(pick) = channel_pills(ui, tr("Fill channels"), &names, &enabled, None, None)
        && let (Some(&channel), Some(&was_enabled)) = (channels.get(pick.index), enabled.get(pick.index))
    {
        app.run(
            "tool.material",
            json!({
                "target": "polygonFill",
                "channel": channel.id(),
                "enabled": pick.solo || !was_enabled,
                "solo": pick.solo,
            }),
        );
    }

    let enabled_channels = app.session.tool.polygon_fill.enabled.clone();
    for channel in channels.into_iter().filter(|channel| enabled_channels.contains(channel)) {
        channel_value(app, ui, channel);
    }
}

fn channel_value(app: &mut TextureCraftApp, ui: &mut Ui, channel: Channel) {
    let value = app.session.tool.values.get(&channel).copied().unwrap_or_else(|| channel.default_value());
    match channel.kind() {
        ChannelKind::Color => {
            if let Some(edit) = color_bar(app, ui, tr(channel.label()), None, value, craft::color_ui::ui::ColorPopoverKind::Hanging) {
                app.run("tool.material", json!({"target": "polygonFill", "channel": channel.id(), "color": edit.color, "merge": edit.merge}));
            }
        }
        ChannelKind::Scalar | ChannelKind::Signed => {
            if let Some((value, merge)) = gray_ramp(ui, tr(channel.label()), value[0], SourceSlot::Channel(channel).range()) {
                app.run("tool.material", json!({"target": "polygonFill", "channel": channel.id(), "value": value, "merge": merge}));
            }
        }
        ChannelKind::NormalMap => {
            Text::new(tr("Normal: polygon fill uses the flat normal")).shade(Shade::Muted).show(ui);
        }
    }
}

fn mask_controls(app: &mut TextureCraftApp, ui: &mut Ui, value: f32) {
    Section::fixed(tr("Grayscale")).show(ui, |ui, _| {
        if let Some((value, _)) = gray_ramp(ui, tr("Value"), value, 0.0..=1.0) {
            app.run("tool.material", json!({"target": "polygonFill", "maskValue": value}));
        }
        if IconButton::new(IconId::new("contrast")).label(tr("Invert")).show(ui).clicked() {
            app.run("tool.swapMaskValue", json!({"target": "polygonFill"}));
        }
    });
}

/// What Polygon Fill paints now: a mask gray, layer content, or a user-facing reason it cannot fill.
pub(crate) fn polygon_fill_paints_mask(app: &TextureCraftApp) -> Result<bool, String> {
    if app.session.quick_mask.editing {
        return Err(tr("Editing the quick mask: fills paint where painting is allowed. Press U to finish.").to_string());
    }

    let project = &app.session.doc.project;
    let Some(layer) = app.session.selected_layer().and_then(|id| project.layers.get(&id)) else {
        return Err(tr("Select a paint layer or a layer's mask to fill").to_string());
    };

    match app.session.target {
        StackTarget::Mask => Ok(true),
        StackTarget::Effect(_) => Ok(!targets_content(app)),
        StackTarget::Content => {
            let content = project.content_layer(layer.id).unwrap_or(layer);
            if matches!(content.kind, LayerKind::Paint) {
                Ok(false)
            } else {
                Err(trf("\"{layer}\" can't be filled: select a paint layer or a layer's mask", &[("layer", &layer.name)]))
            }
        }
    }
}
