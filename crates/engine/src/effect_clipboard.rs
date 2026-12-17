//! Copy and paste effects between layers, masks and texture sets. The clipboard is the layer
//! clipboard: it holds a layer or an effect.

use serde_json::{Value, json};
use texturecraft_core::{EffectKind, LayerId, Mask, MaskBackground};

use crate::commands::{CommandSpec, bad, has_layer, layer_param, strp};
use crate::layer_ops::{empty_texel, fit};
use crate::mask_cmds::{anchor_source, content_target};
use crate::session::StackTarget;
use crate::{EngineError, Result, Session, cmd};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("effect.copy", "Copy effect", [], None, "{effect?: one effect (default: selected effects)}", has_layer, copy),
        cmd!("effect.cut", "Cut effect", [], None, "{effect?: one effect (default: selected effects)}", has_layer, cut),
        cmd!(
            "effect.paste",
            "Paste effect",
            [],
            None,
            "{layer?, target?: mask|content (default: the selection's stack)} → {effect} — above the selected effect, or on top of the stack",
            can_paste,
            paste
        ),
    ]
}

/// The copied effect, if the clipboard holds one.
pub fn clipboard_effect(s: &Session) -> Option<LayerId> {
    s.clipboard.as_ref().and_then(|(doc, id)| doc.project.effect(*id).map(|_| *id))
}

/// The content thumbnail requests content explicitly, so every effect must be compatible.
pub fn can_paste_on_content(s: &Session) -> bool {
    let Some((doc, first)) = &s.clipboard else { return false };
    std::iter::once(first).chain(&s.clipboard_rest).all(|id| doc.project.effect(*id).is_some_and(|(_, effect)| effect.kind.content_only() != Some(false)))
}

fn can_paste(s: &Session) -> std::result::Result<(), String> {
    match clipboard_effect(s) {
        Some(_) if s.selected_layer().is_some() => Ok(()),
        Some(_) => Err("select a layer to paste the effect on".into()),
        None => Err("the clipboard holds no effect".into()),
    }
}

fn copy(s: &mut Session, p: &Value) -> Result<Value> {
    let ids = crate::effect_selection::batch(s, p, "effect.copy")?;
    let Some((&first, rest)) = ids.split_first() else { return Err(bad("effect.copy", "no effect selected")) };
    s.store_clipboard(s.doc.clone(), first, rest);
    Ok(json!({ "copied": first.0 }))
}

fn cut(s: &mut Session, p: &Value) -> Result<Value> {
    let ids = crate::effect_selection::batch(s, p, "effect.cut")?;
    let Some((&first, rest)) = ids.split_first() else { return Err(bad("effect.cut", "no effect selected")) };
    let snapshot = s.doc.clone();
    crate::execute(s, "effect.remove", p)?;
    s.store_clipboard(snapshot, first, rest);
    Ok(json!({ "cut": first.0 }))
}

fn paste(session: &mut Session, params: &Value) -> Result<Value> {
    const CMD: &str = "effect.paste";
    let (copied, first) = session.clipboard.clone().ok_or_else(|| bad(CMD, "the clipboard holds no effect"))?;
    let effects = std::iter::once(first)
        .chain(session.clipboard_rest.iter().copied())
        .map(|id| copied.project.effect(id).map(|(_, effect)| effect).ok_or_else(|| bad(CMD, "the clipboard holds no effect")))
        .collect::<Result<Vec<_>>>()?;
    let layer = layer_param(session, CMD, params)?;

    // The selected effect's stack, or the content or mask the selection targets
    let selected = match session.target {
        StackTarget::Effect(_) if session.selected_layer() == Some(layer) => session.selected_effects().last().copied(),
        _ => None,
    };
    let in_content = |session: &Session, effect_id: LayerId| {
        let owner = session.doc.project.effect(effect_id).and_then(|(owner, _)| session.doc.project.layers.get(&owner));
        owner.is_some_and(|owner| owner.content_effects.iter().any(|effect| effect.id == effect_id))
    };
    let asked = strp(params, "target").is_some();
    let content = match selected {
        _ if asked => content_target(params, CMD)?,
        Some(selected) => in_content(session, selected),
        None => session.target == StackTarget::Content && session.selected_layer() == Some(layer),
    };

    // Effects that fit one stack only go there, unless another was asked for
    let mut required = asked.then_some(content);
    for effect in &effects {
        if let Some(only) = effect.kind.content_only() {
            if required.is_some_and(|target| target != only) {
                return Err(bad(CMD, format!("{} effects go on the {}", effect.kind.name(), if only { "layer content" } else { "mask" })));
            }
            required = Some(only);
        }
    }
    let content = required.unwrap_or(content);

    // An instance's content and (unless it has its own) mask belong to its source
    let owner = if content { session.doc.project.content_layer(layer).map_or(layer, |source| source.id) } else { session.doc.project.mask_owner(layer) };
    let owner_layer = session.doc.project.layer(owner)?;
    if content && owner_layer.is_group() {
        return Err(EngineError::Other(format!("\"{}\" is a folder: content effects go on paint and fill layers", owner_layer.name)));
    }

    // Each anchor point the effect reads must be below its new layer
    for (anchor, channel) in effects.iter().flat_map(|effect| effect.kind.anchors_read()) {
        anchor_source(session, CMD, owner, anchor, channel)?;
    }

    let (set, _, _) = session.doc.project.locate(owner).ok_or_else(|| bad(CMD, "the layer is not in a stack"))?;
    let (size, channels) = session.doc.project.texture_set(set).map(|texture_set| (texture_set.size(), texture_set.channel_list()))?;
    let pasted = session.edit("Paste effect", |session| {
        let ids: Vec<_> = effects.iter().map(|_| session.doc.project.alloc_id()).collect();
        let owner_layer = session.doc.project.layer_mut(owner)?;
        let stack = if content {
            &mut owner_layer.content_effects
        } else {
            let black = effects.iter().any(|effect| matches!(effect.kind, EffectKind::Generator(_) | EffectKind::Fill { .. }));
            let background = if black { MaskBackground::Black } else { MaskBackground::White };
            &mut owner_layer.mask.get_or_insert_with(|| Mask::new(background)).effects
        };
        let index = selected.and_then(|selected| stack.iter().position(|effect| effect.id == selected)).map_or(stack.len(), |position| position + 1);
        let mut block = Vec::new();
        for (&effect, &pasted) in effects.iter().zip(&ids) {
            block.push(texturecraft_core::Effect { id: pasted, ..effect.clone() });
            if let Some(image) = copied.pixels.masks.get(&effect.id).filter(|_| !content) {
                session.doc.pixels.masks.insert(pasted, fit(image, size, &[0, 0]));
            }
            for channel in channels.iter().copied().filter(|_| content) {
                if let Some(image) = copied.pixels.layer(effect.id, channel) {
                    session.doc.pixels.layers.insert((pasted, channel), fit(image, size, &empty_texel(channel)));
                }
            }
        }
        stack.splice(index..index, block);
        Ok(ids)
    })?;
    let active = pasted.last().copied().ok_or_else(|| bad(CMD, "no effect pasted"))?;
    if let Some((layer_set, _, _)) = session.doc.project.locate(layer) {
        session.select_one(layer_set, layer);
        if layer_set == session.ts() {
            session.pick_effects(active, active, pasted.clone());
        }
    }
    Ok(json!({ "effect": active.0, "effects": crate::layer_selection::ids_json(&pasted) }))
}
