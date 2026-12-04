//! Clouds, Soft clouds and Dark clouds: fractal gradient noise that tiles, each summed and toned to its own look

use texturecraft_core::ProceduralKind;
use texturecraft_geom::glam::Vec2;

use crate::cloud_octaves::CloudOctaves;

// The layer and tone settings were fitted to each look's target spectrum (energy per octave band) and tone percentiles; two cycles per repeat on lattices turned by (2, 1) and its kin draw shapes about the target's size (√5 × 2 ≈ 4.5 across)

/// Clouds: fine grain over layers of nearly equal strength, with dark troughs
const CLOUDS: CloudOctaves = CloudOctaves {
    base_frequency: 2,
    layers: 8,
    layers_per_doubling: 1,
    persistence: 0.9,
    gamma: 0.4,
    raised_mean: 0.7571,
    raised_spread: 0.0278,
    mean: 0.634,
    spread: 0.115,
};

/// Soft clouds: broad bright billows with little fine detail
const SOFT_CLOUDS: CloudOctaves = CloudOctaves {
    base_frequency: 2,
    layers: 7,
    layers_per_doubling: 1,
    persistence: 0.65,
    gamma: 0.55,
    raised_mean: 0.6818,
    raised_spread: 0.0457,
    mean: 0.688,
    spread: 0.118,
};

/// Dark clouds: a dark ground with bright flecks
const DARK_CLOUDS: CloudOctaves = CloudOctaves {
    base_frequency: 2,
    layers: 8,
    layers_per_doubling: 1,
    persistence: 0.75,
    gamma: 2.8,
    raised_mean: 0.1475,
    raised_spread: 0.0426,
    mean: 0.417,
    spread: 0.135,
};

/// The Clouds family member `kind` at `point` (in repeats), meeting itself every `period` repeats when given
pub(crate) fn value(kind: ProceduralKind, point: Vec2, seed: u32, period: Option<u32>) -> f32 {
    octaves(kind).value(point, seed, period)
}

/// The octaves and tone of the Clouds family member `kind`
pub(crate) fn octaves(kind: ProceduralKind) -> &'static CloudOctaves {
    match kind {
        ProceduralKind::SoftClouds => &SOFT_CLOUDS,
        ProceduralKind::DarkClouds => &DARK_CLOUDS,
        _ => &CLOUDS,
    }
}
