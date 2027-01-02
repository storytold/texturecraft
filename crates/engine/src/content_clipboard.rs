//! Copy paint and content effects without replacing the destination layer.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};
use texturecraft_compose::PaintTarget;
use texturecraft_core::{Channel, Effect, EffectKind, LayerId, LayerKind, Project, Source};

use crate::commands::{CommandSpec, layer_param};
use crate::layer_ops::{empty_texel, fit};
use crate::mask_cmds::anchor_source;
use crate::{EngineError, Result, Session, cmd};

pub(crate) struct ContentClipboard {
    from: LayerId,
    effects: Vec<Effect>,
    anchors: BTreeMap<LayerId, (LayerId, Effect)>,
    uv_tiles: Vec<u32>,
    tile_resolutions: BTreeMap<u32, u32>,
    size: (u32, u32),
    // Replay transfer reads only rasters and recordings. Resources hold the original image bytes for comparison
    paint: crate::session::Document,
}

fn anchors_read(effect: &Effect) -> impl Iterator<Item = (LayerId, Channel)> + '_ {
    effect.kind.anchors_read().into_iter().chain(effect.inputs.values().filter_map(|source| match source {
        Source::Anchor { anchor, channel, .. } => Some((*anchor, *channel)),
        _ => None,
    }))
}

fn images_read(effect: &Effect) -> impl Iterator<Item = String> + '_ {
    effect.images_read().map(str::to_owned).chain(crate::path_tool::path_images(&effect.kind))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("layer.copyContent", "Copy paint and effects only", ["Layers"], None, "{layer?}", can_copy, copy),
        cmd!("layer.pasteContent", "Paste paint and effects only", ["Layers"], None, "{layer?}", can_paste, paste),
    ]
}

impl Session {
    /// Whether a copy of paint and content effects is available to paste.
    pub fn has_copied_layer_content(&self) -> bool {
        self.content_clipboard.is_some()
    }

    /// Whether this layer can be copied without dropping a source relationship.
    pub fn check_copy_layer_content(&self, id: LayerId) -> Result<()> {
        let layer = self.doc.project.layer(id)?;
        if !matches!(layer.kind, LayerKind::Paint | LayerKind::Fill(_)) {
            return Err(EngineError::Other("only independent paint and fill layers support content copying".into()));
        }
        Ok(())
    }
    /// Check readers that will remain after replacing the layer's content.
    pub fn check_replace_content_anchors(&self, id: LayerId) -> Result<()> {
        let target = self.doc.project.layer(id)?;
        for anchor in target.content_effects.iter().filter(|effect| matches!(effect.kind, EffectKind::Anchor)) {
            if self.doc.project.layers.values().any(|layer| {
                let fill_reads = match &layer.kind {
                    LayerKind::Fill(fill) => fill.sources.values().any(|source| source.reads_anchor(Some(anchor.id))),
                    _ => false,
                };
                let retained_content_reads = layer.id != id && layer.content_effects.iter().any(|effect| effect.reads(Some(anchor.id)));
                let mask_reads = layer.mask.iter().flat_map(|mask| &mask.effects).any(|effect| effect.reads(Some(anchor.id)));
                fill_reads || retained_content_reads || mask_reads
            }) {
                return Err(EngineError::Other("destination anchor is still read by the project".into()));
            }
        }
        Ok(())
    }
}

fn can_copy(s: &Session) -> std::result::Result<(), String> {
    let id = s.selected_layer().ok_or("no layer selected")?;
    s.check_copy_layer_content(id).map_err(|error| error.to_string())
}

fn can_paste(s: &Session) -> std::result::Result<(), String> {
    if s.content_clipboard.is_none() {
        return Err("no layer content is copied".into());
    }
    let layer = s.selected_layer().ok_or("select a paint or fill layer")?;
    if !s.doc.project.layer(layer).is_ok_and(|layer| matches!(layer.kind, LayerKind::Paint | LayerKind::Fill(_))) {
        return Err("select an independent paint or fill layer".into());
    }
    Ok(())
}

fn copy(s: &mut Session, p: &Value) -> Result<Value> {
    let id = layer_param(s, "layer.copyContent", p)?;
    s.check_copy_layer_content(id)?;
    let (set, _, _) = s.doc.project.locate(id).ok_or_else(|| EngineError::Other("copied layer was not in a stack".into()))?;
    let texture_set = s.doc.project.texture_set(set)?;
    let effects = s.doc.project.layer(id)?.content_effects.clone();

    let mut paint = crate::session::Document {
        project: Project::new("", ""),
        pixels: Default::default(),
        stroke_replays: Default::default(),
        baked: Default::default(),
        bake_paint: Default::default(),
        resources: Default::default(),
        bake_meshes: Default::default(),
        painted_regions: Default::default(),
    };
    for owner in std::iter::once(id).chain(effects.iter().map(|effect| effect.id)) {
        for channel in Channel::ALL {
            if let Some(image) = s.doc.pixels.layer(owner, channel) {
                paint.pixels.layers.insert((owner, channel), image.clone());
            }
        }
        let target = PaintTarget::Layer(owner);
        paint.stroke_replays.copy_target(&s.doc, target, target, &paint.pixels, &s.mesh, texture_set.material);
    }

    for name in effects.iter().flat_map(images_read) {
        if let Some(bytes) = s.doc.resources.get(&name) {
            paint.resources.insert(name, Arc::clone(bytes));
        }
    }

    let mut anchors = BTreeMap::new();
    for (anchor, _) in effects.iter().flat_map(anchors_read) {
        if let Some((owner, effect)) = s.doc.project.effect(anchor) {
            anchors.entry(anchor).or_insert_with(|| (owner, effect.clone()));
        }
    }

    s.content_clipboard = Some(Arc::new(ContentClipboard {
        from: id,
        effects,
        anchors,
        uv_tiles: texture_set.uv_tiles.clone(),
        tile_resolutions: texture_set.tile_resolutions.clone(),
        size: texture_set.size(),
        paint,
    }));
    Ok(json!({"copied": id.0}))
}

fn paste(s: &mut Session, p: &Value) -> Result<Value> {
    if s.path_draft.is_some() {
        return Err(EngineError::Other("finish or cancel the path being placed before pasting content".into()));
    }
    if s.stroke_active() {
        return Err(EngineError::Other("finish the active stroke before pasting content".into()));
    }
    let id = layer_param(s, "layer.pasteContent", p)?;
    let source = s.content_clipboard.clone().ok_or_else(|| EngineError::Other("no layer content is copied".into()))?;
    let target = s.doc.project.layer(id)?;
    if !matches!(target.kind, LayerKind::Paint | LayerKind::Fill(_)) {
        return Err(EngineError::Other("paste requires an independent paint or fill layer".into()));
    }
    s.check_replace_content_anchors(id)?;
    let from = source.from;
    let effects = &source.effects;

    for name in effects.iter().flat_map(images_read) {
        let original = source.paint.resources.get(&name);
        let current = s.doc.resources.get(&name);
        if !s.images.contains_key(&name) || original.is_none() || original != current {
            return Err(EngineError::Other(format!("content effect image '{name}' is missing or has changed")));
        }
    }

    // Anchor readers must be on a higher layer in the same texture set.
    // Copying an anchor does not redirect readers of its original.
    for effect in effects {
        for (anchor, channel) in anchors_read(effect) {
            if target.content_effects.iter().any(|effect| effect.id == anchor) {
                return Err(EngineError::Other("paste would remove an anchor used by the copied content".into()));
            }
            let original = source.anchors.get(&anchor);
            let current = s.doc.project.effect(anchor);
            if !matches!((original, current), (Some((old_owner, old)), Some((owner, effect))) if *old_owner == owner && old == effect) {
                return Err(EngineError::Other("the copied content's anchor is missing or has changed".into()));
            }
            anchor_source(s, "layer.pasteContent", id, anchor, channel)?;
        }
    }
    if matches!(target.kind, LayerKind::Fill(_)) && Channel::ALL.into_iter().any(|channel| source.paint.pixels.layer(from, channel).is_some()) {
        return Err(EngineError::Other("paint cannot be pasted into a fill layer without changing its source".into()));
    }
    let (set, _, _) = s.doc.project.locate(id).ok_or_else(|| EngineError::Other("target is no longer in a stack".into()))?;
    let texture_set = s.doc.project.texture_set(set)?;
    let size = texture_set.size();
    let material = texture_set.material;
    let channels = texture_set.channel_list();
    if (!source.uv_tiles.is_empty() || !texture_set.uv_tiles.is_empty())
        && (source.uv_tiles != texture_set.uv_tiles || source.tile_resolutions != texture_set.tile_resolutions || source.size != size)
    {
        return Err(EngineError::Other("content cannot be transferred between different UV tile layouts".into()));
    }
    for owner in std::iter::once(from).chain(effects.iter().map(|effect| effect.id)) {
        if Channel::ALL.into_iter().any(|channel| !channels.contains(&channel) && source.paint.pixels.layer(owner, channel).is_some()) {
            return Err(EngineError::Other("destination lacks a painted channel".into()));
        }
    }
    // A fill's authored source and projection belong to the layer, outside its content effects.
    let stop_path_edit = s.tool.path.editing.is_some_and(|(effect, _)| target.content_effects.iter().any(|old| old.id == effect));
    let selected_removed = s.selected_layer() == Some(id)
        && match s.target {
            crate::session::StackTarget::Effect(effect) => target.content_effects.iter().any(|old| old.id == effect),
            _ => false,
        };
    s.edit("Paste paint and effects", |s| {
        let old_effects = s.doc.project.layer(id)?.content_effects.clone();
        for owner in std::iter::once(id).chain(old_effects.iter().map(|effect| effect.id)) {
            for channel in Channel::ALL {
                s.doc.pixels.layers.remove(&(owner, channel));
            }
        }
        let mut copied_effects = Vec::new();
        let mut pairs = vec![(from, id)];
        for effect in effects {
            let mut effect = effect.clone();
            let old = effect.id;
            effect.id = s.doc.project.alloc_id();
            pairs.push((old, effect.id));
            copied_effects.push(effect);
        }
        s.doc.project.layer_mut(id)?.content_effects = copied_effects;
        for (old, new) in pairs {
            for &channel in &channels {
                if let Some(image) = source.paint.pixels.layer(old, channel) {
                    s.doc.pixels.layers.insert((new, channel), fit(image, size, &empty_texel(channel)));
                }
            }
            s.doc.stroke_replays.copy_target(&source.paint, PaintTarget::Layer(old), PaintTarget::Layer(new), &s.doc.pixels, &s.mesh, material);
        }
        Ok(())
    })?;
    if selected_removed {
        s.target = crate::session::StackTarget::Content;
    }
    if stop_path_edit {
        s.stop_path_edit();
    }
    Ok(json!({"layer": id.0}))
}

#[cfg(test)]
mod tests {
    use texturecraft_geom::primitives;
    use texturecraft_texel::TileImage;

    use super::*;

    #[test]
    fn copy_retains_only_content_paint_and_referenced_images() {
        let mut session = Session::new_project("Clipboard", primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
        let add = |session: &mut Session| LayerId(crate::execute(session, "layer.add.paint", &Value::Null).unwrap()["layer"].as_u64().unwrap());
        let other = add(&mut session);
        let source = add(&mut session);
        crate::execute(&mut session, "effect.add.paint", &json!({"layer": source.0, "target": "content"})).unwrap();
        let effect = &mut session.doc.project.layer_mut(source).unwrap().content_effects[0];
        effect.inputs.insert("test".into(), Source::image("used"));
        let paint_effect = effect.id;
        for owner in [source, paint_effect, other] {
            let mut image = TileImage::new(128, 128, 4);
            image.set(1, 2, &[65535, 0, 0, 65535]);
            session.doc.pixels.layers.insert((owner, Channel::BaseColor), image);
        }
        session.doc.resources.insert("used".into(), Arc::new(vec![1]));
        session.doc.resources.insert("unrelated".into(), Arc::new(vec![2]));

        copy(&mut session, &json!({"layer": source.0})).unwrap();

        let paint = &session.content_clipboard.as_ref().unwrap().paint;
        assert_eq!(paint.pixels.layers.len(), 2);
        assert!(paint.pixels.layer(source, Channel::BaseColor).is_some());
        assert!(paint.pixels.layer(paint_effect, Channel::BaseColor).is_some());
        assert!(paint.pixels.layer(other, Channel::BaseColor).is_none());
        assert!(paint.project.layers.is_empty());
        assert_eq!(paint.resources.len(), 1);
        assert!(Arc::ptr_eq(&paint.resources["used"], &session.doc.resources["used"]));
    }
}
