use std::collections::{BTreeMap, BTreeSet};

use texturecraft_compose::Composite;
use texturecraft_core::{BlendMode, Channel, ChannelKind, LayerId, LayerKind, Project, blend::rnm};
use texturecraft_geom::{UvGBuffer, glam::Vec3};
use texturecraft_texel::{TILE, TileImage, from_u16};

use super::{Pickup, PickupSnapshot};

/// One visible use of the shared paint, including the folders through which it draws
#[derive(Clone, Debug)]
struct Draw {
    masks: Vec<LayerId>,
    hidden: Vec<std::ops::Range<u32>>,
    opacity: BTreeMap<Channel, f32>,
}

impl Draw {
    /// Walk each render path separately: a folder instance draws the source folder's children again
    fn paths(project: &Project, rows: &[LayerId], source: LayerId, path: &mut Vec<LayerId>, draws: &mut Vec<Vec<LayerId>>) {
        if path.len() > texturecraft_core::project::MAX_DEPTH {
            return;
        }
        for &id in rows {
            if !project.layers.get(&id).is_some_and(|row| row.visible) {
                continue;
            }

            let Some(layer) = project.content_layer(id) else { continue };
            path.push(id);
            if layer.id == source {
                draws.push(path.clone());
            } else if !layer.children().is_empty() {
                Self::paths(project, layer.children(), source, path, draws);
            }
            path.pop();
        }
    }

    fn new(snapshot: &PickupSnapshot, path: &[LayerId], modes: &BTreeMap<Channel, BlendMode>) -> Option<Self> {
        let project = &snapshot.project;
        let mut masks = Vec::new();
        let mut hidden = Vec::new();
        let mut opacity: BTreeMap<_, _> = modes.keys().map(|&channel| (channel, 1.0)).collect();
        for &id in path {
            let layer = project.content_layer(id)?;
            for (&channel, weight) in &mut opacity {
                *weight *= layer.blend(channel).filter(|b| b.mode != BlendMode::Disable).map_or(0.0, |b| b.opacity.clamp(0.0, 1.0));
            }
            if project.layers.get(&project.mask_owner(id))?.mask.as_ref().is_some_and(|mask| mask.enabled) {
                masks.push(id);
            }
            if let Some(parts) = &project.layers.get(&id)?.geometry_mask {
                for part in &snapshot.mesh.submeshes {
                    if !parts.contains(&part.name) {
                        hidden.push(part.start..part.start.saturating_add(part.count));
                    }
                }
            }
        }
        Some(Self { masks, hidden, opacity })
    }
}

/// The frozen background under a composite clone, evaluated once per touched tile
#[derive(Clone, Debug)]
pub(super) struct CloneBase {
    snapshot: PickupSnapshot,
    mask_project: Option<Box<Project>>,
    modes: BTreeMap<Channel, BlendMode>,
    draws: Vec<Draw>,
    masks: BTreeMap<LayerId, TileImage>,
    loaded: BTreeSet<(u32, u32)>,
    output: Composite,
}

impl CloneBase {
    pub(super) fn below(mut snapshot: PickupSnapshot, target: LayerId, pickup: &Pickup) -> Option<Self> {
        let project = &snapshot.project;
        let layer = project.content_layer(target)?;
        let source = layer.id;
        let mut modes = BTreeMap::new();
        for &channel in pickup.values.keys() {
            let mode = layer.blend(channel)?.mode;
            if matches!(mode, BlendMode::LinearDodge | BlendMode::Multiply) || (mode == BlendMode::NormalMapDetail && channel.kind() == ChannelKind::NormalMap)
            {
                modes.insert(channel, mode);
            }
        }
        if modes.is_empty() {
            return None;
        }

        // Every instance writes the same pixels as its source. Exclude all those draws
        // from the background and keep their individual mask and opacity contributions
        let stack = &project.texture_sets.get(snapshot.ts)?.stack;
        let mut paths = Vec::new();
        Draw::paths(project, stack, source, &mut Vec::new(), &mut paths);
        if paths.is_empty() {
            return None;
        }
        let draws = paths.iter().map(|path| Draw::new(&snapshot, path, &modes)).collect::<Option<Vec<_>>>()?;

        // Masks need their original stack for anchors, folder placement and neighbourhood filters
        let project = &mut snapshot.project;
        let mask_project = draws.iter().any(|draw| !draw.masks.is_empty()).then(|| Box::new(project.clone()));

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
        for path in paths {
            project.layers.get_mut(path.last()?)?.visible = false;
        }

        let (width, height) = (pickup.gbuf.width, pickup.gbuf.height);
        let mut masks = BTreeMap::new();
        for &id in draws.iter().flat_map(|draw| &draw.masks) {
            masks.entry(id).or_insert_with(|| TileImage::new(width, height, 1));
        }

        // A single unmasked draw over neutral defaults can still take the GPU path
        let stack = &project.texture_sets.get(snapshot.ts)?.stack;
        if let [draw] = &draws[..]
            && masks.is_empty()
            && modes.iter().all(|(channel, mode)| {
                let neutral = if *mode == BlendMode::Multiply { [1.0; 3] } else { [0.0; 3] };
                draw.opacity.get(channel) == Some(&1.0) && (*mode == BlendMode::NormalMapDetail || channel.default_value() == neutral)
            })
            && stack.iter().all(|id| {
                project.layers.get(id).is_none_or(|layer| {
                    !layer.visible
                        || (matches!(layer.kind, LayerKind::Paint)
                            && layer.content_effects.is_empty()
                            && modes.keys().all(|&channel| snapshot.pixels.layer(*id, channel).is_none()))
                })
            })
        {
            return None;
        }

        let channels = modes.keys().copied().collect::<Vec<_>>();
        let output = Composite::with_size(&channels, width, height);
        Some(Self { snapshot, mask_project, modes, draws, masks, output, loaded: BTreeSet::new() })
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
            && let Some(mut inputs) = self.snapshot.inputs(gbuf)
        {
            texturecraft_compose::composite_tiles(&inputs, &mut self.output, &missing);
            if let Some(project) = &self.mask_project {
                inputs.project = project;
            }
            for (&id, image) in &mut self.masks {
                texturecraft_compose::eval::mask_values_into(&inputs, id, &missing, image);
            }
        }
    }

    pub(super) fn paint(&self, gbuf: &UvGBuffer, channel: Channel, x: u32, y: u32, sample: [f32; 3]) -> [f32; 3] {
        let Some(mode) = self.modes.get(&channel) else { return sample };
        let under = self.output.value(channel, x, y);
        let weights = self.draws.iter().map(|draw| {
            if !draw.hidden.is_empty()
                && let Some(tri) = gbuf.tri.get((y * gbuf.width + x) as usize)
                && draw.hidden.iter().any(|part| part.contains(&tri.saturating_mul(3)))
            {
                return 0.0;
            }
            let opacity = draw.opacity.get(&channel).copied().unwrap_or_default();
            draw.masks.iter().filter_map(|id| self.masks.get(id)).fold(opacity, |w, mask| w * from_u16(mask.get(x, y)[0]))
        });
        let weight = weights.clone().sum::<f32>();
        if weight <= f32::EPSILON {
            return sample;
        }

        let min = if channel.kind() == ChannelKind::Signed { -1.0 } else { 0.0 };
        let delta = |i: usize| (sample[i] - under[i]) / weight;
        match mode {
            BlendMode::LinearDodge => std::array::from_fn(|i| delta(i).clamp(min, 1.0)),
            BlendMode::Multiply => std::array::from_fn(|i| {
                if under[i].abs() <= f32::EPSILON {
                    return 1.0;
                }
                if self.draws.len() == 1 {
                    return (1.0 + delta(i) / under[i]).clamp(min, 1.0);
                }

                // Repeated Multiply draws each scale the previous result by 1 + w * (paint - 1)
                let ratio = (sample[i] / under[i]).clamp(0.0, 1.0);
                let (mut low, mut high) = (0.0, 1.0);
                for _ in 0..16 {
                    let mid = (low + high) * 0.5;
                    if weights.clone().map(|w| 1.0 + w * (mid - 1.0)).product::<f32>() < ratio {
                        low = mid;
                    } else {
                        high = mid;
                    }
                }
                (low + high) * 0.5
            }),
            BlendMode::NormalMapDetail => {
                let mut goal = std::array::from_fn(|i| under[i] + delta(i));
                let mut paint = detail(under, goal);
                if self.draws.len() > 1 {
                    // Replay shared draws to refine the direction after successive rotations
                    for _ in 0..6 {
                        let result = weights.clone().fold(under, |base, w| {
                            let blended = rnm(base, paint);
                            std::array::from_fn(|i| base[i] + w * (blended[i] - base[i]))
                        });
                        goal = std::array::from_fn(|i| goal[i] + (sample[i] - result[i]) / weight);
                        paint = detail(under, goal);
                    }
                }
                paint
            }
            _ => sample,
        }
    }
}

/// Invert the RNM matrix t * tᵀ - t.z * I before normalizing the recovered detail
/// Opacity can leave the decoded base shorter than a unit normal
fn detail(base: [f32; 3], result: [f32; 3]) -> [f32; 3] {
    let unpack = |packed| Vec3::from_array(packed) * 2.0 - Vec3::ONE;
    let t = unpack(base) + Vec3::Z;
    let n = unpack(result);
    let divisor = t.length_squared() - t.z;
    if divisor.abs() <= f32::EPSILON || t.z <= f32::EPSILON {
        return result;
    }

    let u = (t * (t.dot(n) / divisor) - n).normalize_or_zero();
    (Vec3::new(-u.x, -u.y, u.z) * 0.5 + Vec3::splat(0.5)).to_array()
}
