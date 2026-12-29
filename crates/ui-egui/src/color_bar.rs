//! The one colour bar: a wide well showing a colour the project stores linear, with its own eyedropper beside it, which
//! opens the colour picker (beside the panel or hanging from the bar), with the project's swatches under the picker and
//! its eyedropper routed through the app's one screen pick

use craft::behavior::{CancelReason, EditEvent, GestureId, IconId, Mixed};
use craft::color_ui::ui::{
    AreaMode, ChannelRow, ChannelRule, ChannelUnit, ColorPicker, ColorPopover, ColorPopoverKind, PickedColor, ScreenPick, ScreenPickGesture, ShownSpace,
};
use craft::theme::{ColorModel, ModelValues, Srgba, builtin_models};
use craft::ui::buttons::IconButton;
use craft::ui::choice::Swatch;
use craft::ui::contract::overlay::{Dismiss, Outside};
use craft::ui::contract::{Bind, FieldLayout, Props as _, Remember as _, SaveKey, Show as _, ShowContainer as _, Sizing};
use craft::ui::form::Field;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::runtime::env::Label;
use craft::ui::runtime::overlay::CloseReason;
use craft::ui::runtime::pointer;
use egui::{Id, Ui};
use serde_json::json;
use std::hash::Hash;

use crate::TextureCraftApp;
use crate::edit_merge::merged;
use crate::i18n::tr;

/// The picker window's size, one for every bar, kept in this run and the next
const PICKER_SIZE: SaveKey = SaveKey::new("texturecraft.color_picker_size");

/// What a bar keeps for the session: whether its picker is open
#[derive(Clone, Default)]
struct BarSession {
    open: bool,
}

/// What the bar changed this pass
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColorEdit {
    /// The colour, linear
    pub color: [f32; 3],
    /// Whether it continues the undo step the bar's last change opened; `false` opens a step
    pub merge: bool,
    /// Whether the gesture ended with this change (a release, a typed code, a swatch, a pick): a host that does
    /// costly work per edit does it only then
    pub end: bool,
}

/// A change the Swatches row under the picker asks for
#[derive(Clone, Copy, Debug, PartialEq)]
enum SwatchEdit {
    /// A swatch was clicked: its colour (linear) becomes the bar's
    Apply([f32; 3]),
    /// Add swatch: keep the bar's colour (linear) as a project swatch
    Add([f32; 3]),
    /// A swatch's Remove (its context menu), by index
    Remove(usize),
    /// Clear only the project swatches.
    ClearProject,
}

/// Model coordinates from an edit, paired with the precise colour sent back to the host.
#[derive(Clone, Copy)]
struct ModelEcho {
    values: ModelValues,
    linear: [f32; 3],
}

impl ModelEcho {
    fn from_pick(picked: &PickedColor) -> Option<Self> {
        picked.model.map(|values| Self { values, linear: picked.color.to_linear_rgb() })
    }
}

/// Model coordinates that still describe this bar's current bound colour.
#[derive(Clone)]
struct ModelCache {
    linear: [f32; 3],
    entries: Vec<(ShownSpace, ModelValues)>,
}

/// What one run of the bar's body saw; the app is changed from it after the body, so a measuring run changes nothing
struct BarPass {
    /// The bar's persistent id: the owner of its eyedropper pick
    owner: Id,
    /// The picker's edits of this pass, as linear colours
    events: Vec<EditEvent<[f32; 3]>>,
    screen_pick: Option<ScreenPickGesture>,
    /// The bar's own eyedropper was pressed
    eyedropper: bool,
    space: Option<ShownSpace>,
    model: Option<&'static str>,
    model_echo: Option<ModelEcho>,
    model_reset: bool,
    swatch: Option<SwatchEdit>,
    /// The window closed while its eyedropper pick waited: the pick ends with it
    cancel_pick: bool,
}

/// The colour bar `label` over `linear` (the stored linear colour, shown encoded), with `description` as its hover
/// text: a click toggles its picker, which opens as `kind` says (`Window` beside the panel, titled `label`, with a Close
/// header and the size every bar shares; `Hanging` from the bar) and follows the stored colour while open. The eyedropper
/// beside the bar waits for a pick without opening the picker. The picker's space and model are the app's, one for every
/// picker. A press outside closes it and does nothing else (no stroke, no handle drag), except with Alt held (the
/// viewport's orbit, which keeps it open) or while its eyedropper pick waits (the press is the pick's);
/// Escape ends hex typing first, then a waiting pick, then the window, while Close closes it and ends the pick. The
/// Swatches row runs `swatch.add`, `swatch.remove` and `swatch.clear` itself.
///
/// The change this pass: the colour, linear, whether it continues the undo step the bar's last change opened and
/// whether the gesture ended. A swatch click and a completed eyedropper pick are steps of their own
pub(crate) fn color_bar(
    app: &mut TextureCraftApp,
    ui: &mut Ui,
    label: &str,
    description: Option<&str>,
    linear: [f32; 3],
    kind: ColorPopoverKind,
) -> Option<ColorEdit> {
    let shown = Srgba::from_linear_rgb(linear);
    let label = Label::from(label.to_owned());
    let description = description.map(|text| Label::from(text.to_owned()));
    let swatches = app.session.doc.project.swatches.clone();
    let (armed, busy) = (app.screen_pick.armed(), app.screen_pick.busy());
    let space = app.picker_space;
    let mut picker_model = app.picker_model.unwrap_or("hsb");
    let mut picker_mode = app.picker_area_mode;
    if picker_mode.model().id() != picker_model {
        picker_mode = default_area_mode(picker_model);
    }
    let mut display_units = app.picker_display_units;
    let mut fixed_tracks = app.picker_fixed_tracks;
    let models = builtin_models();
    let ctx = ui.ctx().clone();
    // Labels can repeat in one panel, so salt each bar from its call position as well.
    let color_bar_id = ui.auto_id_with(("texturecraft.color_bar", label.as_str()));

    let body = Stack::new().fill_width().show(ui, |ui, cx| {
        let line = Row::new()
            .fill_width()
            .show(ui, |ui, _| {
                let mut well = Swatch::new(label.clone(), shown).id_salt(("color_bar", color_bar_id)).sizing(Sizing::FillWidth);
                if let Some(description) = &description {
                    well = well.tooltip(description.clone());
                }
                let bar = well.show(ui);
                let waiting = armed == Some(ScreenPick::key(bar.response.id));
                let pick = tr("Pick color");
                let dropper = IconButton::new(IconId::new("eyedropper")).label(pick).tooltip(pick).selected(waiting).show(ui);
                (bar, waiting, dropper.clicked())
            })
            .inner;
        let (bar, waiting, eyedropper) = line?;
        let owner = bar.response.id;
        let session = cx.keep::<BarSession>();
        if bar.clicked {
            session.open = !session.open;
        }
        let was_open = session.open;
        let mut swatch = None;
        let mut channel_events = Vec::new();
        let mut row_values = None;
        let model_for_picker = picker_model;
        let mode_for_picker = picker_mode;
        let fixed_for_picker = fixed_tracks;
        let out = ColorPopover::new(label.clone(), Bind::given(PickedColor::rgb(shown)))
            .anchor(&bar.response, Bind::bound(&mut session.open))
            .kind(kind)
            // The bar decides on an outside press itself: it asks, so the press that closes it reaches no canvas tool
            // or handle while navigation (an Alt orbit) still takes it; while its eyedropper pick waits it keeps, so
            // the press on the model is the pick's
            .dismiss(Dismiss::new().outside(if waiting { Outside::Keep } else { Outside::Ask }))
            .remember(PICKER_SIZE)
            .picker(|picker| {
                picker_setup(space, Some(model_for_picker))(picker)
                    .models(std::iter::empty::<&'static dyn ColorModel>())
                    .mode(Bind::given(mode_for_picker))
                    .dynamic_tracks(!fixed_for_picker)
                    .eyedropper(true)
                    .eyedropper_busy(busy)
            })
            .below(|ui| {
                picker_host_controls(
                    ui,
                    owner,
                    linear,
                    space,
                    &models,
                    &mut picker_model,
                    &mut picker_mode,
                    &mut display_units,
                    &mut fixed_tracks,
                    &ctx,
                    &mut channel_events,
                    &mut row_values,
                );
                if let Some(edit) = swatch_row(ui, &swatches, linear, space) {
                    swatch = Some(edit);
                }
            })
            .show(ui);

        // The pass's own modifiers, so a second pass of the frame reads what the first did
        let alt = pointer::mods(&ctx).alt;
        if out.pressed_outside && !alt && !waiting {
            session.open = false;
        }
        // Escape while the pick waits ends the pick and keeps the window; the next one closes it. Close ends both
        let closed = was_open && !session.open;
        let cancel_pick = closed && waiting;
        if cancel_pick && out.closed == Some(CloseReason::Escape) {
            session.open = true;
        }
        let mut events = Vec::new();
        let mut output_values = None;
        let mut model_reset = false;
        for picked in out.events {
            let value = match &picked {
                EditEvent::Update { value, .. } | EditEvent::Commit { after: value, .. } | EditEvent::Set { after: value, .. } => Some(value),
                EditEvent::Cancel { before: Some(Mixed::Same(value)), .. } => Some(value),
                _ => None,
            };
            if let Some(value) = value {
                model_reset = value.model.is_none();
                output_values = ModelEcho::from_pick(value).filter(|echo| echo.values.model == picker_model);
            }
            events.push(picked.map(|picked| picked.color.to_linear_rgb()));
        }
        events.extend(channel_events);
        Some(BarPass {
            owner,
            events,
            screen_pick: out.screen_pick,
            eyedropper,
            space: out.space,
            model: Some(picker_model),
            model_echo: row_values.or(output_values),
            model_reset: row_values.is_none() && model_reset,
            swatch,
            cancel_pick,
        })
    });
    let pass = body.inner.flatten()?;

    if let Some(space) = pass.space {
        app.picker_space = space;
    }
    app.picker_model = pass.model;
    app.picker_area_mode = picker_mode;
    app.picker_display_units = display_units;
    app.picker_fixed_tracks = fixed_tracks;
    if pass.cancel_pick {
        app.screen_pick.cancel();
    }
    if pass.eyedropper {
        // A second press while the pick waits ends it (`ScreenPick::arm`)
        app.screen_pick.arm(pass.owner);
    }
    let mut sampled = None;
    match pass.screen_pick {
        // A second click while the pick waits ends it (`ScreenPick::arm`)
        Some(ScreenPickGesture::Clicked) => app.screen_pick.arm(pass.owner),
        // A held drag's per-pass samples are not edits: the release's colour is the one step
        Some(gesture @ ScreenPickGesture::Released { .. }) => sampled = app.screen_pick.hold(&ctx, pass.owner, gesture),
        Some(gesture) => {
            let _ = app.screen_pick.hold(&ctx, pass.owner, gesture);
        }
        None => {}
    }
    let mut applied = None;
    match pass.swatch {
        Some(SwatchEdit::Apply(color)) => applied = Some(color),
        Some(SwatchEdit::Add(color)) => {
            app.run("swatch.add", json!({"color": color}));
        }
        Some(SwatchEdit::Remove(index)) => {
            app.run("swatch.remove", json!({"index": index}));
        }
        Some(SwatchEdit::ClearProject) => {
            app.run("swatch.clear", json!({}));
        }
        None => {}
    }

    let committed = pass.events.iter().any(|event| matches!(event, EditEvent::Commit { .. } | EditEvent::Set { .. }));
    let cancelled = pass.events.iter().any(|event| matches!(event, EditEvent::Cancel { .. }));
    // A cancel back to the stored colour has nothing to undo
    let result = one_step(&merged(&ctx, &pass.events)).filter(|(color, _)| *color != linear || committed).map(|(color, merge)| ColorEdit {
        color,
        merge,
        end: committed || cancelled,
    });
    let own_step = take_picked(app, pass.owner).or(sampled.map(Srgba::to_linear_rgb)).or(applied);
    let settled = result.map_or(linear, |edit| edit.color);
    let cache_key = pass.owner.with("picker_model_values");
    ctx.data_mut(|data| {
        if own_step.is_some() || pass.model_reset {
            data.remove::<ModelCache>(cache_key);
            return;
        }

        let current = data.get_temp::<ModelCache>(cache_key).filter(|cache| cache.linear == linear && cache.linear == settled);
        if let Some(echo) = pass.model_echo.filter(|echo| echo.linear == settled) {
            let mut cache = current.unwrap_or_else(|| ModelCache { linear: settled, entries: Vec::new() });
            cache.entries.retain(|(shown, values)| *shown != space || values.model != echo.values.model);
            cache.entries.push((space, echo.values));
            data.insert_temp(cache_key, cache);
        } else if current.is_none() {
            data.remove::<ModelCache>(cache_key);
        }
    });
    own_step.map(|color| ColorEdit { color, merge: false, end: true }).or(result)
}

#[allow(clippy::too_many_arguments)]
fn picker_host_controls(
    ui: &mut Ui,
    owner: Id,
    linear: [f32; 3],
    space: ShownSpace,
    models: &[&'static dyn ColorModel],
    selected_model: &mut &'static str,
    mode: &mut AreaMode,
    display_units: &mut bool,
    fixed_tracks: &mut bool,
    ctx: &egui::Context,
    events: &mut Vec<EditEvent<[f32; 3]>>,
    row_values: &mut Option<ModelEcho>,
) {
    // Keep generated controls scoped to both the owning bar and this invocation.
    let controls_id = ui.next_auto_id();
    ui.push_id((owner, controls_id), |ui| {
        picker_host_controls_scoped(ui, owner, linear, space, models, selected_model, mode, display_units, fixed_tracks, ctx, events, row_values);
    });
}

#[allow(clippy::too_many_arguments)]
fn picker_host_controls_scoped(
    ui: &mut Ui,
    owner: Id,
    linear: [f32; 3],
    space: ShownSpace,
    models: &[&'static dyn ColorModel],
    selected_model: &mut &'static str,
    mode: &mut AreaMode,
    display_units: &mut bool,
    fixed_tracks: &mut bool,
    ctx: &egui::Context,
    events: &mut Vec<EditEvent<[f32; 3]>>,
    row_values: &mut Option<ModelEcho>,
) {
    let previous_model = *selected_model;
    let selected = models.iter().copied().find(|model| model.id() == *selected_model).unwrap_or(models[0]);
    ui.horizontal(|ui| {
        let label = ui.label(tr("Model"));
        egui::ComboBox::from_id_salt(owner.with("picker_model"))
            .selected_text(selected.name())
            .show_ui(ui, |ui| {
                for model in models {
                    ui.selectable_value(selected_model, model.id(), model.name());
                }
            })
            .response
            .labelled_by(label.id);
    });
    if *selected_model != previous_model || mode.model().id() != *selected_model {
        *mode = default_area_mode(selected_model);
    }
    let selected = models.iter().copied().find(|model| model.id() == *selected_model).unwrap_or(models[0]);
    let available_modes: Vec<_> = AreaMode::ALL.into_iter().filter(|candidate| candidate.model().id() == *selected_model).collect();
    ui.horizontal(|ui| {
        let label = ui.label(tr("Field shows"));
        egui::ComboBox::from_id_salt(owner.with("picker_area_mode"))
            .selected_text(mode.name())
            .show_ui(ui, |ui| {
                for candidate in available_modes {
                    ui.selectable_value(mode, candidate, candidate.name());
                }
            })
            .response
            .labelled_by(label.id);
    });
    ui.horizontal(|ui| {
        if matches!(selected.id(), "rgb" | "hsb") {
            ui.checkbox(display_units, tr("Display units"));
            ui.checkbox(fixed_tracks, tr("Fixed slider backgrounds"));
        }
    });
    ui.separator();
    ui.label(tr("Channels"));

    // A different linear colour can have the same hex code but a very different hue.
    let cache_key = owner.with("picker_model_values");
    let memo = ctx
        .data(|data| data.get_temp::<ModelCache>(cache_key))
        .filter(|cache| cache.linear == linear)
        .and_then(|cache| cache.entries.into_iter().find(|(shown, values)| *shown == space && values.model == selected.id()));
    let values = memo.map_or_else(|| selected.from_srgb(color_in_space(Srgba::from_linear_rgb(linear), space)), |(_, values)| values);
    let mut current = ModelEcho { values, linear };
    let mut next_units = *display_units;
    for (index, channel) in selected.channels().iter().enumerate() {
        let scale = channel_scale(selected.id(), index, *display_units);
        let mut rule = ChannelRule::in_model(selected, channel);
        if scale != 1.0 {
            rule.range = f64::from(channel.min) / scale..=f64::from(channel.max) / scale;
            rule.step = f64::from(channel.step) / scale;
            rule.decimals = 2;
            rule.typed_decimals = None;
            rule.round_trip_f32 = false;
            rule.track_range = None;
        }
        let unit = if *display_units { ChannelUnit::of(channel.unit) } else { ChannelUnit::None };
        let track_values = fixed_track_values(selected, current.values, index, *fixed_tracks);
        let row = ChannelRow::new(channel.name, Bind::given(f64::from(current.values.values[index]) / scale), rule)
            .short(channel.label)
            .unit(unit)
            .track(selected.track(index, &track_values));
        let output = if matches!(selected.id(), "rgb" | "hsb") {
            let output = row.show_with_units(ui);
            if output.units_double_clicked {
                next_units = !*display_units;
            }
            output.edit
        } else {
            row.show(ui)
        };
        let Some(output) = output else { continue };
        let gesture_key = owner.with(("picker_channel_origin", selected.id(), matches!(space, ShownSpace::Linear), index));
        let mut origin = ctx.data(|data| data.get_temp::<(GestureId, ModelEcho)>(gesture_key));
        for event in output.events {
            let start = origin.filter(|(id, _)| Some(*id) == event.id()).map(|(_, echo)| echo);
            let mut picked = event.map(|value| {
                let mut values = current.values;
                values.values[index] = (value * scale) as f32;
                model_channel_edit(selected, space, current, start, values)
            });

            match &mut picked {
                EditEvent::Begin { id, before, .. } => origin = before.same().map(|echo| (*id, *echo)),
                EditEvent::Commit { before, .. } => {
                    if let Some(echo) = start {
                        *before = Mixed::Same(echo);
                        origin = None;
                    }
                }
                EditEvent::Cancel { before, .. } => {
                    if let Some(echo) = start {
                        if before.is_some() {
                            *before = Some(Mixed::Same(echo));
                        }
                        origin = None;
                    }
                }
                _ => {}
            }

            let echo = match &picked {
                EditEvent::Update { value, .. } | EditEvent::Commit { after: value, .. } | EditEvent::Set { after: value, .. } => Some(*value),
                EditEvent::Cancel { reason, before, .. } if !matches!(reason, CancelReason::Removed | CancelReason::HostChanged) => {
                    before.as_ref().and_then(Mixed::same).copied()
                }
                _ => None,
            };
            let latent = matches!(&picked, EditEvent::Set { after, .. } if after.linear == current.linear);
            if let Some(echo) = echo {
                current = echo;
                *row_values = Some(echo);
            }
            if !latent {
                events.push(picked.map(|echo| echo.linear));
            }
        }
        ctx.data_mut(|data| {
            if let Some(origin) = origin {
                data.insert_temp(gesture_key, origin);
            } else {
                data.remove::<(GestureId, ModelEcho)>(gesture_key);
            }
        });
    }
    *display_units = next_units;
}

fn default_area_mode(model: &str) -> AreaMode {
    match model {
        "rgb" => AreaMode::Red,
        "lab" => AreaMode::LabL,
        "oklch" => AreaMode::OklchL,
        _ => AreaMode::Hue,
    }
}

fn channel_scale(model: &str, channel: usize, display_units: bool) -> f64 {
    if display_units {
        return 1.0;
    }
    match (model, channel) {
        ("rgb", _) => 255.0,
        ("hsb", 0) => 360.0,
        ("hsb", _) => 100.0,
        _ => 1.0,
    }
}

fn fixed_track_values(model: &dyn ColorModel, current: ModelValues, channel: usize, fixed: bool) -> ModelValues {
    if !fixed {
        return current;
    }
    match (model.id(), channel) {
        ("rgb", _) => ModelValues::new("rgb", &[0.0, 0.0, 0.0]),
        ("hsb", 0 | 2) => ModelValues::new("hsb", &[0.0, 100.0, 100.0]),
        ("hsb", 1) => ModelValues::new("hsb", &[0.0, 0.0, 100.0]),
        _ => current,
    }
}

/// The encoded bound colour in the coordinate space shown by the picker rows.
fn color_in_space(encoded: Srgba, space: ShownSpace) -> Srgba {
    match space {
        ShownSpace::Linear => Srgba::from_rgb_array(encoded.to_linear_rgb()),
        _ => encoded,
    }
}

/// The model colour returned to the host, encoded for the bound picker value.
fn color_from_model(model: &dyn ColorModel, values: ModelValues, space: ShownSpace) -> Srgba {
    let shown = model.to_srgb(&values.values);
    match space {
        ShownSpace::Linear => Srgba::from_linear_rgb(shown.to_rgb_array()),
        _ => shown,
    }
}

/// Keep exact linear RGB when a model edit describes the current or starting color.
fn model_channel_edit(model: &dyn ColorModel, space: ShownSpace, current: ModelEcho, start: Option<ModelEcho>, values: ModelValues) -> ModelEcho {
    let rgb = model.to_srgb(&values.values).to_rgb_array();
    let exact = [Some(current), start].into_iter().flatten().find(|echo| model.to_srgb(&echo.values.values).to_rgb_array() == rgb);
    let linear = exact.map_or_else(|| color_from_model(model, values, space).to_linear_rgb(), |echo| echo.linear);
    ModelEcho { values, linear }
}

/// The picker's setup for the app's shown `space` and `model`, which every picker shares; the host writes back the
/// space and model a picker reports (`ColorPopoverOutput::space`, `::model`)
pub(crate) fn picker_setup(space: ShownSpace, model: Option<&'static str>) -> impl for<'b> Fn(ColorPicker<'b>) -> ColorPicker<'b> {
    move |picker| picker.space(Bind::given(space)).shown_model(Bind::given(model))
}

/// The colour `owner`'s eyedropper pick completed with, linear, once; `owner` is the bar's persistent id, the key its
/// pick was armed with
pub(crate) fn take_picked(app: &mut TextureCraftApp, owner: impl Hash) -> Option<[f32; 3]> {
    app.screen_pick.take(owner).map(Srgba::to_linear_rgb)
}

/// One pass's merged steps as one change: the last value, continuing the open step only when every step did. A pass
/// that opens a step and moves on within it is one new step holding its last value
fn one_step(steps: &[([f32; 3], bool)]) -> Option<([f32; 3], bool)> {
    let (last, _) = steps.last()?;
    Some((*last, steps.iter().all(|(_, merge)| *merge)))
}

/// A swatch's name: its colour's hex code as the picker shows it in `space`
fn swatch_name(color: [f32; 3], space: ShownSpace) -> String {
    let shown = match space {
        ShownSpace::Linear => Srgba::from_rgb_array(color),
        _ => Srgba::from_linear_rgb(color),
    };
    // `to_hex` is already `#rrggbb`, in lowercase; a swatch reads its code in capitals
    shown.to_rgba().to_hex().to_uppercase()
}

/// The Swatches row: the project's `swatches` (linear) as wells, wrapping, then Add swatch, which keeps `current`. The
/// change a click, Add swatch or a swatch's Remove asks for
fn swatch_row(ui: &mut Ui, swatches: &[[f32; 3]], current: [f32; 3], space: ShownSpace) -> Option<SwatchEdit> {
    let mut edit = None;
    Field::new(tr("Swatches")).layout(FieldLayout::Above).show(ui, |ui, _| {
        Row::new().wrap(true).show(ui, |ui, _| {
            for (index, &color) in swatches.iter().enumerate() {
                let encoded = Srgba::from_linear_rgb(color);
                // The colour is in the id, so a swatch that moves or changes is another swatch and its open menu closes:
                // a Remove reaches only the index that still holds the colour its menu was opened on
                let well = Swatch::new(swatch_name(color, space), encoded).id_salt(("swatch", index, color.map(f32::to_bits))).show(ui);
                if well.clicked {
                    edit = Some(SwatchEdit::Apply(color));
                }
                let removed =
                    Menu::context(tr("Swatch menu"), &well.response).show(ui, |ui, _| MenuItem::new(tr("Remove swatch")).show(ui).ran).inner.unwrap_or(false);
                if removed {
                    edit = Some(SwatchEdit::Remove(index));
                }
            }
            if IconButton::new(IconId::new("plus")).label(tr("Add swatch")).tooltip(tr("Add swatch")).show(ui).clicked() {
                edit = Some(SwatchEdit::Add(current));
            }
            let clear = tr("Clear project swatches");
            if IconButton::new(IconId::new("trash")).label(clear).tooltip(clear).enabled(!swatches.is_empty()).show(ui).clicked() {
                edit = Some(SwatchEdit::ClearProject);
            }
        });
    });
    edit
}

#[cfg(test)]
mod picker_host_tests {
    use super::*;
    use craft::theme::{HsbModel, RgbModel};

    fn close_encoded_color(left: Srgba, right: Srgba) -> bool {
        left.to_rgb_array().into_iter().zip(right.to_rgb_array()).all(|(left, right)| (left - right).abs() < 1e-6)
    }

    #[test]
    fn normalized_rgb_and_hsb_values_round_trip_through_display_units() {
        for (model, scales) in [(&RgbModel as &dyn ColorModel, [255.0, 255.0, 255.0]), (&HsbModel as &dyn ColorModel, [360.0, 100.0, 100.0])] {
            for (index, scale) in scales.into_iter().enumerate() {
                assert_eq!(channel_scale(model.id(), index, false), scale);
                assert_eq!(channel_scale(model.id(), index, true), 1.0);
                let normalized = 0.5_f64;
                let shown = normalized * scale;
                assert!((shown / channel_scale(model.id(), index, false) - normalized).abs() < f64::EPSILON);
            }
        }
    }

    #[test]
    fn fixed_rgb_and_hsb_tracks_use_stable_reference_values() {
        let rgb = &RgbModel as &dyn ColorModel;
        let hsb = &HsbModel as &dyn ColorModel;
        for current in [rgb.from_srgb(Srgba::BLACK), rgb.from_srgb(Srgba::WHITE)] {
            for channel in 0..3 {
                assert_eq!(fixed_track_values(rgb, current, channel, true), ModelValues::new("rgb", &[0.0, 0.0, 0.0]));
            }
        }
        let current = hsb.from_srgb(Srgba::BLACK);
        assert_eq!(fixed_track_values(hsb, current, 0, true), ModelValues::new("hsb", &[0.0, 100.0, 100.0]));
        assert_eq!(fixed_track_values(hsb, current, 1, true), ModelValues::new("hsb", &[0.0, 0.0, 100.0]));
        assert_eq!(fixed_track_values(hsb, current, 2, true), ModelValues::new("hsb", &[0.0, 100.0, 100.0]));
        assert_eq!(fixed_track_values(hsb, current, 2, false), current);
    }

    #[test]
    fn returning_a_model_gesture_to_its_gray_origin_restores_exact_linear_rgb() {
        let model = &HsbModel as &dyn ColorModel;
        let space = ShownSpace::default();
        let gray = [0.25; 3];
        let values = model.from_srgb(color_in_space(Srgba::from_linear_rgb(gray), space));
        let start = ModelEcho { values, linear: gray };
        let mut saturated = values;
        saturated.values[1] = 20.0;
        let preview = model_channel_edit(model, space, start, Some(start), saturated);
        assert_ne!(preview.linear, gray);

        let mut restored = values;
        restored.values[0] = 30.0;
        let end = model_channel_edit(model, space, preview, Some(start), restored);
        assert_eq!(end.linear, gray);
        assert_eq!(end.values, restored, "the new latent hue survives returning to gray");
    }

    #[test]
    fn linear_channel_rows_round_trip_the_encoded_picker_color() {
        let model = &RgbModel as &dyn ColorModel;
        let stored = Srgba::from_linear_rgb([0.18, 0.5, 0.82]);
        let values = model.from_srgb(color_in_space(stored, ShownSpace::Linear));

        assert!(close_encoded_color(color_from_model(model, values, ShownSpace::Linear), stored));
    }

    #[test]
    fn linear_channel_edits_encode_their_values_for_the_bound_picker() {
        let model = &RgbModel as &dyn ColorModel;
        let linear = [0.12_f32, 0.48, 0.9];
        let values = ModelValues::new("rgb", &linear.map(|value| value * 255.0));

        assert!(close_encoded_color(color_from_model(model, values, ShownSpace::Linear), Srgba::from_linear_rgb(linear)));
    }
}
