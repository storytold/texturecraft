use std::collections::BTreeMap;

use texturecraft_core::{BlendMode, Channel, ChannelBlend, HeightMask, LayerId};
use texturecraft_texel::{TileImage, from_u16};

use super::PickupSnapshot;

/// Shared paint, a fixed layer over it or a folder enclosing the following draws
#[derive(Clone, Debug)]
pub(super) struct Draw {
    pub id: LayerId,
    pub children: usize,
    pub masked: bool,
    pub height_mask: HeightMask,
    pub fixed: bool,
    pub blends: BTreeMap<Channel, ChannelBlend>,
    pub sample: Option<(BlendMode, [f32; 3])>,
    hidden: Vec<std::ops::Range<u32>>,
    mask: f32,
    weight: f32,
}

impl Draw {
    pub fn new(snapshot: &PickupSnapshot, id: LayerId, children: usize, source: LayerId, modes: &BTreeMap<Channel, BlendMode>) -> Option<Self> {
        let project = &snapshot.project;
        let layer = project.content_layer(id)?;
        let fixed = children == 0 && layer.id != source;

        // A fixed layer already includes geometry and mask coverage in its flattened pixels
        let masked = !fixed && project.layers.get(&project.mask_owner(id))?.mask.as_ref().is_some_and(|mask| mask.enabled);
        let mut hidden = Vec::new();
        if let Some(parts) = &project.layers.get(&id)?.geometry_mask {
            for part in &snapshot.mesh.submeshes {
                if !parts.contains(&part.name) {
                    hidden.push(part.start..part.start.saturating_add(part.count));
                }
            }
        }

        let blends = modes
            .keys()
            .filter_map(|&channel| {
                let blend = layer.blend(channel).filter(|blend| blend.mode != BlendMode::Disable && blend.opacity > 0.0)?;
                Some((channel, blend))
            })
            .collect();

        Some(Self { id, children, masked, height_mask: layer.height_mask, fixed, blends, sample: None, hidden, mask: 1.0, weight: 1.0 })
    }

    /// Whether the draw shows its paint on every texel at full strength in all of `channels`
    pub fn is_plain<'a>(&self, mut channels: impl Iterator<Item = &'a Channel>) -> bool {
        self.children == 0
            && !self.fixed
            && !self.masked
            && self.hidden.is_empty()
            && channels.all(|channel| self.blends.get(channel).is_some_and(|blend| blend.opacity >= 1.0))
    }

    pub fn prepare(&mut self, mask: Option<&TileImage>, index: Option<u32>, x: u32, y: u32) {
        self.mask =
            if index.is_some_and(|i| self.hidden.iter().any(|part| part.contains(&i))) { 0.0 } else { mask.map_or(1.0, |mask| from_u16(mask.get(x, y)[0])) };
    }

    pub fn channel(&mut self, channel: Channel, coverage: f32, fixed: Option<([f32; 3], f32)>) {
        self.sample = None;
        self.weight = 0.0;
        let Some(blend) = self.blends.get(&channel) else { return };
        let opacity = blend.opacity.clamp(0.0, 1.0);
        self.weight = if let Some((value, alpha)) = fixed {
            self.sample = Some((blend.mode, value));
            opacity * alpha
        } else if self.children == 0 {
            opacity * coverage
        } else {
            opacity
        };
    }

    /// Mask clamp heights and the turning point of the unclamped Add or Multiply response
    pub fn height_knots(&self, mode: BlendMode) -> Option<[f32; 3]> {
        if self.fixed || self.children > 0 || !self.height_mask.enabled {
            return None;
        }

        let slope = self.height_mask.contrast * 4.0 * self.mask * (1.0 - self.mask);
        if slope <= 0.0 {
            return None;
        }

        let start = -self.height_mask.offset - self.mask / slope;
        let neutral = if mode == BlendMode::Multiply { 1.0 } else { 0.0 };
        Some([start, (start + neutral) * 0.5, start + slope.recip()])
    }

    /// Apply a folder's mask and opacity once, after all its children have drawn
    pub fn apply<T: Copy>(mut draws: &[Self], mut base: T, height: f32, paint: &impl Fn(T, &Self) -> T, mix: &impl Fn(T, T, f32) -> T) -> T {
        while let Some((draw, rest)) = draws.split_first() {
            let Some((children, next)) = rest.split_at_checked(draw.children) else { break };
            draws = next;
            let mask = if draw.fixed { 1.0 } else { draw.height_mask.apply(draw.mask, if children.is_empty() { height } else { 0.0 }) };
            let weight = draw.weight * mask;
            if weight > 0.0 {
                let inner = if children.is_empty() { paint(base, draw) } else { Self::apply(children, base, height, paint, mix) };
                base = mix(base, inner, weight);
            }
        }

        base
    }
}
