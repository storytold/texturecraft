#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use texturecraft_core::{BlendMode, Channel, ChannelFormat, Fill, Layer, LayerKind, Project, Source, TextureSet};
use texturecraft_geom::glam::Vec2;
use texturecraft_geom::{Bvh, UvGBuffer, primitives};
use texturecraft_paint::pickup::{ClonePlan, PickupSnapshot};
use texturecraft_paint::{BrushAlpha, BrushSettings, Pickup, PickupMode, Shape, StrokeCanvas, UvStamp, rasterize_uv};
use texturecraft_texel::{TILE, to_u16, to_u16_signed};

use crate::gpu_brush::BrushInput;
use crate::headless::Headless;

const SIZE: u32 = 2 * TILE;

/// A color and four scalar channels in one map layer: every mode, and a channel left alone
const CHANNELS: [(Channel, BlendMode); 6] = [
    (Channel::BaseColor, BlendMode::Multiply),
    (Channel::Normal, BlendMode::NormalMapDetail),
    (Channel::Height, BlendMode::LinearDodge),
    (Channel::AmbientOcclusion, BlendMode::Multiply),
    (Channel::Metallic, BlendMode::LinearDodge),
    (Channel::Roughness, BlendMode::Normal),
];

/// Largest difference from the CPU's stored value in 16-bit steps (the composites of both sides
/// already differ by rounding, which the division by a background of at least 0.1 enlarges)
const TOLERANCE: u16 = 8;

fn encode(channel: Channel, value: f32) -> u16 {
    if channel == Channel::Height { to_u16_signed(value) } else { to_u16(value) }
}

/// A painted background with zeros, tilted and unusable normals and a height summing past the
/// stored range, and a destination layer painted over a part of it
fn snapshot() -> (PickupSnapshot, texturecraft_core::LayerId) {
    let mesh = Arc::new(primitives::plane(2.0, 4));
    let mut project = Project::new("clone", "builtin:plane");
    let mut set = TextureSet::new("set", 0, SIZE);
    set.channels.push((Channel::AmbientOcclusion, ChannelFormat::default_for(Channel::AmbientOcclusion)));
    project.texture_sets.push(set);

    let names = CHANNELS.map(|(channel, _)| channel);
    let [lower, raise, paint] = [(); 3].map(|()| project.alloc_id());
    project.insert_layer(0, Layer::new(lower, "Background", LayerKind::Paint, &names), None, false).unwrap();
    let raise_fill = Fill { sources: [(Channel::Height, Source::Uniform([0.7; 3]))].into(), ..Default::default() };
    let mut raise_layer = Layer::new(raise, "Raise", LayerKind::Fill(raise_fill), &[Channel::Height]);
    raise_layer.channels.get_mut(&Channel::Height).unwrap().mode = BlendMode::LinearDodge;
    project.insert_layer(0, raise_layer, Some(lower), false).unwrap();
    let mut layer = Layer::new(paint, "Clone", LayerKind::Paint, &names);
    for (channel, mode) in CHANNELS {
        layer.channels.get_mut(&channel).unwrap().mode = mode;
    }
    project.insert_layer(0, layer, Some(raise), false).unwrap();
    assert_eq!(project.texture_sets[0].stack, [lower, raise, paint], "the destination is on top");

    let mut pixels = texturecraft_compose::PixelStore::default();
    for (id, seed) in [(lower, 0), (paint, 41)] {
        for channel in names {
            let image = pixels.layer_mut(id, channel, (SIZE, SIZE));
            for y in 0..SIZE {
                for x in 0..SIZE {
                    let ramp = |step: u32| ((x * step + y * 5 + seed) % 83) as f32 / 82.0;
                    let mut value = [0.1 + 0.9 * ramp(3), 0.1 + 0.9 * ramp(7), 0.1 + 0.9 * ramp(11)];
                    if channel == Channel::Normal {
                        value = [0.3 + 0.4 * ramp(3), 0.3 + 0.4 * ramp(7), 0.9];
                    }
                    if id == lower && (x + y) % 16 == 0 {
                        value = if channel == Channel::Normal { [0.5, 0.5, 0.0] } else { [0.0; 3] };
                    }

                    // The destination already holds some paint, which its background must not include
                    let alpha = if id == lower { 1.0 } else { ramp(1) };
                    let mut texel: Vec<u16> = value.iter().take(channel.components()).map(|value| encode(channel, value * alpha)).collect();
                    texel.push(to_u16(alpha));
                    image.set(x, y, &texel);
                }
            }
        }
    }
    let snapshot = PickupSnapshot { project, ts: 0, target: None, bounds: mesh.bounds(), mesh, pixels, baked: Default::default(), images: Default::default() };
    (snapshot, paint)
}

/// The GPU's one pass gives the paint the CPU works out per dab, for each blend mode, across
/// bands and up to where the source leaves the set
#[test]
fn compensated_clone_values_match_the_cpu() {
    let Some(mut gpu) = Headless::for_required_tests() else { return };
    let (snapshot, paint) = snapshot();
    let mesh = snapshot.mesh.clone();
    let uv = Arc::new(UvGBuffer::new(&mesh, 0, SIZE, SIZE));
    let settings = BrushSettings { alpha: BrushAlpha::Round, backface_culling: false, ..Default::default() };
    let shape = Shape::new(settings.alpha, None, None, settings.alpha_params);
    let names = CHANNELS.map(|(channel, _)| channel);
    let stamps: Vec<UvStamp> = (0..14)
        .map(|i| UvStamp {
            clip: None,
            center: Vec2::new(0.05 + i as f32 * 0.07, 0.1 + i as f32 * 0.065),
            radius: 0.08,
            angle: 0.0,
            flow: 0.9,
            hardness: 0.6,
            seed: 0,
            source: None,
        })
        .collect();

    for offset in [[-37, 30], [40, -25]] {
        let plan = ClonePlan::new(&snapshot.project, &snapshot.pixels, 0, paint, paint, names.into_iter()).unwrap().unwrap();
        let mut pickup = Pickup::from_snapshot(PickupMode::Clone { offset }, snapshot.clone(), uv.clone(), names);
        pickup.clone_over(snapshot.clone(), plan);
        let clone = pickup.clone_source();
        assert!(clone.as_ref().is_some_and(|clone| clone.over.is_some()), "the GPU compensates the blending");
        let input = BrushInput {
            mesh: mesh.clone(),
            bvh: Arc::new(Bvh::new(&mesh)),
            uv: uv.clone(),
            material: 0,
            depth: None,
            settings: settings.clone(),
            alpha_image: None,
            stencil: None,
            limit: None,
            clone,
            smudge: None,
        };
        let mut cpu = StrokeCanvas::new(SIZE, SIZE);
        cpu.pickup = Some(pickup);
        rasterize_uv(&mut cpu, &uv, shape, &stamps);
        let mut stroke = gpu.renderer.start_gpu_brush(&gpu.device, &gpu.queue, input).unwrap();
        let tiles = stroke.append_uv(&stamps).unwrap();
        let (alpha, values) = stroke.read_carried(&tiles).unwrap();
        let carried = &cpu.pickup.as_ref().unwrap().values;

        let (mut covered, mut outside, mut worst) = (0, 0, [0; CHANNELS.len()]);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let source = [i64::from(x) + offset[0], i64::from(y) + offset[1]];
                let (expected, actual) = (cpu.alpha.get(x, y)[0], alpha.get(x, y)[0]);
                if source.iter().any(|at| !(0..i64::from(SIZE)).contains(at)) {
                    outside += 1;
                    assert_eq!((expected, actual), (0, 0), "({x}, {y}) has no source");
                    continue;
                }

                if expected == 0 || actual == 0 {
                    continue;
                }

                covered += 1;
                for (worst, channel) in worst.iter_mut().zip(names) {
                    let pairs = carried[&channel].get(x, y).into_iter().zip(values[&channel].get(x, y)).take(channel.components());
                    *worst = pairs.map(|(cpu, gpu)| cpu.abs_diff(gpu)).max().unwrap().max(*worst);
                }
            }
        }
        println!("offset {offset:?}: {covered} texels, worst 16-bit steps {:?}", names.iter().zip(worst).collect::<Vec<_>>());
        assert!(covered > 1000 && outside > 0, "{covered} texels cloned, {outside} without a source");
        assert!(worst.iter().all(|&steps| steps <= TOLERANCE), "{offset:?}: {:?}", names.iter().zip(worst).collect::<Vec<_>>());
    }
}
