//! Properties of a levels effect: its section named for what it remaps, the channel it remaps (content), the levels editor over the histogram, the histogram's view (colour channels), then Reset, Auto, Invert and Clamp

use craft::behavior::EditEvent;
use craft::imaging::ui::adjust::{Levels as LevelValues, LevelsEditor, LevelsFields, LevelsOutputs};
use craft::imaging::ui::histogram::QuarterGuides;
use craft::ui::buttons::Button;
use craft::ui::choice::{Segmented, Switch};
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::form::Field;
use craft::ui::layout_components::Row;
use craft::ui::pickers::Select;
use craft::ui::sections::Section;
use egui::Ui;
use serde_json::json;
use texturecraft_engine::core::{Channel, ChannelKind, Layer, LayerId, Levels};
use texturecraft_engine::{HistogramRequest, PanelHistogram};

use crate::TextureCraftApp;
use crate::edit_merge::merged;
use crate::i18n::{tr, trf};
use crate::levels_display::LevelsDisplay;

/// Share of the counted texels a bucket needs to hold for Auto to keep it in the input range
const AUTO_MIN_SHARE: f64 = 0.001;

/// The step levels snap to, on a thumb and in a field
const LEVELS_STEP: f64 = 0.01;

/// How many steps apart the input ends, and the output ends on their sides, stay
const MIN_GAP_STEPS: f64 = 1.0;

/// A button of the action row under the editor
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LevelsAction {
    Reset,
    Auto,
    Invert,
}

/// The properties of levels effect `effect_id` of `layer`; every edit goes through `effect.set`
pub(crate) fn levels_properties(app: &mut TextureCraftApp, ui: &mut Ui, layer: &Layer, effect_id: LayerId, levels: &Levels) {
    let is_content = layer.content_effects.iter().any(|effect| effect.id == effect_id);
    let choices = if is_content { affects_choices(app, layer, levels) } else { Vec::new() };
    let channel = levels.affects.or(choices.iter().copied().flatten().next()).unwrap_or(Channel::BaseColor);

    // The view is the UI's own, not the effect's: a pick changes what is drawn, never the project
    let shows_colors = is_content && channel.kind() == ChannelKind::Color;
    let mut display = if shows_colors { app.ui.levels_display.get(&effect_id.0).copied().unwrap_or_default() } else { LevelsDisplay::Luminance };

    let target = if is_content { affects_name(levels.affects) } else { tr("Mask").to_string() };
    let affects_entries: Vec<Entry<Option<Channel>>> = choices.iter().map(|choice| Entry::new(*choice, affects_name(*choice))).collect();
    let display_entries: Vec<Entry<LevelsDisplay>> = LevelsDisplay::ALL
        .iter()
        .map(|view| {
            let entry = Entry::new(*view, tr(view.word()).to_string());
            match view.word_color() {
                Some(color) => entry.hue(color),
                None => entry,
            }
        })
        .collect();
    let request = HistogramRequest::Levels(effect_id, channel);

    // The engine's levels are the bound value every pass; they are converted back only from an edit, so a pass without one writes nothing
    let shown_levels =
        LevelValues::new(f64::from(levels.in_low), f64::from(levels.gamma), f64::from(levels.in_high), f64::from(levels.out_low), f64::from(levels.out_high));
    let gamma_range = f64::from(*Levels::GAMMA_RANGE.start())..=f64::from(*Levels::GAMMA_RANGE.end());

    let mut edited = *levels;
    let mut edit = None;
    let mut affects = None;
    let mut picked_display = None;
    let mut clamp = None;
    Section::fixed(trf("Levels - {target}", &[("target", &target)])).show(ui, |ui, _| {
        if is_content {
            let label = tr("Affects").to_string();
            Field::new(label.clone()).show(ui, |ui, _| {
                let shown = Select::new(label.clone(), Bind::given(levels.affects), &affects_entries).show(ui);
                if let Some(picked) = shown.events.value().copied().filter(|picked| *picked != levels.affects) {
                    affects = Some(picked);
                }
            });
        }

        // The chart's visibility is tested where the editor is placed next, so the request comes right before it
        let histogram = match app.histograms.show(&app.session, app.thumbs.preview_device().current(), ui, request) {
            Some(PanelHistogram::Levels(histogram)) => Some(histogram),
            _ => None,
        };
        let data = histogram.map(|histogram| display.data(histogram));
        let mut editor = LevelsEditor::new(tr("Levels").to_string(), Bind::given(shown_levels))
            .range(0.0..=1.0)
            .step(LEVELS_STEP)
            .min_gap(MIN_GAP_STEPS)
            .gamma_range(gamma_range.clone())
            .captions(false)
            .fields(LevelsFields::OnDemand)
            .outputs(LevelsOutputs::KeepSides)
            .guides(QuarterGuides::Lines);
        if let Some(data) = &data {
            editor = editor.histogram(data);
        }
        let shown = editor.show(ui);
        let events: Vec<EditEvent<LevelValues>> = shown.edit.events.iter().cloned().collect();
        if let Some((value, merge)) = merged(ui.ctx(), &events).into_iter().reduce(|(_, merge), (value, next)| (value, merge && next)) {
            edited = Levels {
                in_low: value.in_black as f32,
                in_high: value.in_white as f32,
                gamma: value.gamma as f32,
                out_low: value.out_black as f32,
                out_high: value.out_white as f32,
                ..*levels
            };
            edit = Some(merge);
        }

        if shows_colors {
            let shown = Segmented::new(tr("Histogram view").to_string(), Bind::given(display), &display_entries).show(ui);
            if let Some(view) = shown.events.value().copied().filter(|view| *view != display) {
                display = view;
                picked_display = Some(view);
            }
        }

        let auto_range = histogram.and_then(|histogram| auto_input_range(display.auto_counts(histogram)));
        let counts_pending = histogram.is_none() && app.histograms.can_request_auto(&app.session, request);
        let apply_auto = app.histograms.take_auto(display);

        let mut clicked = None;
        Row::new().show(ui, |ui, _| {
            let buttons = [
                (LevelsAction::Reset, tr("Reset"), edited != edited.reset()),
                (LevelsAction::Auto, tr("Auto"), auto_range.is_some() || counts_pending),
                (LevelsAction::Invert, tr("Invert"), true),
            ];
            for (action, label, enabled) in buttons {
                if Button::new(label.to_string()).enabled(enabled).show(ui).clicked() {
                    clicked = Some(action);
                }
            }
            let shown = Switch::new(Bind::given(levels.clamp)).label(tr("Clamp").to_string()).show(ui);
            if let Some(on) = shown.events.value().copied().filter(|on| *on != levels.clamp) {
                clamp = Some(on);
            }
        });

        // Counts that arrive after Auto was clicked apply it in the pass they arrive in
        let action = clicked.or(apply_auto.then_some(LevelsAction::Auto));
        match (action, auto_range) {
            (Some(LevelsAction::Auto), None) if counts_pending => {
                app.histograms.request_auto(&app.session, request, display);
                ui.ctx().request_repaint();
            }
            (Some(LevelsAction::Reset), _) => edited = edited.reset(),
            (Some(LevelsAction::Auto), Some((low, high))) => (edited.in_low, edited.in_high) = (low, high),
            (Some(LevelsAction::Invert), _) => std::mem::swap(&mut edited.out_low, &mut edited.out_high),
            _ => {}
        }
        if action.is_some() {
            edit = Some(false);
        }
    });

    if let Some(view) = picked_display {
        app.ui.levels_display.insert(effect_id.0, view);
    }
    if let Some(Some(picked)) = affects {
        app.run("effect.set", json!({"effect": effect_id.0, "affects": picked.id()}));
    }
    if let Some(on) = clamp {
        app.run("effect.set", json!({"effect": effect_id.0, "clamp": on}));
    }

    // Auto or Invert with nothing to change would add an empty undo step
    if let Some(merge) = edit
        && edited != *levels
    {
        let Levels { in_low, in_high, gamma, out_low, out_high, .. } = edited;
        app.run(
            "effect.set",
            json!({"effect": effect_id.0, "inLow": in_low, "inHigh": in_high, "gamma": gamma, "outLow": out_low, "outHigh": out_high, "merge": merge}),
        );
    }
}

/// What a content levels can remap: its texture set's channels but normal maps (levels pass them through); levels from before the choice first, remapping all of them
fn affects_choices(app: &TextureCraftApp, layer: &Layer, levels: &Levels) -> Vec<Option<Channel>> {
    let project = &app.session.doc.project;
    let channels = project.locate(layer.id).and_then(|(set, _, _)| project.texture_set(set).ok()).map(|set| set.channel_list()).unwrap_or_default();
    let remappable = channels.into_iter().filter(|channel| channel.kind() != ChannelKind::NormalMap).map(Some);
    levels.affects.is_none().then_some(None).into_iter().chain(remappable).collect()
}

/// The name of what a levels remaps
fn affects_name(affects: Option<Channel>) -> String {
    affects.map_or_else(|| tr("All channels").to_string(), |channel| tr(channel.label()).to_string())
}

/// The input range Auto picks: the first to the last bucket holding more than [`AUTO_MIN_SHARE`] of the texels
fn auto_input_range(counts: &[u32]) -> Option<(f32, f32)> {
    let total: u64 = counts.iter().map(|&count| u64::from(count)).sum();
    let holds_enough = |count: &u32| f64::from(*count) > total as f64 * AUTO_MIN_SHARE;
    let first = counts.iter().position(holds_enough)?;
    let last = counts.iter().rposition(holds_enough)?;
    let bucket_count = counts.len() as f32;
    Some((first as f32 / bucket_count, (last + 1) as f32 / bucket_count))
}

#[cfg(test)]
mod tests {
    use super::auto_input_range;
    use crate::histogram_cache::HISTOGRAM_BUCKETS;

    #[test]
    fn auto_skips_buckets_under_the_share() {
        let mut counts = vec![0u32; HISTOGRAM_BUCKETS];
        counts[3] = 1;
        counts[10] = 5_000;
        counts[40] = 5_000;
        counts[60] = 1;

        assert_eq!(auto_input_range(&counts), Some((10.0 / HISTOGRAM_BUCKETS as f32, 41.0 / HISTOGRAM_BUCKETS as f32)));
    }
}
