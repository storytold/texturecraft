//! Bake Mode presentation; persisted settings live in core and edits use engine commands

pub(crate) mod bake_bar; // PLAN: bake_bar.rs is written by bake-w2; the furniture reaches `bar`, `status`, `warnings_line` and `card` through this line
pub(crate) mod bake_checks;
mod bake_paint_brush;
mod bake_paint_tool;
pub(crate) mod bake_visualization_panel;
mod bake_visualization_toggles;
mod common_settings;
mod live_preview;
mod live_preview_target;
mod map_preview_fold;
mod preview_input;
mod running_preview;
pub use bake_paint_brush::BakePaintBrush;
pub(crate) use live_preview::LivePreview;
// PLAN: assumed `pub(crate) struct BakeStroke` in viewport-w10's bake_paint_tool.rs (decision 44: bake-w4 re-exports it)
pub(crate) use bake_paint_tool::{BakePaintMap, BakePaintTool, BakeStroke};
pub use bake_visualization_toggles::BakeVisualizationToggles;
mod map_settings;
mod map_thumbnails;
mod mesh_map_bakers;
pub(crate) use map_preview_fold::MapPreviewFold;
pub use map_thumbnails::MapThumbnails;
pub(crate) mod set_picker;
mod set_picker_purpose;
mod set_picker_row;

use std::cell::Cell;
use std::ops::RangeInclusive;

use craft::behavior::{EditEvent, EditEvents, IconId, Value as EditValue};
use craft::ui::bars::BreadcrumbBar;
use craft::ui::buttons::IconButton;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, BodyCx, Entry, Props, Show as _, ShowContainer as _, TooltipSpec};
use craft::ui::form::{FieldDecimals, SliderField};
use craft::ui::layout_components::Row;
use craft::ui::pickers::Select;
use craft::ui::sections::{GroupBox, Panel};
use craft::ui::text::TextField;
use egui::Ui;
use serde_json::{Value, json};
use texturecraft_engine::Session;
use texturecraft_engine::bake::settings_patch;
use texturecraft_engine::core::{BakeSettings, BakeSyncGroup, BakedMap, CageType};

use crate::TextureCraftApp;
use crate::edit_merge;
use crate::i18n::tr;

/// Whether the high poly shows its matching error for `session`'s selected texture set: the automatic cage has no distances to fall short, as in the reference
pub(crate) fn matching_error_applies(session: &Session) -> bool {
    session.doc.project.texture_sets.get(session.ts()).is_none_or(|set| set.bake.cage.kind != CageType::Automatic)
}

/// What a pass of controls did to the live preview: a value moved, or a gesture ended
#[derive(Clone, Copy, Default)]
pub(super) struct Gesture {
    /// Some control reported an `Update`
    pub(super) updated: bool,
    /// Some control reported a `Commit` or `Cancel`
    pub(super) ended: bool,
}

/// The edits one pass of a settings panel's controls reported, and the rows' shared look.
/// Every settings row goes through here, so the merge rule, the live-preview hand-off and the greyed look each live once.
pub(super) struct Edits {
    /// Where the gestures' undo records live ([`edit_merge::merged`])
    ctx: egui::Context,
    /// The command `merge` flag of each value step of the pass
    merges: Vec<bool>,
    gesture: Gesture,
    /// While set, rows are disabled; the inner text is the reason their tooltip gives
    grey: Option<Option<&'static str>>,
}

impl Edits {
    fn new(ctx: egui::Context) -> Self {
        Edits { ctx, merges: Vec::new(), gesture: Gesture::default(), grey: None }
    }

    /// Takes the value of `events` the pass ends with, noting its merge flags and gesture kinds
    pub(super) fn record<T: EditValue>(&mut self, events: &EditEvents<T>) -> Option<T> {
        let list: Vec<EditEvent<T>> = events.iter().cloned().collect();
        for event in &list {
            match event {
                EditEvent::Update { .. } => self.gesture.updated = true,
                EditEvent::Commit { .. } | EditEvent::Cancel { .. } => self.gesture.ended = true,
                _ => {}
            }
        }
        let steps = edit_merge::merged(&self.ctx, &list);
        self.merges.extend(steps.iter().map(|(_, merge)| *merge));
        steps.into_iter().last().map(|(value, _)| value)
    }

    /// Adds the merge flags of controls drawn elsewhere (the bakers list)
    pub(super) fn flags(&mut self, flags: impl IntoIterator<Item = bool>) {
        self.merges.extend(flags);
    }

    /// Draws `body` greyed while `applies` is false; the reason shows as the rows' disabled tooltip
    pub(super) fn greyed<R>(&mut self, applies: bool, reason: Option<&'static str>, body: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.grey;
        if !applies && before.is_none() {
            self.grey = Some(reason);
        }
        let result = body(self);
        self.grey = before;
        result
    }

    /// Settings that belong to the one above: boxed under it, greyed while it rules them out
    pub(super) fn dependent(&mut self, ui: &mut Ui, applies: bool, title: &'static str, mut body: impl FnMut(&mut Edits, &mut Ui)) {
        self.greyed(applies, None, |edits| {
            GroupBox::new(title, None).show(ui, |ui, _| body(&mut *edits, ui));
        });
    }

    /// `control` with the greyed look in force
    pub(super) fn dress<C: Props>(&self, control: C) -> C {
        match self.grey {
            None => control,
            Some(None) => control.enabled(false),
            Some(Some(reason)) => control.enabled(false).tooltip(TooltipSpec::new(reason).disabled_text(reason)),
        }
    }

    /// A drop-down over `options`; whether the pick changed `value`
    pub(super) fn choice<T: EditValue>(&mut self, ui: &mut Ui, label: &'static str, value: &mut T, options: &[(T, &'static str)]) -> bool {
        let entries: Vec<Entry<T>> = options.iter().map(|(option, name)| Entry::new(option.clone(), *name)).collect();
        let events = self.dress(Select::new(label, Bind::given(value.clone()), &entries)).show(ui).events;
        self.take(&events, value)
    }

    /// A check box; whether the click changed `value`
    pub(super) fn check(&mut self, ui: &mut Ui, label: &'static str, value: &mut bool) -> bool {
        let events = self.dress(Checkbox::new(Bind::given(*value)).label(label)).show(ui).events;
        self.take(&events, value)
    }

    /// A text field; whether an edit changed `value`
    pub(super) fn text(&mut self, ui: &mut Ui, label: &'static str, value: &mut String) -> bool {
        let events = self.dress(TextField::new(label, Bind::given(value.clone()))).show(ui).events;
        self.take(&events, value)
    }

    /// A chain toggle; whether the click changed `linked`
    pub(super) fn link(&mut self, ui: &mut Ui, label: &'static str, linked: &mut bool, enabled: bool) -> bool {
        let toggle = craft::ui::text::link_toggle(label, Bind::given(*linked)).enabled(enabled);
        let events = self.dress(toggle).show(ui).edit.events;
        self.take(&events, linked)
    }

    /// A slider with a number field over `range`, which widens to hold `value`; `decimals` is also its step
    pub(super) fn slider(
        &self,
        ui: &mut Ui,
        label: &'static str,
        value: f64,
        range: RangeInclusive<f64>,
        decimals: usize,
        round_trip_f32: bool,
    ) -> EditEvents<f64> {
        let (first, last) = (*range.start(), *range.end());
        let track = first.min(last).min(value)..=first.max(last).max(value);
        let step = 10f64.powi(-i32::try_from(decimals).unwrap_or(0));
        let field = SliderField::new(label, Bind::given(value), track).step(step).field_decimals(FieldDecimals::Fixed(decimals)).round_trip_f32(round_trip_f32);
        self.dress(field).show(ui).edit.events
    }

    /// A decimal setting; whether the edit changed `value`
    pub(super) fn number(&mut self, ui: &mut Ui, label: &'static str, value: &mut f32, range: RangeInclusive<f32>, decimals: usize) -> bool {
        let range = f64::from(*range.start())..=f64::from(*range.end());
        let events = self.slider(ui, label, f64::from(*value), range, decimals, true);
        match self.record(&events) {
            Some(picked) => {
                *value = picked as f32;
                true
            }
            None => false,
        }
    }

    /// A whole-number setting; whether the edit changed `value`
    pub(super) fn integer(&mut self, ui: &mut Ui, label: &'static str, value: &mut u32, range: RangeInclusive<u32>) -> bool {
        let range = f64::from(*range.start())..=f64::from(*range.end());
        let events = self.slider(ui, label, f64::from(*value), range, 0, false);
        match self.record(&events) {
            Some(picked) => {
                *value = picked.round().max(0.0) as u32;
                true
            }
            None => false,
        }
    }

    fn take<T: EditValue>(&mut self, events: &EditEvents<T>, value: &mut T) -> bool {
        match self.record(events) {
            Some(picked) => {
                *value = picked;
                true
            }
            None => false,
        }
    }
}

/// A crumb of the Mesh Map Settings strip: a texture set or a map
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Crumb {
    Set(usize),
    Map(BakedMap),
}

/// The Mesh Map Bakers panel: which maps bake and which one Mesh Map Settings shows
pub fn mesh_map_bakers_panel(app: &mut TextureCraftApp, ui: &mut Ui) {
    let texture_set = json!(app.session.ts());
    edit_settings(app, ui, tr("Mesh Map Bakers"), texture_set, None, |app, ui, settings, edits| {
        edits.flags(mesh_map_bakers::show(app, ui, settings));
        None
    });
}

/// The Mesh Map Settings panel: the breadcrumb, then the selected map's parameters
pub fn mesh_map_settings_panel(app: &mut TextureCraftApp, ui: &mut Ui) {
    let Some(texture_set) = app.session.doc.project.texture_sets.get(app.session.ts()) else { return };

    let selected = selected_map(app.ui.selected_baked_map, &texture_set.bake);
    let active = app.session.ts();
    let names: Vec<String> = app.session.doc.project.texture_sets.iter().map(|set| set.name.clone()).collect();
    let texture_sets = json!(app.session.doc.project.bake_synced_sets(active, BakeSyncGroup::Map(selected)));

    let crumbs = [
        Entry::new(Crumb::Set(active), names.get(active).cloned().unwrap_or_default()),
        Entry::new(Crumb::Map(selected), tr(crate::i18n::baked_map_label(selected))),
    ];
    let menus = vec![
        names.iter().enumerate().map(|(index, name)| Entry::new(Crumb::Set(index), name.clone())).collect::<Vec<_>>(),
        BakedMap::ALL.into_iter().map(|map| Entry::new(Crumb::Map(map), tr(crate::i18n::baked_map_label(map)))).collect::<Vec<_>>(),
    ];
    let has_parameters = map_settings::has_parameters(selected);
    let picked = Cell::new(None::<Crumb>);
    let restore = Cell::new(false);

    // The strip holds copies only: the body owns the app
    let mut strip = |ui: &mut Ui, _: &mut BodyCx<'_>| {
        Row::new().show(ui, |ui, _| {
            if let Some(crumb) = BreadcrumbBar::with_menus(tr("Mesh map"), &crumbs, &menus).show(ui).picked {
                picked.set(Some(crumb));
            }
            if has_parameters && IconButton::new(IconId::new("clock-counter-clockwise")).label(tr("Restore Defaults")).show(ui).response.clicked() {
                restore.set(true);
            }
        });
    };
    let gesture = edit_settings(app, ui, tr("Mesh Map Settings"), texture_sets, Some(&mut strip), |_, ui, settings, edits| {
        map_settings::show(ui, edits, selected, &mut settings.maps, restore.replace(false))
    });

    match picked.get() {
        Some(Crumb::Set(index)) => {
            app.run("textureSet.select", json!({ "ts": index }));
        }
        Some(Crumb::Map(map)) => app.ui.selected_baked_map = Some(map),
        None => {}
    }

    // Other changes reach the preview through its check of what its picture was made from
    if gesture.updated {
        live_preview::slider_dragged(app);
    }
    if gesture.ended {
        live_preview::gesture_ended(app);
    }
}

/// Once a frame: the map preview follows the selected map and takes its finished bakes
pub(crate) fn poll_live_preview(app: &mut TextureCraftApp) {
    live_preview::poll(app);
}

/// The Common Settings panel: output, high poly, cage and skew settings
pub fn common_settings_panel(app: &mut TextureCraftApp, ui: &mut Ui) {
    let texture_sets = json!(app.session.doc.project.bake_synced_sets(app.session.ts(), BakeSyncGroup::Common));
    edit_settings(app, ui, tr("Bake Settings"), texture_sets, None, |app, ui, settings, edits| common_settings::show(app, ui, edits, settings));
}

/// The map whose settings show: the chosen one, else the first enabled map, else Normal
pub(super) fn selected_map(selection: Option<BakedMap>, settings: &BakeSettings) -> BakedMap {
    selection.or_else(|| settings.maps.enabled().next()).unwrap_or(BakedMap::Normal)
}

/// The strip a settings panel draws above its sections (the Mesh Map Settings crumbs)
type SettingsStrip<'a> = &'a mut dyn FnMut(&mut Ui, &mut BodyCx<'_>);

/// Send changed fields and explicitly reset sections through the same undoable command. One drag is one undo step:
/// the command's `merge` is on only when every value step of the pass continues an open gesture. Returns what the
/// pass's controls did, for the live-preview hand-off.
fn edit_settings(
    app: &mut TextureCraftApp,
    ui: &mut Ui,
    title: &'static str,
    texture_sets: Value,
    strip: Option<SettingsStrip<'_>>,
    mut contents: impl FnMut(&mut TextureCraftApp, &mut Ui, &mut BakeSettings, &mut Edits) -> Option<Value>,
) -> Gesture {
    let set_index = app.session.ts();
    let Some(before) = app.session.doc.project.texture_sets.get(set_index).map(|texture_set| texture_set.bake.clone()) else { return Gesture::default() };

    // Kept across body runs, so a rerun of the pass shows and extends what the first run edited
    let mut settings = before.clone();
    let mut edits = Edits::new(ui.ctx().clone());
    let mut reset: Option<Value> = None;

    let mut panel = Panel::new(title);
    if let Some(strip) = strip {
        panel = panel.strip(strip);
    }
    panel.show(ui, |ui, _| {
        if let Some(fields) = contents(app, ui, &mut settings, &mut edits) {
            reset = Some(fields);
        }
    });

    if settings == before && reset.is_none() {
        return edits.gesture;
    }

    let mut patch = settings_patch(&before, &settings);
    if let (Some(fields), Some(Value::Object(reset))) = (patch.as_object_mut(), reset) {
        fields.extend(reset);
    }

    // A reset or a key press has no value step: it opens its own undo step
    let merge = !edits.merges.is_empty() && edits.merges.iter().all(|merge| *merge);
    app.run("bake.settings", json!({ "ts": texture_sets, "patch": patch, "merge": merge }));
    edits.gesture
}
