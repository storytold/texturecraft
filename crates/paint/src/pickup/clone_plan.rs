use std::collections::BTreeMap;

use texturecraft_compose::PixelStore;
use texturecraft_core::{BlendMode, Channel, ChannelKind, LayerId, LayerKind, Project, project::MAX_DEPTH};

/// A bounded preorder traversal of the visible rows drawing the selected paint
pub struct ClonePlan {
    pub(super) target: LayerId,
    pub(super) modes: BTreeMap<Channel, BlendMode>,
    pub(super) effect: Option<LayerId>,
    pub(super) first_root: usize,
    pub(super) rows: Vec<(LayerId, usize)>,
}

impl ClonePlan {
    /// Check folder fan-out before building the composite source or allocating masks
    pub fn new(
        project: &Project,
        pixels: &PixelStore,
        ts: usize,
        target: LayerId,
        destination: LayerId,
        channels: impl Iterator<Item = Channel>,
    ) -> Result<Option<Self>, &'static str> {
        // Count visible instance expansion even in branches that never reach the selected paint
        const MAX_VISITS: usize = 4096;
        let Some(layer) = project.content_layer(target) else { return Ok(None) };
        let effect = (destination != layer.id).then_some(destination);
        let mut modes = BTreeMap::new();
        for channel in channels {
            let Some(blend) = layer.blend(channel) else { continue };
            if blend.opacity <= 0.0 {
                continue;
            }

            if matches!(blend.mode, BlendMode::LinearDodge | BlendMode::Multiply)
                || (blend.mode == BlendMode::NormalMapDetail && channel.kind() == ChannelKind::NormalMap)
                || (effect.is_some() && blend.mode == BlendMode::Normal)
            {
                modes.insert(channel, blend.mode);
            }
        }

        if modes.is_empty() {
            return Ok(None);
        }

        let mut plan = Self { target, modes, effect, first_root: 0, rows: Vec::new() };
        let mut remaining = MAX_VISITS;
        if let Some(set) = project.texture_sets.get(ts) {
            for (index, root) in set.stack.iter().enumerate() {
                let found = plan.visit(project, std::slice::from_ref(root), (layer.id, pixels), 0, false, &mut remaining)?;

                // Leave whole roots below the first affected draw to the compositor
                if !found && plan.first_root == index {
                    plan.rows.clear();
                    plan.first_root += 1;
                }

                if plan.rows.len() > Self::MAX_STEPS {
                    return Err(Self::TOO_COMPLEX);
                }
            }
        }

        Ok((!plan.rows.is_empty()).then_some(plan))
    }

    const MAX_STEPS: usize = 128;
    const TOO_COMPLEX: &str = "Too many rows for composite Clone. Hide some layers or instances before cloning.";

    fn visit(
        &mut self,
        project: &Project,
        rows: &[LayerId],
        (source, pixels): (LayerId, &PixelStore),
        depth: usize,
        instanced: bool,
        remaining: &mut usize,
    ) -> Result<bool, &'static str> {
        if depth > MAX_DEPTH {
            return Ok(false);
        }

        let mut found = false;
        for &id in rows {
            let Some(row) = project.layers.get(&id).filter(|row| row.visible) else { continue };
            let Some(layer) = project.content_layer(id) else { continue };
            let linked = instanced || layer.id != id;
            if linked {
                *remaining = remaining.checked_sub(1).ok_or(Self::TOO_COMPLEX)?;
            }

            if row.geometry_mask.as_ref().is_some_and(Vec::is_empty)
                || !self.modes.keys().any(|&channel| layer.blend(channel).is_some_and(|blend| blend.mode != BlendMode::Disable && blend.opacity > 0.0))
            {
                continue;
            }

            if !layer.is_group() {
                // An empty paint layer has no fixed sample, but its anchors may feed later rows
                if layer.id != source
                    && matches!(layer.kind, LayerKind::Paint)
                    && layer.content_effects.is_empty()
                    && project.layers.get(&project.mask_owner(id)).and_then(|owner| owner.mask.as_ref()).is_none_or(|mask| mask.effects.is_empty())
                    && self.modes.keys().all(|&channel| pixels.layer(layer.id, channel).is_none())
                {
                    continue;
                }

                found |= layer.id == source;
                self.rows.push((id, 0));
            } else {
                let start = self.rows.len();
                self.rows.push((id, 0));
                found |= self.visit(project, layer.children(), (source, pixels), depth + 1, linked, remaining)?;

                // The span keeps the folder boundary without duplicating every path
                let children = self.rows.len() - start - 1;
                if children == 0 {
                    self.rows.pop();
                } else if let Some((_, span)) = self.rows.get_mut(start) {
                    *span = children;
                }
            }
        }

        Ok(found)
    }
}
