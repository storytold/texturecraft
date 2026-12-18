//! The blend pair of the Layers panel's rows: the blend mode and opacity of a layer row's displayed channel and of
//! an effect row, and the engine commands behind their edits.

use craft::behavior::EditEvent;
use craft::behavior::{Metrics, Proposal};
use craft::layers::ui::blend_pair::{BlendArrangement, BlendPair};
use craft::layers::ui::rows::LayerPropertyEdit;
use craft::layers::ui::tree::{LayerInfo, LayerRowKey, SubRowGroup};
use craft::ui::buttons::Button;
use craft::ui::contract::{Common, Component, Cx, Entry, MeasureCx, NoValue, Outcome, PaintUi, Props as _, Role, Sizing};
use craft::ui::style::{ComponentStyle, StyleCx};
use egui::{Rect, Response, Vec2};
use serde_json::json;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use texturecraft_engine::core::{BlendMode, Channel, Effect};

use super::menus::effect_channel;
use super::tree::{LayerKey, effect_rows};
use crate::TextureCraftApp;
use crate::edit_merge::merged;
use crate::i18n::tr;

/// The combined trailing cell keeps BlendPair edits and the optional geometry badge in one
/// component output, so LayersPanel's settle boundary controls both event streams.
#[derive(Clone, Debug, Default, PartialEq, ComponentStyle)]
#[non_exhaustive]
pub(crate) struct GeometryBlendCellStyle {
    #[style(metrics)]
    metrics: Metrics,
    gap: f32,
}

#[derive(craft::ui::contract::Component)]
#[component]
pub(crate) struct GeometryBlendCell {
    #[common]
    common: Common,
    pair: Option<BlendPair>,
    badge: Option<Button<'static>>,
    badge_layer: Option<LayerKey>,
    badge_set: Option<usize>,
    badge_parts: Option<Vec<String>>,
    pair_size: Vec2,
    badge_size: Vec2,
    events: Vec<LayerPropertyEdit>,
    badge_response: Option<Response>,
}

#[derive(Debug)]
#[must_use]
pub(crate) struct GeometryBlendOutput {
    pub(crate) response: Response,
    pub(crate) events: Vec<LayerPropertyEdit>,
    pub(crate) badge: Option<(LayerKey, usize, Vec<String>, Response, bool)>,
}

impl Outcome for GeometryBlendOutput {
    type Value = NoValue;

    fn response(&self) -> &Response {
        &self.response
    }
}

impl Component for GeometryBlendCell {
    const ROLE: Role = Role::GROUP;
    const PARTS: bool = false;
    const STOPS: bool = false;
    type Style = GeometryBlendCellStyle;
    type Output = GeometryBlendOutput;

    fn style(cx: &StyleCx<'_>, _: GeometryBlendCellStyleKey) -> GeometryBlendCellStyle {
        GeometryBlendCellStyle { metrics: Metrics::new(), gap: cx.tokens.space.gap.row }
    }

    fn measure(&mut self, cx: &MeasureCx<'_, Self>) -> Vec2 {
        self.pair_size = cx.child("blend", self.pair.as_mut().expect("blend pair is present before painting"), Proposal::Min);
        self.badge_size = self.badge.as_mut().map_or(Vec2::ZERO, |badge| cx.child("geometry", badge, Proposal::Min));
        if self.badge.is_some() {
            Vec2::new(self.pair_size.x + cx.style.gap + self.badge_size.x, self.pair_size.y.max(self.badge_size.y))
        } else {
            self.pair_size
        }
    }

    fn paint(&mut self, ui: &mut PaintUi<'_>, cx: &Cx<'_, Self>) {
        let rect = cx.rect;
        let gap = if self.badge.is_some() { cx.style.gap } else { 0.0 };
        let badge_width = self.badge_size.x.min(rect.width());
        let pair_width = (rect.width() - badge_width - gap).max(0.0);
        let rtl = cx.env.direction().is_rtl();
        let (pair_x, badge_x) = if rtl { (rect.min.x + badge_width + gap, rect.min.x) } else { (rect.min.x, rect.max.x - badge_width) };
        let pair_rect =
            Rect::from_min_size(egui::pos2(pair_x, rect.center().y - self.pair_size.y * 0.5), Vec2::new(pair_width, self.pair_size.y.min(rect.height())));
        let pair = self.pair.take().expect("blend pair is present before painting");
        let pair_out = ui.child("blend", pair_rect, pair);
        self.events.extend(pair_out.events);
        self.badge_response = None;
        if let Some(badge) = self.badge.take() {
            let badge_rect = Rect::from_min_size(
                egui::pos2(badge_x, rect.center().y - self.badge_size.y * 0.5),
                Vec2::new(badge_width, self.badge_size.y.min(rect.height())),
            );
            let out = ui.child("geometry", badge_rect, badge);
            self.badge_response = Some(out.response);
        }
    }

    fn finish(self, cx: Cx<'_, Self>) -> GeometryBlendOutput {
        let badge = self.badge_response.map(|response| {
            let clicked = response.clicked();
            (
                self.badge_layer.expect("badge layer accompanies badge"),
                self.badge_set.expect("badge set accompanies badge"),
                self.badge_parts.clone().expect("badge parts accompany badge"),
                response,
                clicked,
            )
        });
        GeometryBlendOutput { response: cx.response.clone(), events: self.events, badge }
    }
}

/// The modes the select offers, in menu order with the engine's separators, keyed by the mode's variant name and
/// labelled in the interface language; the closed select shows the mode's short name, so the pair fits beside a row's
/// name. Built each pass, so a language change shows at once.
pub(crate) fn modes() -> Vec<Entry<String>> {
    BlendMode::MENU
        .iter()
        .map(|item| match item {
            Some(mode) => Entry::new(format!("{mode:?}"), tr(mode.label())).closed_label(tr(mode.short())),
            None => Entry::separator(),
        })
        .collect()
}

/// The effect a sub-row key names, and whether it is in the mask's stack.
fn effect_of<'a>(app: &'a TextureCraftApp, key: &LayerRowKey<LayerKey>) -> Option<(&'a Effect, bool)> {
    let (layer, index, group) = match key {
        LayerRowKey::Effects(layer, Some(index)) => (layer, *index, SubRowGroup::Effects),
        LayerRowKey::MaskEffects(layer, Some(index)) => (layer, *index, SubRowGroup::MaskEffects),
        _ => return None,
    };
    let effect = effect_rows(&app.session.doc.project, layer.0, group).nth(index)?;
    Some((effect, group == SubRowGroup::MaskEffects))
}

/// The blend pair of a row: stacked on a layer row from the displayed channel's blend (off where the layer has none),
/// inline on an effect row, which edits the effect's own blend where no channel is displayed (mask effects, the
/// Material view). `modes` is the pass's [`modes`]; each pair owns its copy (decision 61).
pub(crate) fn cell<'a>(app: &'a TextureCraftApp, modes: &'a [Entry<String>]) -> impl Fn(&LayerRowKey<LayerKey>, &LayerInfo) -> Option<GeometryBlendCell> + 'a {
    let parts_by_set = RefCell::new(HashMap::<usize, Vec<String>>::new());
    move |key, _info| {
        let (pair, badge, badge_layer, badge_set, badge_parts) = match key {
            LayerRowKey::Layer(id) => {
                let project = &app.session.doc.project;
                let layer = project.layers.get(&id.0)?;
                let content = project.content_layer(id.0).unwrap_or(layer);
                let pair = match content.blend(app.ui.layer_channel) {
                    Some(blend) => BlendPair::new(modes.to_vec(), &format!("{:?}", blend.mode), f64::from(blend.opacity) * 100.0),
                    None => BlendPair::new(modes.to_vec(), &format!("{:?}", BlendMode::Normal), 100.0).off(),
                };
                let badge = layer.geometry_mask.as_ref().and_then(|mask| {
                    let (set, _, _) = project.locate(layer.id)?;
                    let mut cache = parts_by_set.borrow_mut();
                    let parts = cache.entry(set).or_insert_with(|| texturecraft_engine::set_cmds::parts(&app.session, set));
                    if parts.len() < 2 {
                        return None;
                    }
                    let included: HashSet<&str> = mask.iter().map(String::as_str).collect();
                    let shown = parts.iter().filter(|part| included.contains(part.as_str())).count();
                    let total = parts.len();
                    let count = format!("{shown}/{total}");
                    let description =
                        crate::i18n::trf("Geometry mask: {shown} of {total} parts ({layer})", &[("shown", &shown), ("total", &total), ("layer", &layer.name)]);
                    let label = format!("{count} {description}");
                    Some((Button::new(label).painted(count).sizing(Sizing::Content), LayerKey(id.0), set, parts.clone()))
                });
                let (badge, badge_layer, badge_set, badge_parts) = match badge {
                    Some((badge, layer, set, parts)) => (Some(badge), Some(layer), Some(set), Some(parts)),
                    None => (None, None, None, None),
                };
                (pair.name(&layer.name), badge, badge_layer, badge_set, badge_parts)
            }
            LayerRowKey::Effects(..) | LayerRowKey::MaskEffects(..) => {
                let (effect, in_mask) = effect_of(app, key)?;
                let blend = effect.blend_of(effect_channel(app, in_mask));
                let pair = BlendPair::new(modes.to_vec(), &format!("{:?}", blend.mode), f64::from(blend.opacity) * 100.0)
                    .arrangement(BlendArrangement::Inline)
                    .name(&effect.name);
                (pair, None, None, None, None)
            }
            _ => return None,
        };
        Some(GeometryBlendCell {
            common: Common::new(),
            pair: Some(pair),
            badge,
            badge_layer,
            badge_set,
            badge_parts,
            pair_size: Vec2::ZERO,
            badge_size: Vec2::ZERO,
            events: Vec::new(),
            badge_response: None,
        })
    }
}

/// Shows the app-owned geometry actions from the settled trailing-cell response. The popup identity
/// follows the layer and set, so a row reorder cannot retarget an already-open menu.
pub(crate) fn show_geometry_popup(app: &mut TextureCraftApp, _ui: &mut egui::Ui, layer: LayerKey, set: usize, parts: &[String], response: &Response) {
    let Some(layer_data) = app.session.doc.project.layers.get(&layer.0).cloned() else { return };
    let id = egui::Id::unique(("layer_geometry_mask", layer.0, set));
    egui::Popup::menu(response).id(id).show(|ui| geometry_mask_controls(app, ui, &layer_data, parts));
}

fn geometry_mask_controls(app: &mut TextureCraftApp, ui: &mut egui::Ui, layer: &texturecraft_engine::core::Layer, parts: &[String]) {
    let id = layer.id.0;
    let shown = layer.geometry_mask.clone().unwrap_or_else(|| parts.to_vec());
    for part in parts {
        let mut on = shown.contains(part);
        if ui.checkbox(&mut on, part.as_str()).on_hover_text(tr("Alt+click to show only this part.")).changed() {
            let solo = ui.input(|input| input.modifiers.alt);
            let next: Vec<_> = parts.iter().filter(|other| if *other == part { solo || on } else { !solo && shown.contains(other) }).collect();
            let value = if next.len() == parts.len() { serde_json::Value::Null } else { json!(next) };
            app.run("layer.set", json!({"layer": id, "geometryMask": value}));
        }
    }
    ui.separator();
    if ui.add_enabled(layer.geometry_mask.is_some(), egui::Button::new(tr("Show on all parts"))).clicked() {
        app.run("layer.set", json!({"layer": id, "geometryMask": null}));
        ui.close();
    }
    if ui.add_enabled(!shown.is_empty(), egui::Button::new(tr("Exclude all parts"))).clicked() {
        app.run("layer.set", json!({"layer": id, "geometryMask": []}));
    }
    ui.separator();
    if ui.button(tr("Copy geometry mask")).clicked() {
        app.ui.geometry_mask_clipboard = Some(json!(layer.geometry_mask));
        ui.close();
    }
    if ui.add_enabled(app.ui.geometry_mask_clipboard.is_some(), egui::Button::new(tr("Paste geometry mask"))).clicked()
        && let Some(mask) = app.ui.geometry_mask_clipboard.clone()
        && app.run("layer.set", json!({"layer": id, "geometryMask": mask})).is_some()
    {
        ui.close();
    }
}

/// What the edits of one row say, by kind.
struct RowEdits {
    key: LayerRowKey<LayerKey>,
    modes: Vec<EditEvent<String>>,
    opacities: Vec<EditEvent<f64>>,
}

/// Applies the pass's edits of the blend pairs; a gesture's `Begin`, `Update`s and `Commit` are one undo step.
pub(crate) fn apply(app: &mut TextureCraftApp, ctx: &egui::Context, edits: Vec<(LayerRowKey<LayerKey>, LayerPropertyEdit)>) {
    let mut rows: Vec<RowEdits> = Vec::new();
    for (key, edit) in edits {
        let at = match rows.iter().position(|row| row.key == key) {
            Some(at) => at,
            None => {
                rows.push(RowEdits { key, modes: Vec::new(), opacities: Vec::new() });
                rows.len() - 1
            }
        };
        match edit {
            LayerPropertyEdit::Blend(event) => rows[at].modes.push(event),
            LayerPropertyEdit::Opacity(event) => rows[at].opacities.push(event),
            _ => {}
        }
    }
    for row in rows {
        for (value, merge) in merged(ctx, &row.modes) {
            if let Some(mode) = BlendMode::parse(&value) {
                send(app, &row.key, json!({"mode": format!("{mode:?}"), "merge": merge}));
            }
        }
        for (percent, merge) in merged(ctx, &row.opacities) {
            send(app, &row.key, json!({"opacity": (percent / 100.0).clamp(0.0, 1.0), "merge": merge}));
        }
    }
}

/// Runs the blend change `change` on the layer or effect of `key`.
fn send(app: &mut TextureCraftApp, key: &LayerRowKey<LayerKey>, mut change: serde_json::Value) {
    let (command, mut params) = match key {
        LayerRowKey::Layer(id) => ("layer.blend", json!({"layer": id.0.0, "channel": app.ui.layer_channel.id()})),
        LayerRowKey::Effects(..) | LayerRowKey::MaskEffects(..) => {
            let Some((effect, in_mask)) = effect_of(app, key) else { return };
            let params = json!({"effect": effect.id.0, "channel": effect_channel(app, in_mask).map(Channel::id)});
            if let Some(mode) = change.as_object_mut().and_then(|object| object.remove("mode")) {
                change["blend"] = mode;
            }
            ("effect.set", params)
        }
        _ => return,
    };
    if let (Some(into), Some(from)) = (params.as_object_mut(), change.as_object()) {
        into.extend(from.clone());
    }
    app.run(command, params);
}
