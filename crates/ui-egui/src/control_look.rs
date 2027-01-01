//! The looks TextureCraft's panels pick from the shared components, as they were before the move onto them: plain values,
//! quiet check boxes, headings, settings groups with their insets and rules, and reset buttons; other apps keep the defaults

use craft::theme::{Srgba, TextSize};
use craft::ui::buttons::{ActiveLook, IconButton, IconButtonShape};
use craft::ui::choice::ChoiceLook;
use craft::ui::contract::{CaptionInk, InspectorLabelColumn, Props as _, Show as _, ShowContainer as _, TooltipSpec};
use craft::ui::controls::disclosure::DisclosureLook;
use craft::ui::form::{SliderValueRoom, StackedSliderLook};
use craft::ui::runtime::env::{Env, with_env};
use craft::ui::sections::{HeaderStrength, Section};
use craft::ui::style::GlyphRole;
use craft::ui::text::{InlineInk, NumberLook};
use craft::ui::value_drag::KnobLook;
use egui::{Color32, Stroke, Ui, UiBuilder, vec2};

use crate::app_icons::RESTORE_DEFAULTS;
use crate::reset_tip;

/// How strong a reset button shows while there is nothing to reset, beside any other disabled button
const IDLE_RESET_OPACITY: f32 = 0.43;

/// How far the rows of a settings group stand in from its heading, in points
const GROUP_INSET: f32 = 12.0;
/// How far the rows of a settings group that folds stand in from its chevron, past the guide line, in points
const FOLDING_INSET: f32 = 17.0;
/// Where the guide line beside the rows of a group that folds stands, from its chevron's edge, in points
const GUIDE_LINE_OFFSET: f32 = 8.0;
/// Room between the heading of a group that folds and its first row, in points
const FOLDING_GAP: f32 = 3.0;
/// Room over the heading of a group that folds, past the gap between any two rows, in points
const FOLDING_ROOM: f32 = 1.0;
/// How far a slider's knob reaches past the rows at the end of its track, in points
const KNOB_REACH: f32 = 1.0;
/// How much closer to its heading a page's or group's first row stands than one row to the next, in points
const HEADING_LIFT: f32 = 1.5;
/// The air beside the glyph of a reset button in its own square, in points
const RESET_AIR: f32 = 5.0;

/// `body` in the Properties panel's look: plain values ("45°"), chevrons, tinted buttons, captions in the normal ink
pub(crate) fn properties_look<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(NumberLook::PlainStrong).set(DisclosureLook::Chevron).set(ActiveLook::Tint).set(InlineInk::Normal).set(CaptionInk::Normal);
        },
        body,
    )
}

/// `body` with small outlined check boxes that never fill with the accent; a switch in it would lose its accent too
pub(crate) fn ticks<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(ChoiceLook::Outline);
        },
        body,
    )
}

/// `body` with check boxes that keep an edge at rest, for a box to find among the plain ones of a [`plain_panel`]
pub(crate) fn edged_ticks<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(ChoiceLook::ButtonEdged);
        },
        body,
    )
}

/// `body` in a settings panel's look: flush values, ring knobs, quiet check boxes, chevrons, a step larger text
pub(crate) fn plain_panel<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.text_size = Some(TextSize::Medium);
            overrides
                .values
                .set(NumberLook::PlainFlush)
                .set(KnobLook::SmallRing)
                .set(StackedSliderLook::Close)
                .set(ChoiceLook::Button)
                .set(DisclosureLook::Chevron)
                .set(ActiveLook::Tint)
                .set(CaptionInk::Normal);
        },
        body,
    )
}

/// `body` with a label column at least `least` points wide: its sliders start together and stay short for a fine drag
pub(crate) fn label_column<R>(ui: &mut Ui, least: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(InspectorLabelColumn::at_least(least));
        },
        body,
    )
}

/// `body` with `room` points kept at the end of every slider's row for its value, so the tracks end together
pub(crate) fn value_room<R>(ui: &mut Ui, room: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(SliderValueRoom::points(room));
        },
        body,
    )
}

/// `body` with the accent kept to a tint under its switched-on buttons, and the numbers on its rows in the rows' ink
pub(crate) fn quiet_accent<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(ActiveLook::Tint).set(InlineInk::Normal);
        },
        body,
    )
}

/// `body` set in `start` points from the reading start and `end` points from the other edge
pub(crate) fn set_in<R>(ui: &mut Ui, start: f32, end: f32, body: impl FnOnce(&mut Ui) -> R) -> R {
    let mut room = ui.available_rect_before_wrap();
    let (left, right) = if Env::of(ui).direction.is_rtl() { (end, start) } else { (start, end) };
    room.min.x += left;
    room.max.x = (room.max.x - right).max(room.min.x);
    ui.scope_builder(UiBuilder::new().max_rect(room), body).inner
}

/// `rows` under the heading of their page or group, a little closer to it than to each other
pub(crate) fn under_heading(ui: &mut Ui, rows: impl FnOnce(&mut Ui)) {
    ui.add_space(-HEADING_LIFT);
    whole_knobs(ui);
    rows(ui);
}

/// Lets the knobs of the sliders in `ui` show whole at the ends of their tracks
fn whole_knobs(ui: &mut Ui) {
    ui.set_clip_rect(ui.clip_rect().expand2(vec2(KNOB_REACH, 0.0)));
}

/// A hairline across `ui` between two sections
pub(crate) fn section_rule(ui: &mut Ui) {
    let env = Env::of(ui);
    let line = divider_line(&env);
    let room = ui.available_rect_before_wrap();
    ui.painter().hline(room.x_range(), room.top() + line.width / 2.0, line);
    ui.add_space(line.width);
}

/// The hairline that parts sections and runs beside a folding group's rows
fn divider_line(env: &Env) -> Stroke {
    Stroke::new(env.tokens.stroke.thin, Color32::from(Srgba::from(env.tokens.color.line.divider)))
}

/// A group of settings under the plain heading of `section`, its `rows` set in under it
pub(crate) fn settings_group(ui: &mut Ui, section: Section<'_>, mut rows: impl FnMut(&mut Ui)) {
    let _ = section.strength(HeaderStrength::Plain).show(ui, |ui, _| {
        under_heading(ui, |ui| set_in(ui, GROUP_INSET, 0.0, &mut rows));
    });
    // The next heading follows closer by the same lift
    ui.add_space(-HEADING_LIFT);
}

/// A [`settings_group`] that folds by the chevron of its heading, with a guide line down the side of its `rows`
pub(crate) fn folding_group(ui: &mut Ui, section: Section<'_>, mut rows: impl FnMut(&mut Ui)) {
    ui.add_space(FOLDING_ROOM);
    let _ = section.strength(HeaderStrength::Plain).show(ui, |ui, _| {
        ui.add_space(FOLDING_GAP);
        whole_knobs(ui);
        let (room, env) = (ui.available_rect_before_wrap(), Env::of(ui));
        let x = if env.direction.is_rtl() { room.right() - GUIDE_LINE_OFFSET } else { room.left() + GUIDE_LINE_OFFSET };
        let line = divider_line(&env);
        set_in(ui, FOLDING_INSET, 0.0, &mut rows);
        ui.painter().vline(x, room.top()..=ui.min_rect().bottom(), line);
    });
}

/// A band's reset leaves room for the values below it by showing its tooltip above the band.
pub(crate) fn reset_button(ui: &mut Ui, label: &'static str, changed: bool) -> bool {
    reset_button_with_tip(ui, label, reset_tip::on_band(changed), changed)
}

/// A reset button keeps its accessible name even when its tooltip is empty.
pub(crate) fn reset_button_with_tip(ui: &mut Ui, label: &'static str, tip: TooltipSpec, changed: bool) -> bool {
    ui.scope(|ui| {
        if !changed {
            ui.multiply_opacity(IDLE_RESET_OPACITY);
        }

        IconButton::new(RESTORE_DEFAULTS).label(label).tooltip(tip).shape(IconButtonShape::Bare).glyphs(GlyphRole::Tool).enabled(changed).show(ui).clicked()
    })
    .inner
}

/// A [`reset_button`] that ends its heading's row and leaves the air of its square to what stands before it
pub(crate) fn end_reset_button(ui: &mut Ui, label: &'static str, changed: bool) -> bool {
    let mut past_end = ui.new_child(UiBuilder::new().max_rect(ui.available_rect_before_wrap()));
    let pressed = reset_button_with_tip(&mut past_end, label, reset_tip::on_title(changed), changed);
    ui.allocate_space(past_end.min_rect().size() - vec2(RESET_AIR, 0.0));
    pressed
}
