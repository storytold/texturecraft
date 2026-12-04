//! Fine noise: soft round grains of tone with brighter specks on a darker ground, one turned gradient-noise cell per repeat

use texturecraft_geom::glam::Vec2;

use crate::cloud_octaves::CloudOctaves;

// Two layers at the cell's frequency on lattices turned two ways, plus a half-strength layer at twice it, matched the target spectrum: one unturned layer draws worm-like channels. Raised by 1.5, the brightest grains stand out as specks

/// Two layers per doubling, raised: the sum's mean and spread over many seeds, then the look's own
pub(crate) const FINE_NOISE: CloudOctaves = CloudOctaves {
    base_frequency: 1,
    layers: 3,
    layers_per_doubling: 2,
    persistence: 0.5,
    gamma: 1.5,
    raised_mean: 0.3566,
    raised_spread: 0.0806,
    mean: 0.32,
    spread: 0.123,
};

/// Fine noise at `point` (in cells: one cell per repeat), meeting itself every `period` cells when given
pub(crate) fn value(point: Vec2, seed: u32, period: Option<u32>) -> f32 {
    FINE_NOISE.value(point, seed, period)
}
