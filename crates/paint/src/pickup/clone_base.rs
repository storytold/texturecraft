use std::collections::{BTreeMap, BTreeSet};

use texturecraft_compose::Composite;
use texturecraft_core::{BlendMode, Channel, LayerId, LayerKind, blend::rnm};
use texturecraft_geom::UvGBuffer;
use texturecraft_texel::TILE;

use super::{Pickup, PickupSnapshot};

/// The frozen stack under a composite clone's destination, evaluated once per touched tile
#[derive(Clone, Debug)]
pub(super) struct CloneBase {
    snapshot: PickupSnapshot,
    modes: BTreeMap<Channel, BlendMode>,
    loaded: BTreeSet<(u32, u32)>,
    output: Composite,
}

impl CloneBase {
    pub(super) fn below(mut snapshot: PickupSnapshot, target: LayerId, pickup: &Pickup) -> Option<Self> {
        let project = &mut snapshot.project;

        // An instance draws its source's blends at the selected row's position
        let layer = project.content_layer(target)?;
        let mut modes = BTreeMap::new();
        for &channel in pickup.values.keys() {
            let mode = layer.blend(channel)?.mode;
            match (channel, mode) {
                (Channel::Height, BlendMode::LinearDodge)
                | (Channel::AmbientOcclusion, BlendMode::Multiply)
                | (Channel::Normal, BlendMode::NormalMapDetail) => {
                    modes.insert(channel, mode);
                }
                _ => {}
            }
        }
        if modes.is_empty() {
            return None;
        }

        // Keep only lower siblings and the path through the containing folders
        let mut current = target;
        loop {
            let (ts, parent, index) = project.locate(current)?;
            let end = index + usize::from(current != target);
            if let Some(parent) = parent {
                let LayerKind::Group { children, .. } = &mut project.layers.get_mut(&parent)?.kind else { return None };
                children.truncate(end);
                current = parent;
            } else {
                project.texture_sets.get_mut(ts)?.stack.truncate(end);
                break;
            }
        }

        // An empty stack has neutral channel defaults and needs no second lookup
        let stack = &project.texture_sets.get(snapshot.ts)?.stack;
        if stack.iter().all(|id| {
            project.layers.get(id).is_none_or(|layer| {
                !layer.visible
                    || (matches!(layer.kind, LayerKind::Paint)
                        && layer.content_effects.is_empty()
                        && modes.keys().all(|&channel| snapshot.pixels.layer(*id, channel).is_none()))
            })
        }) {
            return None;
        }

        let channels = modes.keys().copied().collect::<Vec<_>>();
        let output = Composite::with_size(&channels, pickup.gbuf.width, pickup.gbuf.height);
        Some(Self { snapshot, modes, output, loaded: BTreeSet::new() })
    }

    pub(super) fn load(&mut self, gbuf: &UvGBuffer, texels: &[(u32, u32, f32)]) {
        let mut missing = Vec::new();
        for &(x, y, alpha) in texels {
            let tile = (x / TILE, y / TILE);
            if alpha > 0.0 && self.loaded.insert(tile) {
                missing.push(tile);
            }
        }
        if !missing.is_empty()
            && let Some(inputs) = self.snapshot.inputs(gbuf)
        {
            texturecraft_compose::composite_tiles(&inputs, &mut self.output, &missing);
        }
    }

    pub(super) fn paint(&self, channel: Channel, x: u32, y: u32, sample: [f32; 3]) -> [f32; 3] {
        let Some(mode) = self.modes.get(&channel) else { return sample };
        let under = self.output.value(channel, x, y);
        match mode {
            BlendMode::LinearDodge => [(sample[0] - under[0]).clamp(-1.0, 1.0); 3],
            BlendMode::Multiply if under[0] > 0.0 => [(sample[0] / under[0]).min(1.0); 3],
            BlendMode::Multiply => [1.0; 3],

            // Undo the base normal's rotation by reversing its tangent components
            BlendMode::NormalMapDetail => rnm([1.0 - under[0], 1.0 - under[1], under[2]], sample),
            _ => sample,
        }
    }
}
