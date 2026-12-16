use std::collections::BTreeMap;

use texturecraft_core::{BlendMode, Channel, ChannelKind, LayerId, Project, project::MAX_DEPTH};

/// A bounded preorder traversal of the visible rows drawing the selected paint
pub struct ClonePlan {
    pub(super) target: LayerId,
    pub(super) modes: BTreeMap<Channel, BlendMode>,
    pub(super) effect: Option<LayerId>,
    pub(super) rows: Vec<(LayerId, usize)>,
}

impl ClonePlan {
    /// Check folder fan-out before building the composite source or allocating masks
    pub fn new(
        project: &Project,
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

        let mut plan = Self { target, modes, effect, rows: Vec::new() };
        if let Some(set) = project.texture_sets.get(ts) {
            let mut remaining = MAX_VISITS;
            plan.visit(project, &set.stack, layer.id, 0, false, &mut remaining)?;
        }

        Ok((!plan.rows.is_empty()).then_some(plan))
    }

    fn visit(
        &mut self,
        project: &Project,
        rows: &[LayerId],
        source: LayerId,
        depth: usize,
        instanced: bool,
        remaining: &mut usize,
    ) -> Result<(), &'static str> {
        // Each candidate in the inverse replays these draws and their enclosing folders
        const MAX_STEPS: usize = 128;
        const TOO_COMPLEX: &str = "Too many linked rows for composite Clone. Hide some instances before cloning.";
        if depth > MAX_DEPTH {
            return Ok(());
        }

        for &id in rows {
            if !project.layers.get(&id).is_some_and(|row| row.visible) {
                continue;
            }

            let Some(layer) = project.content_layer(id) else { continue };
            let linked = instanced || layer.id != id;
            if linked {
                *remaining = remaining.checked_sub(1).ok_or(TOO_COMPLEX)?;
            }

            if layer.id == source {
                if self.rows.len() >= MAX_STEPS {
                    return Err(TOO_COMPLEX);
                }

                self.rows.push((id, 0));
            } else if !layer.children().is_empty() {
                let start = self.rows.len();
                self.rows.push((id, 0));
                self.visit(project, layer.children(), source, depth + 1, linked, remaining)?;

                // The span keeps the folder boundary without duplicating every path
                let children = self.rows.len() - start - 1;
                if children == 0 {
                    self.rows.pop();
                } else if let Some((_, span)) = self.rows.get_mut(start) {
                    *span = children;
                }
            }
        }

        Ok(())
    }
}
