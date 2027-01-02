use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use texturecraft_compose::ProjectorDepthCache;
use texturecraft_core::{BlendMode, Channel, ChannelKind, LayerId, LayerKind, Project, blend::rnm, mix3};
use texturecraft_geom::{UvGBuffer, glam::Vec3};
use texturecraft_texel::{TILE, TILE_AREA, TileImage, from_u16};

use super::draw::Draw;
use super::{CloneOver, ClonePlan, Pickup, PickupSnapshot};

type Tiles<T> = BTreeMap<(u32, u32, Channel), Arc<Vec<T>>>;
type Content = Tiles<u16>;

/// The frozen background under a composite clone, evaluated in bounded tile batches
#[derive(Clone, Debug)]
pub(super) struct CloneBase {
    snapshot: PickupSnapshot,
    mask_project: Option<Box<Project>>,
    modes: BTreeMap<Channel, BlendMode>,
    effect_blends: BTreeMap<Channel, texturecraft_core::ChannelBlend>,
    source: LayerId,
    effect_index: Option<usize>,
    height_visible: bool,
    content_project: Option<Box<Project>>,
    content: Content,
    fixed: BTreeMap<usize, Content>,
    pub(super) height_adjusted: bool,
    height: f32,
    draws: Vec<Draw>,
    masks: BTreeMap<usize, TileImage>,
    loaded: BTreeSet<(u32, u32)>,
    tile_limit: usize,
    output: Tiles<f32>,
}

impl CloneBase {
    pub(super) fn below(mut snapshot: PickupSnapshot, plan: ClonePlan, pickup: &Pickup) -> Option<Self> {
        let project = &snapshot.project;
        let ClonePlan { target, rows, modes, effect, first_root } = plan;
        let layer = project.content_layer(target)?;
        let source = layer.id;
        let height_visible = layer.blend(Channel::Height).is_some_and(|blend| blend.mode != BlendMode::Disable && blend.opacity > 0.0);
        let draws = rows.into_iter().map(|(id, count)| Draw::new(&snapshot, id, count, source, &modes)).collect::<Option<Vec<_>>>()?;
        let height_adjusted = height_visible && draws.iter().any(|draw| draw.children == 0 && draw.masked && draw.height_mask.enabled);
        let fixed: BTreeMap<_, _> = draws.iter().enumerate().filter(|(_, draw)| draw.fixed).map(|(index, _)| (index, Content::new())).collect();
        let mut content_project = None;
        let mut effect_index = None;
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
                effect_index = Some(index);
            }

            content_project = Some(content);
        }

        // Masks need their original stack for anchors, folder placement and neighbourhood filters
        let project = &mut snapshot.project;
        let mask_project = (!fixed.is_empty() || draws.iter().any(|draw| draw.masked)).then(|| Box::new(project.clone()));
        project.texture_sets.get_mut(snapshot.ts)?.stack.truncate(first_root);

        let (width, height) = (pickup.gbuf.width, pickup.gbuf.height);
        let mut masks = BTreeMap::new();
        for (index, _) in draws.iter().enumerate().filter(|(_, draw)| draw.masked) {
            masks.insert(index, TileImage::new(width, height, 1));
        }

        // A single unmasked draw over neutral defaults can still take the GPU path
        let stack = &project.texture_sets.get(snapshot.ts)?.stack;
        if let [draw] = &draws[..]
            && effect.is_none()
            && masks.is_empty()
            && modes.iter().all(|(channel, mode)| {
                let neutral = if *mode == BlendMode::Multiply { [1.0; 3] } else { [0.0; 3] };
                draw.blends.get(channel).is_some_and(|blend| blend.opacity == 1.0)
                    && (*mode == BlendMode::NormalMapDetail || channel.default_value() == neutral)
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

        // Budget retained tile data, including f32 background, u16 mask, content and coverage
        // At least one tile must fit even when every row contributes on every channel
        const CACHE_BYTES: usize = 64 * 1024 * 1024;
        let components = modes.keys().map(|channel| channel.components()).sum::<usize>();
        let fixed_words = draws.iter().filter(|draw| draw.fixed).flat_map(|draw| draw.blends.keys()).map(|channel| channel.components() + 1).sum::<usize>();
        let content_words = if content_project.is_some() { components + modes.len() + 2 } else { 0 };
        let tile_bytes = TILE_AREA * (4 * components + 2 * (fixed_words + content_words + masks.len()));
        let tile_limit = (CACHE_BYTES / tile_bytes.max(1)).max(1);
        Some(Self {
            snapshot,
            mask_project,
            modes,
            draws,
            masks,
            tile_limit,
            output: Tiles::new(),
            fixed,
            loaded: BTreeSet::new(),
            source,
            effect_index,
            height_visible,
            effect_blends,
            content_project,
            content: BTreeMap::new(),
            height_adjusted,
            height: 0.0,
        })
    }

    /// The blending a GPU clone can take out of its source in one pass (None: a mask, an effect,
    /// partial opacity or several draws need the replay in [`Self::paint`])
    pub(super) fn device_over(&self) -> Option<CloneOver> {
        let [draw] = &self.draws[..] else { return None };
        (self.content_project.is_none() && draw.is_plain(self.modes.keys())).then(|| CloneOver { row: draw.id, modes: self.modes.clone() })
    }

    /// False asks the caller to split a dab wider than the cache into individual tiles
    pub(super) fn load(&mut self, gbuf: &UvGBuffer, texels: &[(u32, u32, f32)]) -> bool {
        let mut needed = BTreeSet::new();
        for &(x, y, alpha) in texels {
            if alpha > 0.0 && needed.insert((x / TILE, y / TILE)) && needed.len() > self.tile_limit {
                return false;
            }
        }

        let mut missing: Vec<_> = needed.difference(&self.loaded).copied().collect();
        if self.loaded.len() + missing.len() > self.tile_limit {
            self.output.clear();
            self.content.clear();
            for content in self.fixed.values_mut() {
                content.clear();
            }
            for image in self.masks.values_mut() {
                for &(tx, ty) in &self.loaded {
                    image.set_tile(tx, ty, None);
                }
            }
            self.loaded.clear();
            missing = needed.into_iter().collect();
        }

        if !missing.is_empty()
            && let Some(mut inputs) = self.snapshot.inputs(gbuf)
        {
            self.loaded.extend(&missing);
            let carried = |channel| self.modes.contains_key(&channel);

            // Add can exceed the signed storage range before later rows bring Height back down
            texturecraft_compose::eval::composite_linear_tiles(
                &inputs,
                &ProjectorDepthCache::default(),
                &missing,
                || false,
                |(tx, ty), channels, tiles| {
                    for (&channel, tile) in channels.iter().zip(tiles) {
                        if carried(channel)
                            && let Some(data) = tile
                        {
                            self.output.insert((tx, ty, channel), data);
                        }
                    }
                },
            );
            let store = |content: &mut Content, tiles: Vec<texturecraft_compose::eval::FlatTile>, channels: &dyn Fn(Channel) -> bool| {
                for (channel, (tx, ty), data) in tiles {
                    if channels(channel) {
                        content.insert((tx, ty, channel), Arc::new(data));
                    }
                }
            };
            if let Some(project) = &mut self.content_project {
                let flatten = |project: &Project| {
                    let input = texturecraft_compose::Inputs { project, block_scales: inputs.block_scales.clone(), ..inputs };
                    texturecraft_compose::eval::flatten_layer(&input, self.source, &missing).unwrap_or_default()
                };

                // An unpainted Height channel still drives the mask after all content effects
                let full_height = self.height_adjusted && !self.modes.contains_key(&Channel::Height);
                if full_height {
                    store(&mut self.content, flatten(project), &|channel| channel == Channel::Height);
                }
                if let Some(index) = self.effect_index
                    && let Some(layer) = project.layers.get_mut(&self.source)
                {
                    let later = layer.content_effects.split_off(index);
                    store(&mut self.content, flatten(project), &carried);
                    if let Some(layer) = project.layers.get_mut(&self.source) {
                        layer.content_effects.extend(later);
                    }
                }
            }

            if let Some(project) = &self.mask_project {
                inputs.project = project;
                let rows: Vec<_> = self.draws.iter().map(|draw| (draw.id, draw.children, draw.fixed)).collect();
                texturecraft_compose::eval::flatten_visible_layers(&inputs, &rows, &missing, &mut self.masks, |index, tiles| {
                    if let Some(content) = self.fixed.get_mut(&index) {
                        store(content, tiles, &carried);
                    }
                });
            }
        }

        true
    }

    fn pixel<T>(tiles: &Tiles<T>, channel: Channel, x: u32, y: u32, stride: usize) -> Option<&[T]> {
        let tile = tiles.get(&(x / TILE, y / TILE, channel))?;
        let start = ((y % TILE) * TILE + x % TILE) as usize * stride;
        tile.get(start..start + stride)
    }

    fn content(content: &Content, channel: Channel, x: u32, y: u32) -> ([f32; 3], f32) {
        let Some(pixel) = Self::pixel(content, channel, x, y, channel.components() + 1) else { return ([0.0; 3], 0.0) };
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
        for (row, draw) in self.draws.iter_mut().enumerate() {
            draw.prepare(self.masks.get(&row), index, x, y);
        }

        if self.height_adjusted {
            self.height = Self::content(&self.content, Channel::Height, x, y).0[0];
        }
    }

    pub(super) fn paint(&mut self, channel: Channel, x: u32, y: u32, sample: [f32; 3]) -> [f32; 3] {
        let Some(&mode) = self.modes.get(&channel) else {
            if channel == Channel::Height && self.height_visible {
                self.height = sample[0];
            }

            return sample;
        };

        let under = match Self::pixel(&self.output, channel, x, y, channel.components()) {
            Some(&[r, g, b]) => [r, g, b],
            Some(&[value]) => [value; 3],
            _ => channel.default_value(),
        };
        let effect = self.effect_blends.get(&channel).copied();
        let (input, alpha) = Self::content(&self.content, channel, x, y);
        let opacity = effect.map_or(1.0, |blend| blend.opacity.clamp(0.0, 1.0));
        let coverage = opacity + alpha * (1.0 - opacity);
        if opacity <= 0.0 {
            return sample;
        }

        for (index, draw) in self.draws.iter_mut().enumerate() {
            let fixed = self.fixed.get(&index).map(|content| Self::content(content, channel, x, y));
            draw.channel(channel, coverage, fixed);
        }

        let draws = &self.draws;
        let variable_height = self.height_adjusted && channel == Channel::Height;
        let height = self.height;
        let mix = |a: f32, b: f32, w: f32| a + w * (b - a);
        let weight = Draw::apply(draws, 0.0, height, &|a, draw| if draw.fixed { a } else { a + 1.0 }, &mix);
        if !variable_height && weight <= f32::EPSILON {
            return sample;
        }

        // A Tint or similar upper blend depends on the whole candidate color
        if channel.components() == 3
            && mode != BlendMode::NormalMapDetail
            && draws.iter().any(|draw| draw.sample.is_some_and(|(blend, _)| blend.is_non_separable()))
        {
            return fit_color(sample, |paint| {
                let content = match effect {
                    Some(blend) if alpha > 0.0 => mix3(input, texturecraft_core::blend3(blend.mode, input, paint), opacity / coverage),
                    _ => paint,
                };
                Draw::apply(
                    draws,
                    under,
                    height,
                    &|base, draw| {
                        let (blend, value) = draw.sample.unwrap_or((mode, content));
                        texturecraft_core::blend3(blend, base, value)
                    },
                    &mix3,
                )
            });
        }

        let signed = channel.kind() == ChannelKind::Signed;
        let min = if signed { -1.0 } else { 0.0 };
        let solve = |i: usize| {
            let base = under[i];
            if self.fixed.is_empty() && mode == BlendMode::Multiply && base.abs() <= f32::EPSILON {
                return 1.0;
            }

            if variable_height || !self.fixed.is_empty() || (mode == BlendMode::Multiply && draws.len() > 1) {
                let evaluate = |paint| {
                    let h = if variable_height { paint } else { height };
                    Draw::apply(
                        draws,
                        base,
                        h,
                        &|a, draw| {
                            let (mode, value) = draw.sample.map_or((mode, paint), |(blend, data)| (blend, data[i]));
                            texturecraft_core::blend1(mode, a, value)
                        },
                        &mix,
                    )
                };
                // Only stored paint is bounded, so search the effect's reachable row values
                let content = |paint| match effect {
                    Some(blend) if alpha > 0.0 => mix(input[i], texturecraft_core::blend1(blend.mode, input[i], paint), opacity / coverage),
                    _ => paint,
                };
                let start = content(min);
                let span = content(1.0) - start;
                let knots = draws
                    .iter()
                    .filter(|_| variable_height && span.abs() > f32::EPSILON)
                    .filter_map(|draw| draw.height_knots(mode))
                    .flatten()
                    .map(|h| min + (h - start) * (1.0 - min) / span);
                let paint = invert(sample[i], signed, knots, |paint| evaluate(content(paint)));
                return content(paint);
            }

            let delta = (sample[i] - base) / weight;
            match mode {
                BlendMode::LinearDodge => delta,
                BlendMode::Multiply => 1.0 + delta / base,
                _ => {
                    let coverage = Draw::apply(draws, 0.0, height, &|_, _| 1.0, &mix);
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
                    let result = Draw::apply(
                        draws,
                        under,
                        height,
                        &|base, draw| match draw.sample {
                            Some((mode, value)) => texturecraft_core::blend3(mode, base, value),
                            None => rnm(base, paint),
                        },
                        &mix3,
                    );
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

/// Search brightness and individual components together when an upper blend couples RGB
fn fit_color(goal: [f32; 3], evaluate: impl Fn([f32; 3]) -> [f32; 3]) -> [f32; 3] {
    const SEARCH_BITS: usize = 12;
    let error = |paint: Vec3| Vec3::from_array(evaluate(paint.to_array())).distance_squared(Vec3::from_array(goal));
    let mut best = Vec3::splat(0.5);
    let mut residual = error(best);
    let mut step = 0.5;
    for _ in 0..SEARCH_BITS {
        if residual < 1e-9 {
            break;
        }

        for direction in [Vec3::ONE, Vec3::X, Vec3::Y, Vec3::Z] {
            let origin = best;
            for delta in [-step, step] {
                let candidate = (origin + direction * delta).clamp(Vec3::ZERO, Vec3::ONE);
                let next = error(candidate);
                if next < residual {
                    best = candidate;
                    residual = next;
                }
            }
        }
        step *= 0.5;
    }

    best.to_array()
}

/// Signed products and height masks can reverse direction. Locate a crossing before refining it
fn invert(goal: f32, signed: bool, knots: impl Iterator<Item = f32>, evaluate: impl Fn(f32) -> f32) -> f32 {
    const SIGNED_INTERVALS: usize = 32;
    const TEXEL_BITS: usize = 16;
    let (min, intervals) = if signed { (-1.0, SIGNED_INTERVALS) } else { (0.0, 1) };
    let step = (1.0 - min) / intervals as f32;
    let mut high = 1.0;
    let mut error = evaluate(high) - goal;
    let mut best = (error.abs(), high);
    let grid = (1..=intervals).map(|index| 1.0 - index as f32 * step);
    for mut low in grid.chain(knots.filter(|&value| value > min && value < 1.0)) {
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

#[cfg(test)]
mod tests {
    use texturecraft_core::{Fill, Layer, Source, TextureSet};
    use texturecraft_geom::primitives;

    use super::*;
    use crate::{PickupMode, StampBlending};

    #[test]
    fn composite_clone_reloads_evicted_tiles_within_a_dab_and_on_revisit() {
        let size = TILE * 2;
        let mesh = Arc::new(primitives::plane(2.0, 4));
        let gbuf = Arc::new(UvGBuffer::new(&mesh, 0, size, size));
        let mut project = Project::new("test", "builtin:plane");
        project.texture_sets.push(TextureSet::new("Set", 0, size));

        let height = Channel::Height;
        let paint = project.alloc_id();
        let upper = project.alloc_id();
        let fill = Fill { sources: [(height, Source::Uniform([0.25; 3]))].into(), ..Default::default() };
        for (id, kind) in [(paint, LayerKind::Paint), (upper, LayerKind::Fill(fill))] {
            let mut layer = Layer::new(id, "Layer", kind, &[height]);
            layer.channels.get_mut(&height).unwrap().mode = BlendMode::LinearDodge;
            project.insert_layer(0, layer, None, false).unwrap();
        }

        let snapshot = PickupSnapshot {
            project,
            ts: 0,
            target: None,
            mesh: mesh.clone(),
            bounds: mesh.bounds(),
            pixels: Default::default(),
            baked: Default::default(),
            images: Default::default(),
        };
        let plan = ClonePlan::new(&snapshot.project, &snapshot.pixels, 0, paint, paint, [height].into_iter()).unwrap().unwrap();
        let mut pickup = Pickup::from_snapshot(PickupMode::Clone { offset: [0; 2] }, snapshot.clone(), gbuf, [height]);
        pickup.clone_over(snapshot, plan);

        let mut bounded = pickup.clone();
        bounded.clone_base.as_mut().unwrap().tile_limit = 1;
        let mut alpha = TileImage::new(size, size, 1);
        let mut bounded_alpha = alpha.clone();
        for points in [vec![(8, 8, 1.0), (TILE + 8, 8, 1.0)], vec![(12, 8, 1.0)]] {
            assert!(pickup.stamp(&mut alpha, &points, [8.0; 2], None, StampBlending::Normal));
            assert!(bounded.stamp(&mut bounded_alpha, &points, [8.0; 2], None, StampBlending::Normal));
            let base = bounded.clone_base.as_ref().unwrap();
            assert_eq!(base.loaded.len(), 1);
            assert_eq!(base.fixed.values().map(Content::len).sum::<usize>(), 1);
            assert_eq!(bounded.values, pickup.values);
            assert_eq!(bounded_alpha, alpha);
        }
    }
}
