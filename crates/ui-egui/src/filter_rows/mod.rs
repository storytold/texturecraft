//! A Filter effect's own rows: the family that draws a filter's parameters, and the rows every family shares

mod colour;
pub(crate) mod gradient;
mod generic;
mod light;
pub(crate) mod shape;
mod simple;
mod stylize;

use std::ops::RangeInclusive;

use craft::behavior::{EditEvent, EditEvents};
use craft::color_ui::ui::ColorPopoverKind;
use craft::ui::choice::{Segmented, Switch};
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::form::{Field, FieldDecimals, SliderField, SliderFieldLayout};
use craft::ui::pickers::Select;
use craft::ui::sections::GroupBox;
use craft::ui::runtime::env::Label;
use craft::ui::value_drag::{AngleDial, SliderFill};
use egui::Ui;
use serde_json::{Value, json};
use texturecraft_engine::core::{Filter, ImageInput, LayerId};
use texturecraft_engine::paint::FULL_TURN_DEGREES;

use crate::TextureCraftApp;
use crate::color_bar::color_bar;
use crate::edit_merge::merged;
use crate::fill_material_panel::source_card;
use crate::i18n::{tr, trf};
use crate::source_slot::SourceSlot;

/// What a filter's angle rows span, in degrees: one full turn of their dial
pub(crate) const DIAL_DEGREES: RangeInclusive<f32> = 0.0..=FULL_TURN_DEGREES;

/// One family's rows: draws them and returns `true` when `filter` is the family's, else draws nothing and returns `false`
type Family = fn(&mut Ui, &mut FilterEdit<'_>, &Filter) -> bool;

/// The families in the order [`rows`] tries them; `generic` takes every filter, so it comes last
const FAMILIES: [Family; 8] = [
    colour::rows,
    gradient::rows,
    light::rows,
    shape::rows,
    simple::rows,
    stylize::rows,
    crate::filter_transform_rows::rows,
    generic::rows,
];

/// The filter effect a sheet edits: every row's edit goes to it through `effect.set`
pub(crate) struct FilterEdit<'a> {
    /// The app the edits run on
    pub(crate) app: &'a mut TextureCraftApp,
    /// The filter effect's id
    pub(crate) effect: u64,
}

impl FilterEdit<'_> {
    /// Sets parameter `key` of the filter to `value`; `merge` folds it into the undo step the gesture opened
    pub(crate) fn set(&mut self, key: &str, value: Value, merge: bool) {
        let mut params = json!({"effect": self.effect, "merge": merge});
        params[key] = value;
        self.app.run("effect.set", params);
    }

    /// The colour bar of parameter `key` (`linear`, stored linear), its picker a window beside the panel; the bar routes its own eyedropper pick
    pub(crate) fn color(&mut self, ui: &mut Ui, key: &str, label: &str, linear: [f32; 3]) {
        if let Some((color, merge)) = color_bar(self.app, ui, label, linear, ColorPopoverKind::Window) {
            self.set(key, json!(color), merge);
        }
    }

    /// The slot card of image input `input` (its row only, inside the card open now, when `in_card`): the source it reads, picked like a mask fill's
    pub(crate) fn input_slot(&mut self, ui: &mut Ui, input: ImageInput, in_card: bool) {
        let effect = LayerId(self.effect);
        let Some((reader, source)) = self.app.session.doc.project.effect(effect).map(|(owner, found)| (owner, found.input(&input))) else { return };
        source_card(self.app, ui, &source, &json!({"effect": self.effect}), SourceSlot::Input(input), reader, in_card);
    }
}

/// The rows of `filter`: the first family that owns it draws them
pub(crate) fn rows(ui: &mut Ui, edit: &mut FilterEdit<'_>, filter: &Filter) {
    for family in FAMILIES {
        if family(ui, edit, filter) {
            return;
        }
    }
}

/// How a choice row shows its options
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChoiceLook {
    /// Every option in view, one segment each: a few short options
    Segmented,
    /// The picked option, the others in a list it opens: many or long options
    Select,
}

/// The value and undo-merge flag of the pass's last edit in `events`: the pass's edit opens an undo step if any of its values does
fn last_edit<T: Clone + PartialEq>(events: &EditEvents<T>) -> Option<(T, bool)> {
    let events: Vec<EditEvent<T>> = events.iter().cloned().collect();
    merged(&events).into_iter().reduce(|(_, merge), (value, next)| (value, merge && next))
}

/// The track of a slider over `range` holding `value`: reversed limits ordered, widened to the stored value so a value set outside the range still shows
fn span(range: &RangeInclusive<f32>, value: f32) -> RangeInclusive<f64> {
    let (start, end) = (f64::from(*range.start()), f64::from(*range.end()));
    let (low, high) = (start.min(end), start.max(end));
    let value = f64::from(value);
    if value.is_finite() { low.min(value)..=high.max(value) } else { low..=high }
}

/// The one slider of the filter rows, in `field`, filled as `fill` says; `look` adds the row's step and decimals
fn slider(
    ui: &mut Ui,
    field: Field<'_>,
    value: f32,
    range: &RangeInclusive<f32>,
    fill: SliderFill,
    look: impl Fn(SliderField<'_>) -> SliderField<'_>,
) -> Option<(f32, bool)> {
    let track = span(range, value);
    let mut edit = None;
    field.show(ui, |ui, _| {
        // The enclosing field shows the label and names the slider by it
        let control = SliderField::new(Label::Empty, Bind::given(f64::from(value)), track.clone()).layout(SliderFieldLayout::Inline).fill(fill);
        let shown = look(control).show(ui);
        if let Some(found) = last_edit(&shown.edit.events) {
            edit = Some(found);
        }
    });
    edit.map(|(value, merge)| (value as f32, merge))
}

/// A slider row in `field` over `range` showing `decimals` places and filled as `fill` says (the caller names the
/// origin: a row whose neutral value is not the track's start passes `SliderFill::Centered`); returns the edit and its undo-merge flag
pub(crate) fn slider_in(ui: &mut Ui, field: Field<'_>, value: f32, range: RangeInclusive<f32>, decimals: usize, fill: SliderFill) -> Option<(f32, bool)> {
    let places = i32::try_from(decimals).unwrap_or(0);
    let step = 10f64.powi(-places);
    slider(ui, field, value, &range, fill, |slider| slider.step(step).field_decimals(FieldDecimals::Fixed(decimals)))
}

/// A slider row named `label` over `range` showing `decimals` places and filled as `fill` says; `label` is shown as given, so pass it through `tr`
pub(crate) fn slider_row(ui: &mut Ui, label: &str, value: f32, range: RangeInclusive<f32>, decimals: usize, fill: SliderFill) -> Option<(f32, bool)> {
    slider_in(ui, Field::new(label.to_owned()), value, range, decimals, fill)
}

/// A slider row over whole numbers: the slider's own integer step rounds every proposal, so a drag that stays on `stored` opens no undo step; `label` is shown as given, so pass it through `tr`
pub(crate) fn whole_slider_row(ui: &mut Ui, label: &str, stored: f32, range: RangeInclusive<f32>) -> Option<(f32, bool)> {
    let field = Field::new(label.to_owned());
    slider(ui, field, stored, &range, SliderFill::Start, |slider| slider.step(1.0).pointer_model_step(1.0).field_decimals(FieldDecimals::Fixed(0)))
}

/// A foldable card titled `title` that holds `body`, open at first when `open`: the one grouping of a filter's rows
pub(crate) fn card(ui: &mut Ui, title: impl Into<Label>, open: bool, body: impl FnOnce(&mut Ui)) {
    // PLAN: assumed `GroupBox::foldable(self, initially_open: bool) -> Self` (the foldable variant decided for GroupBox)
    GroupBox::new(title, None).foldable(open).show(ui, |ui, _| body(ui));
}

/// An angle row named `label`: a slider over one turn and, at its end, a dial on the same angle; `label` is shown as given, so pass it through `tr`
pub(crate) fn angle_row(ui: &mut Ui, label: &str, degrees: f32) -> Option<(f32, bool)> {
    let turn = span(&DIAL_DEGREES, degrees);
    let dial_name = trf("{name} dial", &[("name", &label)]);
    let mut turned = None;
    let field = Field::new(label.to_owned()).trailing(|ui, _| {
        let shown = AngleDial::new(Bind::given(f64::from(degrees))).range(turn.clone()).label(dial_name.clone()).show(ui);
        if let Some(found) = last_edit(&shown.events) {
            turned = Some(found);
        }
    });
    let slid = slider(ui, field, degrees, &DIAL_DEGREES, SliderFill::Start, |slider| slider);
    slid.or_else(|| turned.map(|(value, merge)| (value as f32, merge)))
}

/// A switch row named `label` (shown as given, so pass it through `tr`); returns the new state when it was flipped
pub(crate) fn toggle_row(ui: &mut Ui, label: &str, on: bool) -> Option<bool> {
    let mut flipped = None;
    Field::new(label.to_owned()).show(ui, |ui, _| {
        let shown = Switch::new(Bind::given(on)).show(ui);
        if let Some(value) = shown.events.value().copied().filter(|value| *value != on) {
            flipped = Some(value);
        }
    });
    flipped
}

/// A row named `label` (shown as given, so pass it through `tr`) choosing one of `all` (`current` now), each option named by `name` and shown as `look` says; returns the option picked
pub(crate) fn choice_row<T: Copy + PartialEq + Send + Sync + 'static>(
    ui: &mut Ui,
    label: &str,
    look: ChoiceLook,
    all: &[T],
    current: T,
    name: fn(T) -> &'static str,
) -> Option<T> {
    // PLAN: pp.A12 bounds `T: Copy + PartialEq`; `Segmented` and `Select` take `T: Value`, which also needs `Send + Sync + 'static`
    let entries: Vec<Entry<T>> = all.iter().map(|option| Entry::new(*option, tr(name(*option)))).collect();
    let label = Label::from(label.to_owned());
    let mut picked = None;
    Field::new(label.clone()).show(ui, |ui, _| {
        let shown = match look {
            ChoiceLook::Segmented => Segmented::new(label.clone(), Bind::given(current), &entries).show(ui),
            ChoiceLook::Select => Select::new(label.clone(), Bind::given(current), &entries).show(ui),
        };
        if let Some(value) = shown.events.value().copied().filter(|value| *value != current) {
            picked = Some(value);
        }
    });
    picked
}
