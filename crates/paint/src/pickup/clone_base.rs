use std::collections::{BTreeMap, BTreeSet};

use texturecraft_compose::Composite;
use texturecraft_core::{BlendMode, Channel, ChannelKind, LayerId, LayerKind, Project, blend::rnm, mix3};
use texturecraft_geom::{UvGBuffer, glam::Vec3};
use texturecraft_texel::{TILE, TileImage, from_u16};

use super::draw::Draw;
use super::{ClonePlan, Pickup, PickupSnapshot};

/// The frozen background under a composite clone, evaluated once per touched tile
#[derive(Clone, Debug)]
pub(super) struct CloneBase {
    snapshot: PickupSnapshot,
    mask_project: Option<Box<Project>>,
    modes: BTreeMap<Channel, BlendMode>,
    effect_blends: BTreeMap<Channel, texturecraft_core::ChannelBlend>,
    source: LayerId,
    effect: Option<LayerId>,
    content_project: Option<Box<Project>>,
    content: BTreeMap<Channel, TileImage>,
    pub(super) height_adjusted: bool,
    height: f32,
    draws: Vec<Draw>,
    masks: BTreeMap<LayerId, TileImage>,
    loaded: BTreeSet<(u32, u32)>,
    output: Composite,
    inner: Option<Box<(Project, Composite)>>,
}

impl CloneBase {
    pub(super) fn below(mut snapshot: PickupSnapshot, plan: ClonePlan, pickup: &Pickup) -> Option<Self> {
        let project = &snapshot.project;
        let ClonePlan { target, rows, modes, effect } = plan;
        let source = project.content_layer(target)?.id;
        let draws = rows.into_iter().map(|(id, count)| Draw::new(&snapshot, id, count, &modes)).collect::<Option<Vec<_>>>()?;
        let height_adjusted = draws.iter().any(|draw| draw.children == 0 && draw.masked && draw.height_mask.enabled);
        let mut content_project = None;
        let mut effect_blends = BTreeMap::new();
        if effect.is_some() || (height_adjusted && !modes.contains_key(&Channel::Height)) {
            // The input to a paint effect excludes that effect and the layer's outer mask
            let mut content = Box::new(project.clone());
            let owner = content.layers.get_mut(&source)?;
            owner.mask = None;
            owner.geometry_mask = None;
            if let Some(id) = effect {
                let index = owner.content_effects.iter().position(|effect| effect.id == id)?;
                let selected = owner.content_effects.get(index)?;
                for &channel in modes.keys() {
                    effect_blends.insert(channel, selected.applied_blend(Some(channel)));
                }
                owner.content_effects.truncate(index);
            }

            content_project = Some(content);
        }

        // Masks need their original stack for anchors, folder placement and neighbourhood filters
        let project = &mut snapshot.project;
        let mask_project = draws.iter().any(|draw| draw.masked).then(|| Box::new(project.clone()));

        // Keep only lower siblings and the path through the containing folders
        let mut current = target;
        let mut parents = Vec::new();
        let mut has_inner_background = false;
        loop {
            let (ts, parent, index) = project.locate(current)?;
            let end = index + usize::from(current != target);
            if let Some(parent) = parent {
                let LayerKind::Group { children, .. } = &mut project.layers.get_mut(&parent)?.kind else { return None };
                parents.push(parent);
                has_inner_background |= index > 0;
                children.truncate(end);
                current = parent;
            } else {
                project.texture_sets.get_mut(ts)?.stack.truncate(end);
                break;
            }
        }
        for draw in draws.iter().filter(|draw| draw.children == 0) {
            project.layers.get_mut(&draw.id)?.visible = false;
        }

        let (width, height) = (pickup.gbuf.width, pickup.gbuf.height);
        let mut masks = BTreeMap::new();
        for draw in draws.iter().filter(|draw| draw.masked) {
            masks.entry(draw.id).or_insert_with(|| TileImage::new(width, height, 1));
        }

        // A single unmasked draw over neutral defaults can still take the GPU path
        let stack = &project.texture_sets.get(snapshot.ts)?.stack;
        if let [draw] = &draws[..]
            && effect.is_none()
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
        // A lower sibling inside a faded folder blends with paint before the folder fades
        let mut inner = None;
        if has_inner_background && draws.iter().any(|draw| draw.children > 0 && (draw.masked || draw.opacity.values().any(|&value| value < 1.0))) {
            let mut opaque = project.clone();
            for id in parents {
                let folder = opaque.layers.get_mut(&id)?;
                folder.mask = None;
                for blend in folder.channels.values_mut() {
                    blend.opacity = 1.0;
                }
            }

            inner = Some(Box::new((opaque, Composite::with_size(&channels, width, height))));
        }

        let output = Composite::with_size(&channels, width, height);
        Some(Self {
            snapshot,
            mask_project,
            modes,
            draws,
            masks,
            output,
            inner,
            loaded: BTreeSet::new(),
            source,
            effect,
            effect_blends,
            content_project,
            content: BTreeMap::new(),
            height_adjusted,
            height: 0.0,
        })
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
            if let Some(inner) = &mut self.inner {
                inputs.project = &inner.0;
                texturecraft_compose::composite_tiles(&inputs, &mut inner.1, &missing);
            }
            if let Some(project) = &self.content_project {
                inputs.project = project;
                if let Some(tiles) = texturecraft_compose::eval::flatten_layer(&inputs, self.source, &missing) {
                    for (channel, (tx, ty), data) in tiles {
                        let image = self.content.entry(channel).or_insert_with(|| TileImage::new(gbuf.width, gbuf.height, channel.components() + 1));
                        image.set_tile(tx, ty, Some(std::sync::Arc::new(data)));
                    }
                }
            }

            if let Some(project) = &self.mask_project {
                inputs.project = project;
            }
            for (&id, image) in &mut self.masks {
                texturecraft_compose::eval::mask_values_into(&inputs, id, &missing, image);
            }
        }
    }

    pub(super) fn conflicts(&self, project: &Project) -> bool {
        let before = &self.snapshot.project;
        self.draws.iter().any(|draw| {
            let previous = before.content_layer(draw.id);
            let current = project.content_layer(draw.id);
            self.modes.keys().any(|&channel| previous.and_then(|l| l.blend(channel)) != current.and_then(|l| l.blend(channel)))
        }) || self.effect.is_some_and(|id| {
            let previous = before.effect(id);
            let current = project.effect(id);
            self.modes.keys().any(|&channel| previous.map(|(_, e)| e.applied_blend(Some(channel))) != current.map(|(_, e)| e.applied_blend(Some(channel))))
        })
    }

    fn content(&self, channel: Channel, x: u32, y: u32) -> ([f32; 3], f32) {
        let Some(image) = self.content.get(&channel) else { return ([0.0; 3], 0.0) };
        let pixel = image.get(x, y);
        let coverage = from_u16(pixel[channel.components()]);
        if coverage <= 0.0 {
            return ([0.0; 3], 0.0);
        }

        let straight = |i| super::dec(channel.kind(), pixel[i]) / coverage;
        let value = if channel.components() == 3 { std::array::from_fn(straight) } else { [straight(0); 3] };
        (value, coverage)
    }

    /// Cache geometry and mask lookups once for all channels and search candidates
    pub(super) fn prepare(&mut self, gbuf: &UvGBuffer, x: u32, y: u32) {
        let index = gbuf.tri.get((y * gbuf.width + x) as usize).map(|tri| tri.saturating_mul(3));
        for draw in &mut self.draws {
            draw.prepare(&self.masks, index, x, y);
        }

        if self.height_adjusted {
            self.height = self.content(Channel::Height, x, y).0[0];
        }
    }

    pub(super) fn paint(&mut self, channel: Channel, x: u32, y: u32, sample: [f32; 3]) -> [f32; 3] {
        let Some(&mode) = self.modes.get(&channel) else {
            if channel == Channel::Height {
                self.height = sample[0];
            }

            return sample;
        };

        // Solve the change in the inner stack, relative to the background actually displayed
        let outside = self.output.value(channel, x, y);
        let under = self.inner.as_ref().map_or(outside, |inner| inner.1.value(channel, x, y));
        let sample: [f32; 3] = std::array::from_fn(|i| sample[i] + (under[i] - outside[i]));
        let effect = self.effect_blends.get(&channel).copied();
        let (input, alpha) = self.content(channel, x, y);
        let opacity = effect.map_or(1.0, |blend| blend.opacity.clamp(0.0, 1.0));
        let coverage = opacity + alpha * (1.0 - opacity);
        if opacity <= 0.0 {
            return sample;
        }

        for draw in &mut self.draws {
            draw.channel(channel, coverage);
        }

        let draws = &self.draws;
        let variable_height = self.height_adjusted && channel == Channel::Height;
        let height = self.height;
        let mix = |a: f32, b: f32, w: f32| a + w * (b - a);
        let weight = Draw::apply(draws, 0.0, height, &|a| a + 1.0, &mix);
        if !variable_height && weight <= f32::EPSILON {
            return sample;
        }

        let signed = channel.kind() == ChannelKind::Signed;
        let min = if signed { -1.0 } else { 0.0 };
        let solve = |i: usize| {
            let base = under[i];
            if mode == BlendMode::Multiply && base.abs() <= f32::EPSILON {
                return 1.0;
            }

            if variable_height || (mode == BlendMode::Multiply && draws.len() > 1) {
                let evaluate = |paint| {
                    let h = if variable_height { paint } else { height };
                    Draw::apply(draws, base, h, &|a| texturecraft_core::blend1(mode, a, paint), &mix)
                };
                // Only stored paint is bounded, so search the effect's reachable row values
                let content = |paint| match effect {
                    Some(blend) if alpha > 0.0 => mix(input[i], texturecraft_core::blend1(blend.mode, input[i], paint), opacity / coverage),
                    _ => paint,
                };
                let paint = invert(sample[i], signed, |paint| evaluate(content(paint)));
                return content(paint);
            }

            let delta = (sample[i] - base) / weight;
            match mode {
                BlendMode::LinearDodge => delta,
                BlendMode::Multiply => 1.0 + delta / base,
                _ => {
                    let coverage = Draw::apply(draws, 0.0, height, &|_| 1.0, &mix);
                    base + (sample[i] - base) / coverage.max(f32::EPSILON)
                }
            }
        };
        let value = if mode == BlendMode::NormalMapDetail {
            let mut goal = std::array::from_fn(|i| under[i] + (sample[i] - under[i]) / weight);
            let mut paint = detail(under, goal);
            if draws.len() > 1 {
                // Refine after successive rotations, keeping the enclosing folder boundaries
                for _ in 0..6 {
                    let result = Draw::apply(draws, under, height, &|base| rnm(base, paint), &mix3);
                    goal = std::array::from_fn(|i| goal[i] + (sample[i] - result[i]) / weight);
                    paint = detail(under, goal);
                }
            }
            paint
        } else if channel.components() == 1 {
            [solve(0); 3]
        } else {
            std::array::from_fn(solve)
        };

        if channel == Channel::Height {
            self.height = value[0];
        }

        // Undo the effect's premultiplied over after solving for the row's straight content
        let Some(effect) = effect.filter(|_| alpha > 0.0) else {
            let paint = value.map(|component| component.clamp(min, 1.0));
            if channel == Channel::Height {
                self.height = paint[0];
            }

            return paint;
        };
        let goal = std::array::from_fn(|i| input[i] + (value[i] - input[i]) * coverage / opacity);
        if effect.mode == BlendMode::NormalMapDetail && channel.kind() == ChannelKind::NormalMap {
            return detail(input, goal);
        }

        std::array::from_fn(|i| {
            match effect.mode {
                BlendMode::LinearDodge => goal[i] - input[i],
                BlendMode::Multiply if input[i].abs() > f32::EPSILON => goal[i] / input[i],
                _ => goal[i],
            }
            .clamp(min, 1.0)
        })
    }
}

/// Signed products and height masks can reverse direction. Locate a crossing before refining it
fn invert(goal: f32, signed: bool, evaluate: impl Fn(f32) -> f32) -> f32 {
    const SIGNED_INTERVALS: usize = 32;
    const TEXEL_BITS: usize = 16;
    let (min, intervals) = if signed { (-1.0, SIGNED_INTERVALS) } else { (0.0, 1) };
    let step = (1.0 - min) / intervals as f32;
    let mut high = 1.0;
    let mut error = evaluate(high) - goal;
    let mut best = (error.abs(), high);
    for index in 1..=intervals {
        let mut low = 1.0 - index as f32 * step;
        let next = evaluate(low) - goal;
        if error * next <= 0.0 {
            for _ in 0..TEXEL_BITS {
                let mid = (low + high) * 0.5;
                if (evaluate(mid) - goal) * next > 0.0 {
                    low = mid;
                } else {
                    high = mid;
                }
            }

            return (low + high) * 0.5;
        }

        if next.abs() < best.0 {
            best = (next.abs(), low);
        }
        high = low;
        error = next;
    }

    best.1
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
