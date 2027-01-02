//! The Brush section of the Tool page: six bands of brush settings and the brush presets popover.

use std::cell::{Cell, LazyCell, RefCell};
use std::ops::RangeInclusive;

use craft::behavior::overlay::{Align, Side};
use craft::behavior::{CancelReason, EditEvents, Flow, IconId};
use craft::theme::{ControlSize, TypeRole};
use craft::ui::buttons::{Button, IconButton, PopupMark, ToggleButton};
use craft::ui::choice::{Segmented, Switch};
use craft::ui::contract::overlay::{Anchor, Place};
use craft::ui::contract::{Bind, Entry, Gap, LabelKind, LeastWidth, MemoProps, Props, Remember, Show, ShowContainer, SideLabel, Sizing, Trigger};
use craft::ui::display::{Picture, PictureSize, Shade, Text};
use craft::ui::form::{Field, FieldDecimals, FieldGroup, SliderField, SliderFieldLayout};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::ThumbAspect;
use craft::ui::menu::MenuItem;
use craft::ui::patterns::presets::{PresetBrowser, PresetEvent, PresetFns, PresetListStyle, PresetRow, PresetSource, PresetState, PresetView};
use craft::ui::pickers::Select;
use craft::ui::popover::Popover;
use craft::ui::runtime::env::{Env, UnitKind, with_env};
use craft::ui::sections::{HeaderStrength, Section};
use craft::ui::style::rgba_color;
use craft::ui::text::{NumberField, TextField, UnitPlacement};
use craft::ui::value_drag::{AngleDial, AngleOrientation, DialLook, DialSize, Slider, SliderFill};
use egui::{Rangef, Rect, Stroke, StrokeKind, Ui, vec2};
use serde_json::{Value, json};
use texturecraft_engine::brush_ranges::{
    ANGLE, ANGLE_FADE, FRACTION_PERCENT, MAX_BRUSH_SIZE, PERCENT, POSITION_JITTER_PERCENT, SIZE_PERCENT, SPACING_PERCENT, STAMP_DEPTH,
};
use texturecraft_engine::paint::presets::PRESETS;
use texturecraft_engine::paint::{Alignment, BrushSettings, StampBlending};

use crate::TextureCraftApp;
use crate::brush_pictures::{BrushPicture, alignment_picture, dial_ring, picture_frame};
use crate::control_look::reset_button;
use crate::fill_pictures::backface_picture;
use crate::i18n::tr;
use crate::thumbs::{AppThumbKey, Thumbs};

/// The place key of the brush sheet's pictures, apart from the same brush's pictures elsewhere
const BRUSH_SHEET: &str = "brush-sheet";

/// The most brush rows the presets popover shows before its list scrolls: the list keeps its own scroll, as the
/// presets did in a scroll area about this many rows tall
const PRESET_ROWS: u16 = 17;

/// Width of the preset name entry, in characters, leaving room for the adjacent save button
const PRESET_NAME_CHARS: u16 = 14;

/// The alignments in `Select` order: the value, `tool.brush`'s name for it and its label
const ALIGNMENTS: [(Alignment, &str, &str); 2] = [(Alignment::Tangent, "tangent", "Tangent | Wrap"), (Alignment::Camera, "camera", "Camera")];

/// The coverage rules in `Select` order
const STAMP_BLENDINGS: [(StampBlending, &str); 3] =
    [(StampBlending::Normal, "Build coverage"), (StampBlending::Lighten, "Keep strongest"), (StampBlending::Add, "Sum coverage")];

/// The group the user's saved brushes are listed under
const MY_BRUSHES: &str = "My brushes";

/// The `tool.brush` commands the bands asked for in this pass, run once every band has been shown (the pictures borrow the app until then)
#[derive(Default)]
struct Queue(RefCell<Vec<Value>>);

impl Queue {
    /// Asks for `command`
    fn push(&self, command: Value) {
        self.0.borrow_mut().push(command);
    }
}

/// The side of the pen pressure button after Size's value, in points: small enough to leave the track its length
const PEN_BUTTON_SIDE: f32 = 18.0;

/// The height of the stamp and the Angle slider beside it, in points
const ANGLE_BLOCK_HEIGHT: f32 = 38.0;
/// Where the Angle caption stands in the block, in points
const ANGLE_CAPTION: Rangef = Rangef { min: 2.0, max: 16.0 };
/// Where the Angle track stands in the block, in points: its foot reaches into the gap above Follow Path, as it did
const ANGLE_TRACK: Rangef = Rangef { min: 17.0, max: 41.0 };

/// How far past the label column the caption and the track start, in points: where the other rows' tracks do
const CAPTION_START: f32 = 5.0;
const TRACK_START: f32 = 4.0;

/// The side of the stamp's picture and the air above it, in points
const STAMP_SIDE: f32 = 30.0;
const STAMP_TOP: f32 = 4.0;

/// The air under the Follow Path row beyond a row's own, in points
const SWITCH_LIFT: f32 = 2.0;

/// How strong the caption over a track shows, below the labels beside the other tracks
const CAPTION_OPACITY: f32 = 0.8;

/// How much nearer the jitter strip stands to what is above and below it than a row does, in points
const STRIP_PULL: f32 = 2.0;
/// How far the strip is drawn over its place in the layout, in points
const STRIP_LIFT: f32 = 0.5;

/// A brush fraction as the percent the sliders show and `tool.brush` takes
fn percent(fraction: f32) -> f64 {
    f64::from(fraction * PERCENT)
}

/// A range in the sliders' type
fn wide(range: RangeInclusive<f32>) -> RangeInclusive<f64> {
    f64::from(*range.start())..=f64::from(*range.end())
}

/// The position of `alignment` in [`ALIGNMENTS`]
fn alignment_index(alignment: Alignment) -> u8 {
    ALIGNMENTS.iter().position(|(candidate, ..)| *candidate == alignment).map_or(0, |at| at as u8)
}

/// One captioned slider and what it sends
struct SliderRow<'a> {
    label: &'static str,
    value: f64,
    range: RangeInclusive<f64>,
    step: f64,
    /// The decimals the value shows ("12.0", "60", "1.00")
    decimals: usize,
    unit: Option<UnitKind>,
    enabled: bool,
    /// Why the row is greyed, shown as its hover text while it is
    why_off: Option<&'static str>,
    /// Pen pressure on Size: the pen button in the row's trailing group, with its state
    pen: Option<bool>,
    /// The command a new value is sent as
    send: &'a dyn Fn(f64) -> Value,
}

/// Shows `row` and queues its command on every edit
fn slider(ui: &mut Ui, queue: &Queue, row: SliderRow<'_>) {
    let SliderRow { label, value, range, step, decimals, unit, enabled, why_off, pen, send } = row;
    // The trailing group runs with the body, so the last run's report stands
    let pen_edit = Cell::new(None::<bool>);
    let mut field = Field::new(tr(label)).enabled(enabled);
    if !enabled && let Some(reason) = why_off {
        field = field.disabled_reason(tr(reason));
    }
    if let Some(on) = pen {
        let pen_edit = &pen_edit;
        field = field.trailing(move |ui, _| {
            let (_, square) = ui.allocate_space(egui::Vec2::splat(PEN_BUTTON_SIDE));
            let toggled = ToggleButton::new(tr("Pen pressure"), Bind::given(on)).icon(IconId::new("pen")).icon_only().show_at(ui, square);
            pen_edit.set(toggled.value().copied());
        });
    }
    let shown = field
        .show(ui, |ui, _| {
            let mut slider = SliderField::new(tr(label), Bind::given(value), range.clone())
                .layout(SliderFieldLayout::Inline)
                .step(step)
                .typed_decimals(decimals)
                .field_decimals(FieldDecimals::Fixed(decimals));
            if let Some(unit) = unit {
                slider = slider.unit_kind(unit);
            }
            // A percent reads as the bare number ("60"), as the brush rows always did; an angle keeps its sign ("45°")
            if unit == Some(UnitKind::Percent) {
                slider = slider.unit_placement(UnitPlacement::After);
            }
            slider.show(ui)
        })
        .inner;

    if let Some(next) = shown.as_ref().and_then(|output| output.value()) {
        queue.push(send(*next));
    }
    if let Some(next) = pen_edit.get() {
        queue.push(json!({"sizePressure": next}));
    }
}

/// A 0..1 brush setting shown in percent and sent as `key` in percent
fn percent_slider(ui: &mut Ui, queue: &Queue, label: &'static str, key: &'static str, fraction: f32, range: RangeInclusive<f32>) {
    let send = |value: f64| json!({ key: value });
    slider(
        ui,
        queue,
        SliderRow {
            label,
            value: percent(fraction),
            range: wide(range),
            step: 1.0,
            decimals: 0,
            unit: Some(UnitKind::Percent),
            enabled: true,
            why_off: None,
            pen: None,
            send: &send,
        },
    );
}

/// One folding section: `reset` goes out as a `tool.brush` command when its "Restore defaults" button, enabled only while `changed`, is pressed
fn band(ui: &mut Ui, queue: &Queue, title: &'static str, open: bool, changed: bool, reset: Value, mut body: impl FnMut(&mut Ui)) {
    Section::new(tr(title))
        .strength(HeaderStrength::Sheet)
        .initially_open(open)
        .controls(|ui, _| {
            if reset_button(ui, tr("Restore defaults"), changed) {
                queue.push(reset.clone());
            }
        })
        .show(ui, |ui, _| body(ui));
}

/// The Brush section's bands; every edit is one `tool.brush` command
pub(crate) fn brush_section(app: &mut TextureCraftApp, ui: &mut Ui) {
    let image = app.session.tool.brush.alpha_image.as_ref().and_then(|name| app.session.images.get(name)).cloned();
    let brush = app.session.tool.brush.clone();
    let defaults = BrushSettings::default();
    let queue = Queue::default();
    let thumbs = &app.thumbs;

    // Each band's reset puts back only the fields it shows
    let size_fields = |settings: &BrushSettings| (settings.size, settings.size_pressure, settings.min_size, settings.spacing);
    band(
        ui,
        &queue,
        "Size",
        true,
        size_fields(&brush) != size_fields(&defaults),
        json!({
            "size": percent(defaults.size / MAX_BRUSH_SIZE), "sizePressure": defaults.size_pressure,
            "minSize": percent(defaults.min_size), "spacing": percent(defaults.spacing),
        }),
        |ui| {
            // The group's fields keep the pen button's room after their values, so the tracks end at one place
            FieldGroup::new(tr("Size")).show(ui, |ui, _| {
                let size = |value: f64| json!({"size": value});
                slider(
                    ui,
                    &queue,
                    SliderRow {
                        label: "Size",
                        value: percent(brush.size / MAX_BRUSH_SIZE),
                        range: wide(SIZE_PERCENT),
                        step: 1.0,
                        decimals: 1,
                        unit: Some(UnitKind::Percent),
                        enabled: true,
                        why_off: None,
                        pen: Some(brush.size_pressure),
                        send: &size,
                    },
                );
                let min_size = |value: f64| json!({"minSize": value});
                slider(
                    ui,
                    &queue,
                    SliderRow {
                        label: "Minimum Size (%)",
                        value: percent(brush.min_size),
                        range: wide(FRACTION_PERCENT),
                        step: 1.0,
                        decimals: 0,
                        unit: Some(UnitKind::Percent),
                        enabled: brush.size_pressure,
                        why_off: Some("Applies only while pen pressure on Size is on"),
                        pen: None,
                        send: &min_size,
                    },
                );
                percent_slider(ui, &queue, "Spacing", "spacing", brush.spacing, SPACING_PERCENT);
            });
        },
    );

    let opacity_fields = |settings: &BrushSettings| (settings.flow, settings.opacity);
    band(
        ui,
        &queue,
        "Opacity",
        true,
        opacity_fields(&brush) != opacity_fields(&defaults),
        json!({"flow": percent(defaults.flow), "opacity": percent(defaults.opacity)}),
        |ui| {
            percent_slider(ui, &queue, "Flow", "flow", brush.flow, FRACTION_PERCENT);
            percent_slider(ui, &queue, "Stroke opacity", "opacity", brush.opacity, FRACTION_PERCENT);
        },
    );

    let orientation_fields = |settings: &BrushSettings| (settings.angle, settings.follow_path);
    band(
        ui,
        &queue,
        "Orientation",
        true,
        orientation_fields(&brush) != orientation_fields(&defaults),
        json!({"angle": defaults.angle, "followPath": defaults.follow_path}),
        |ui| {
            if let Some(next) = angle_rows(ui, thumbs, BrushPicture::stamp(&brush, image.as_ref(), text_tint(ui)), brush.angle) {
                queue.push(json!({"angle": next}));
            }
            // An on/off switch, as Follow Path always was
            if let Some(next) = crate::filter_rows::toggle_row(ui, tr("Follow Path"), brush.follow_path) {
                queue.push(json!({"followPath": next}));
            }
            // The switch stands nearer the angle than the next band; the section's own row gap follows this space
            ui.add_space(SWITCH_LIFT - Env::of(ui).tokens.space.gap.row);
        },
    );

    let jitter_fields = |settings: &BrushSettings| (settings.jitter_size, settings.jitter_flow, settings.jitter_angle, settings.jitter_position);
    band(
        ui,
        &queue,
        "Jitter",
        true,
        jitter_fields(&brush) != jitter_fields(&defaults),
        json!({
            "jitterSize": percent(defaults.jitter_size), "jitterFlow": percent(defaults.jitter_flow),
            "jitterAngle": percent(defaults.jitter_angle), "jitterPosition": percent(defaults.jitter_position),
        }),
        |ui| {
            jitter_strip(ui, thumbs, BrushPicture::jitter(&brush, image.as_ref(), text_tint(ui)));
            percent_slider(ui, &queue, "Size Jitter", "jitterSize", brush.jitter_size, FRACTION_PERCENT);
            percent_slider(ui, &queue, "Flow Jitter", "jitterFlow", brush.jitter_flow, FRACTION_PERCENT);
            percent_slider(ui, &queue, "Angle Jitter", "jitterAngle", brush.jitter_angle, FRACTION_PERCENT);
            percent_slider(ui, &queue, "Position Jitter", "jitterPosition", brush.jitter_position, POSITION_JITTER_PERCENT);
        },
    );

    let projection_fields =
        |settings: &BrushSettings| (settings.alignment, settings.backface_culling, settings.angle_fade, settings.screen_space, settings.depth);
    band(
        ui,
        &queue,
        "Projection",
        true,
        projection_fields(&brush) != projection_fields(&defaults),
        json!({
            "alignment": ALIGNMENTS[usize::from(alignment_index(defaults.alignment))].1, "backfaceCulling": defaults.backface_culling,
            "angleFade": [defaults.angle_fade.0, defaults.angle_fade.1], "screenSpace": defaults.screen_space, "stampDepth": defaults.depth,
        }),
        |ui| projection_rows(ui, &queue, &brush),
    );

    let overlap = STAMP_BLENDINGS.iter().position(|(mode, _)| *mode == brush.stamp_blending).map_or(0, |at| at as u8);
    band(ui, &queue, "Stamp Overlap", false, brush.stamp_blending != defaults.stamp_blending, json!({"stampBlending": defaults.stamp_blending}), |ui| {
        let entries: Vec<Entry<u8>> = STAMP_BLENDINGS.iter().enumerate().map(|(at, entry)| Entry::new(at as u8, tr(entry.1))).collect();
        let picked = Field::new(tr("Coverage Rule"))
            .show(ui, |ui, _| Select::new(tr("Coverage Rule"), Bind::given(overlap), &entries).show(ui).value().copied())
            .inner
            .flatten();
        if let Some(mode) = picked.and_then(|at| STAMP_BLENDINGS.get(usize::from(at))) {
            queue.push(json!({"stampBlending": mode.0}));
        }
    });

    for command in queue.0.take() {
        app.run("tool.brush", command);
    }
}

/// The stamp with the dial of `angle` over it, beside the Angle slider; returns the angle an edit asks for
fn angle_rows(ui: &mut Ui, thumbs: &Thumbs, stamp: BrushPicture, angle: f32) -> Option<f64> {
    let (_, block) = ui.allocate_space(vec2(ui.available_width(), ANGLE_BLOCK_HEIGHT));
    let flow = Flow::new(block, Env::of(ui).direction.is_rtl());
    let part = |x: Rangef, y: Rangef| flow.to_physical(Rect::from_x_y_ranges(x, y).translate(block.min.to_vec2()));

    let _ = thumbs
        .picture(tr("Stamp preview"), AppThumbKey::brush(stamp, BRUSH_SHEET))
        .over(move |cx, rect| {
            picture_frame(cx, rect);
            dial_ring(cx, rect, angle);
        })
        .checker(false)
        .extent(PictureSize::Fill)
        .show_at(ui, part(Rangef::new(0.0, STAMP_SIDE), Rangef::new(STAMP_TOP, STAMP_TOP + STAMP_SIDE)));

    let after = |start: f32| Rangef::new(crate::properties_panel::TOOL_LABEL_COLUMN + start, block.width());
    ui.scope(|ui| {
        ui.multiply_opacity(CAPTION_OPACITY);
        Text::new(tr("Angle")).role(TypeRole::Caption).shade(Shade::Faint).show_at(ui, part(after(CAPTION_START), ANGLE_CAPTION));
    });
    let turned = SliderField::new(tr("Angle"), Bind::given(f64::from(angle)), wide(ANGLE))
        .layout(SliderFieldLayout::Inline)
        .step(1.0)
        .typed_decimals(0)
        .field_decimals(FieldDecimals::Fixed(0))
        .unit_kind(UnitKind::Degrees)
        .fill(SliderFill::From(0.0))
        .show_at(ui, part(after(TRACK_START), ANGLE_TRACK));
    turned.value().copied()
}

/// The strip of jittered dabs in its framed well, across the rows
fn jitter_strip(ui: &mut Ui, thumbs: &Thumbs, dabs: BrushPicture) {
    // Nearer the band and the sliders than a row stands
    ui.add_space(-STRIP_PULL);
    let tokens = Env::of(ui).tokens.clone();
    let frame_line = tokens.stroke.thin;
    let width = ui.available_width();
    let height = (width - 2.0 * frame_line) / dabs.aspect() + 2.0 * frame_line;
    let (_, strip) = ui.allocate_space(vec2(width, height));
    ui.add_space(-STRIP_PULL);
    let strip = strip.translate(vec2(0.0, -STRIP_LIFT));

    let (well, edge) = (rgba_color(tokens.color.surface.sunken), rgba_color(tokens.color.line.control_edge));
    ui.painter().rect(strip, tokens.shape.radius.sm, well, Stroke::new(frame_line, edge), StrokeKind::Inside);
    let _ = thumbs
        .picture(tr("Jitter preview"), AppThumbKey::brush(dabs, BRUSH_SHEET))
        .checker(false)
        .extent(PictureSize::Fill)
        .show_at(ui, strip.shrink(frame_line));
}

/// A cancelled preview restores its starting value unless the owner took over or removed the control.
fn fade_value<T: Copy>(events: &EditEvents<T>) -> Option<T> {
    if matches!(events.cancel_reason(), Some(CancelReason::Removed | CancelReason::HostChanged)) {
        return None;
    }

    events.landed().copied()
}

/// The fade row `label`: its dial stands between the track and the degree field, zero up and the fade growing clockwise
fn fade_row(ui: &mut Ui, label: &'static str, value: f32, enabled: bool) -> Option<f64> {
    let mut field = Field::new(tr(label)).enabled(enabled);
    if !enabled {
        field = field.disabled_reason(tr("Fades only while Backface culling is on"));
    }
    let value = f64::from(value);
    let mut edit = None;
    field.show(ui, |ui, _| {
        Row::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| {
            let track = Slider::new(Bind::given(value), wide(ANGLE_FADE)).label(tr(label)).step(1.0).short(true).sizing(Sizing::FillWidth).show(ui);
            let dial = with_env(
                ui,
                |overrides| {
                    overrides.values.set(DialSize::Small).set(DialLook::Ring);
                },
                |ui| {
                    AngleDial::new(Bind::given(value))
                        .range(wide(ANGLE_FADE))
                        .orientation(AngleOrientation::Clockwise)
                        .label(crate::i18n::trf("{name} dial", &[("name", &tr(label))]))
                        .show(ui)
                },
            );
            let number = NumberField::new(tr(label), Bind::given(Some(value)))
                .range(wide(ANGLE_FADE))
                .step(1.0)
                .whole_only(true)
                .unit_kind(UnitKind::Degrees)
                .sizing(Sizing::Content)
                .size(ControlSize::Sm)
                .show(ui);
            edit = fade_value(&track.events).or_else(|| fade_value(&dial.events)).or_else(|| fade_value(&number.edit.events).flatten());
        });
    });
    edit.filter(|next| *next != value)
}

/// Alignment, Backface culling with its Angle fade under it, Size Space and Stamp depth
fn projection_rows(ui: &mut Ui, queue: &Queue, brush: &BrushSettings) {
    let entries: Vec<Entry<u8>> = ALIGNMENTS.iter().enumerate().map(|(at, entry)| Entry::new(at as u8, tr(entry.2))).collect();
    let picked = Field::new(tr("Alignment"))
        .show(ui, |ui, _| {
            Select::new(tr("Alignment"), Bind::given(alignment_index(brush.alignment)), &entries)
                .picture(|value: &u8, cx, rect| alignment_picture(cx, rect, ALIGNMENTS[usize::from(*value).min(ALIGNMENTS.len() - 1)].0))
                .show(ui)
                .value()
                .copied()
        })
        .inner
        .flatten();
    if let Some(entry) = picked.and_then(|at| ALIGNMENTS.get(usize::from(at))) {
        queue.push(json!({"alignment": entry.1}));
    }

    let culled = brush.backface_culling;
    let mut toggled = None;
    Field::new(tr("Backface culling")).show(ui, |ui, _| {
        Row::new().gap(Gap::Tight).show(ui, |ui, cx| {
            Picture::painter(tr("Backface culling"), ThumbAspect::SQUARE, move |cx, rect| backface_picture(cx, rect, culled)).show(ui);
            // The outer caption names the group, so give the switch its own accessible name
            let switch = Switch::new(Bind::given(culled)).size(ControlSize::Sm).sizing(Sizing::Content);
            toggled = cx.labelled(ui, "culling", tr("Backface culling").into(), SideLabel::new().kind(LabelKind::Hidden), switch).value().copied();
        });
    });
    if let Some(next) = toggled {
        queue.push(json!({"backfaceCulling": next}));
    }

    // Faces only fade towards their edge while backfaces are culled
    let (from, to) = brush.angle_fade;
    let start = fade_row(ui, "Angle fade from", from, culled);
    let end = fade_row(ui, "Angle fade to", to, culled);
    if start.is_some() || end.is_some() {
        queue.push(json!({"angleFade": [start.unwrap_or(f64::from(from)), end.unwrap_or(f64::from(to))]}));
    }

    let spaces = [Entry::new(0u8, tr("Object")), Entry::new(1, tr("Viewport"))];
    let space = Field::new(tr("Size Space"))
        .show(ui, |ui, _| Segmented::new(tr("Size Space"), Bind::given(u8::from(brush.screen_space)), &spaces).show(ui).value().copied())
        .inner
        .flatten();
    if let Some(space) = space {
        queue.push(json!({"screenSpace": space == 1}));
    }

    let depth = |value: f64| json!({"stampDepth": value});
    slider(
        ui,
        queue,
        SliderRow {
            label: "Stamp depth",
            value: f64::from(brush.depth),
            range: wide(STAMP_DEPTH),
            step: 0.01,
            decimals: 2,
            unit: None,
            enabled: true,
            why_off: None,
            pen: None,
            send: &depth,
        },
    );
}

/// A row of the presets list
#[derive(Clone, Debug, PartialEq, Eq, Hash, MemoProps)]
enum PresetKey {
    /// A category of the built-in brushes, or the user's group
    Group(&'static str),
    /// A built-in brush by id
    Builtin(&'static str),
    /// A saved brush by name
    User(String),
}

/// The inputs of the presets list: the names of the user's saved brushes
#[derive(MemoProps)]
struct SavedNames(Vec<String>);

/// The built-in brushes grouped by category, then the user's brushes under their own group
fn preset_rows(names: &SavedNames, _env: &Env) -> Vec<PresetRow<PresetKey>> {
    let mut rows = Vec::new();
    let mut category = "";
    for preset in PRESETS.iter() {
        if preset.category != category {
            category = preset.category;
            rows.push(PresetRow::group(PresetKey::Group(category), tr(category), 0));
        }
        let mut row = PresetRow::item(PresetKey::Builtin(preset.id), tr(preset.label), 1);
        row.tooltip = Some(tr("Use this brush (keeps its size)").to_owned());
        rows.push(row);
    }

    // The save row belongs under this heading even before the first brush is saved
    rows.push(PresetRow::group(PresetKey::Group(MY_BRUSHES), tr(MY_BRUSHES), 0));
    for name in &names.0 {
        let mut row = PresetRow::item(PresetKey::User(name.clone()), name.clone(), 1);
        row.tooltip = Some(tr("Use this brush (with its size)").to_owned());
        rows.push(row);
    }
    rows
}

/// Whether `key` is one of the user's saved brushes: the only rows that can be renamed or deleted
fn is_user(_names: &SavedNames, key: &PresetKey) -> bool {
    matches!(key, PresetKey::User(_))
}

/// The name typed for "Save current brush", kept with the popover
#[derive(Clone, Default)]
struct BrushName(String);

/// What one run of the popover's body asked for; the commands run after the popover is shown
struct PopoverWork {
    /// The browser's events
    events: Vec<PresetEvent<PresetKey>>,
    /// The user brushes whose row menu asked to be replaced by the current brush
    replace: Vec<String>,
    /// The name typed when "Save current brush" was pressed
    save: Option<String>,
}

/// The "Brush presets" button of the Brush page header and its popover: the built-in and saved brushes, and the saving of the current one
pub(crate) fn presets_button(app: &mut TextureCraftApp, ui: &mut Ui) {
    let button = IconButton::new(IconId::new("list")).label(tr("Brush presets")).tooltip(tr("Brush presets")).popup_mark(PopupMark::Menu).show(ui);

    // Only an open popover needs names, and its sizing and drawing passes can share them
    let source = LazyCell::new(|| {
        let names = SavedNames(app.session.brush_presets.list.iter().map(|preset| preset.name.clone()).collect());
        PresetSource::new(names, PresetFns::new(preset_rows).can_rename(is_user).can_delete(is_user))
    });

    let popover = Popover::new(tr("Brush presets"), Bind::kept())
        .overlay(|overlay| overlay.place(Place::anchored(Anchor::Response, Side::Below, Align::End)).opened_by(&button.response, Trigger::Press));
    let mut shown = popover.show(ui, |ui, cx| {
        let replace = RefCell::new(Vec::<String>::new());
        let typed = cx.keep::<BrushName>();
        let mut save = None;

        // Keep the list wide enough for the save row even while it is scrolled out of view
        let events = Stack::new()
            .width(LeastWidth::Popover)
            .show(ui, |ui, _| {
                PresetBrowser::new(tr("Brush presets"), Bind::<PresetState<PresetKey>>::kept(), LazyCell::force(&source))
                    .view_lock(PresetView::List)
                    .list_style(PresetListStyle::Names)
                    .max_rows(PRESET_ROWS)
                    .row_body(|ui, key| {
                        if let PresetKey::User(name) = key
                            && MenuItem::new(tr("Replace with the current brush")).show(ui).ran
                        {
                            replace.borrow_mut().push(name.clone());
                        }
                    })
                    .after(|ui| {
                        Row::new().show(ui, |ui, _| {
                            TextField::new(tr("Brush name"), Bind::bound(&mut typed.0)).placeholder(tr("Brush name")).width_chars(PRESET_NAME_CHARS).show(ui);
                            let named = !typed.0.trim().is_empty();
                            if Button::new(tr("Save current brush")).enabled(named).show(ui).clicked() {
                                save = Some(typed.0.clone());
                            }
                        });
                    })
                    .show(ui)
                    .events
            })
            .inner
            .unwrap_or_default();

        PopoverWork { events, replace: replace.take(), save }
    });

    let saved = match shown.inner.as_ref() {
        Some(work) => run_popover_work(app, work),
        None => false,
    };
    if saved {
        // The name goes once the brush is stored
        shown.settle(|cx, _| cx.keep::<BrushName>().0.clear());
    }
}

/// Runs what the popover asked for; whether the current brush was stored under the typed name
fn run_popover_work(app: &mut TextureCraftApp, work: &PopoverWork) -> bool {
    // Select and Activate of one pick ask for the same apply once
    let mut asked: Vec<(&'static str, Value)> = Vec::new();
    let mut ask = |id: &'static str, params: Value| {
        if !asked.iter().any(|(ran, same)| *ran == id && *same == params) {
            asked.push((id, params));
        }
    };
    for event in &work.events {
        match event {
            PresetEvent::Select { key, .. } | PresetEvent::Activate { key, .. } => match key {
                PresetKey::Builtin(id) => ask("brush.preset.apply", json!({"preset": id})),
                PresetKey::User(name) => ask("brush.preset.apply", json!({"preset": name})),
                PresetKey::Group(_) => {}
            },
            // A failed rename is reported by the command; the row keeps its name
            PresetEvent::Rename { key: PresetKey::User(name), text, .. } => ask("brush.preset.rename", json!({"name": name, "to": text})),
            PresetEvent::Delete(PresetKey::User(name)) => ask("brush.preset.delete", json!({"name": name})),
            _ => {}
        }
    }
    for name in &work.replace {
        ask("brush.preset.store", json!({"name": name, "overwrite": true}));
    }
    for (id, params) in asked {
        app.run(id, params);
    }
    work.save.as_ref().is_some_and(|name| app.run("brush.preset.store", json!({"name": name})).is_some())
}

/// The sRGB text ink the brush pictures are drawn in on their well, so they read in every theme
fn text_tint(ui: &Ui) -> [u8; 3] {
    let ink = craft::ui::style::rgba_color(Env::of(ui).tokens.color.text.normal);
    [ink.r(), ink.g(), ink.b()]
}
