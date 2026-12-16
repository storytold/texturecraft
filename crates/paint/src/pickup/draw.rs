use std::collections::BTreeMap;

use texturecraft_core::{BlendMode, Channel, HeightMask, LayerId};
use texturecraft_texel::{TileImage, from_u16};

use super::PickupSnapshot;

/// One use of shared paint or a folder enclosing the following draws
#[derive(Clone, Debug)]
pub(super) struct Draw {
    pub id: LayerId,
    pub children: usize,
    pub masked: bool,
    pub height_mask: HeightMask,
    pub opacity: BTreeMap<Channel, f32>,
    hidden: Vec<std::ops::Range<u32>>,
    mask: f32,
    weight: f32,
}

impl Draw {
    pub fn new(snapshot: &PickupSnapshot, id: LayerId, children: usize, modes: &BTreeMap<Channel, BlendMode>) -> Option<Self> {
        let project = &snapshot.project;
        let layer = project.content_layer(id)?;
        let masked = project.layers.get(&project.mask_owner(id))?.mask.as_ref().is_some_and(|mask| mask.enabled);
        let mut hidden = Vec::new();
        if let Some(parts) = &project.layers.get(&id)?.geometry_mask {
            for part in &snapshot.mesh.submeshes {
                if !parts.contains(&part.name) {
                    hidden.push(part.start..part.start.saturating_add(part.count));
                }
            }
        }

        let opacity = modes
            .keys()
            .map(|&channel| {
                let weight = layer.blend(channel).filter(|b| b.mode != BlendMode::Disable).map_or(0.0, |b| b.opacity.clamp(0.0, 1.0));
                (channel, weight)
            })
            .collect();

        Some(Self { id, children, masked, height_mask: layer.height_mask, opacity, hidden, mask: 1.0, weight: 1.0 })
    }

    pub fn prepare(&mut self, masks: &BTreeMap<LayerId, TileImage>, index: Option<u32>, x: u32, y: u32) {
        self.mask = if index.is_some_and(|i| self.hidden.iter().any(|part| part.contains(&i))) {
            0.0
        } else {
            masks.get(&self.id).map_or(1.0, |mask| from_u16(mask.get(x, y)[0]))
        };
    }

    pub fn channel(&mut self, channel: Channel, coverage: f32) {
        let opacity = self.opacity.get(&channel).copied().unwrap_or_default();
        self.weight = if self.children == 0 { opacity * coverage } else { opacity };
    }

    /// Apply a folder's mask and opacity once, after all its children have drawn
    pub fn apply<T: Copy>(mut draws: &[Self], mut base: T, height: f32, paint: &impl Fn(T) -> T, mix: &impl Fn(T, T, f32) -> T) -> T {
        while let Some((draw, rest)) = draws.split_first() {
            let Some((children, next)) = rest.split_at_checked(draw.children) else { break };
            draws = next;
            let mask = draw.height_mask.apply(draw.mask, if children.is_empty() { height } else { 0.0 });
            let weight = draw.weight * mask;
            if weight > 0.0 {
                let inner = if children.is_empty() { paint(base) } else { Self::apply(children, base, height, paint, mix) };
                base = mix(base, inner, weight);
            }
        }

        base
    }
}
