//! Patterns drawn with a look (see [`PatternLook`]): seamless at every whole-number scale, with their kind's own controls

use texturecraft_core::{PatternLook, ProceduralKind};
use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::brushed::Brushed;
use crate::cells_look::CellsLook;
use crate::cloud_octaves::CloudOctaves;
use crate::weave::Weave;
use crate::{
    camouflage, clouds, crumpled_foil, digital_camo, domed_cells, fine_noise, fur, hammered, knit, line_looks, moss, planks, prints, smooth_noise, tile_looks,
};

/// The farthest point (in repeats) a look is drawn at: past it a float holds no fraction of a repeat, and the densest lattice still stays inside `i32`
pub(crate) const FARTHEST: f32 = 1_048_576.0;

/// How far Disorder 1 pushes a point, in repeats of the pattern
const DISORDER_REACH: f32 = 0.05;

/// The value of `kind` drawn with `look` at `point` of its plane (in repeats), meeting itself every `period` repeats when given
pub(crate) fn value(kind: ProceduralKind, look: &PatternLook, point: Vec2, seed: u32, period: Option<u32>) -> f32 {
    // So far out a float can't tell one cell from the next (or isn't a number): every look draws it flat
    if point.is_nan() || point.abs().max_element() > FARTHEST {
        return 0.0;
    }

    match *look {
        PatternLook::Clouds { disorder } => clouds::value(kind, disordered(point, disorder, seed, period), seed, period),
        PatternLook::Noise { disorder } => fine_noise::value(disordered(point, disorder, seed, period), seed, period),
        PatternLook::Hammered { depth, roundness, variation } => hammered::value(point, depth, roundness, variation, seed, period),
        PatternLook::CrumpledFoil => crumpled_foil::value(point, seed, period),
        PatternLook::Cells => CellsLook::Round.value(point, seed, period),
        PatternLook::CellOutlines { width } => CellsLook::Outlines { width }.value(point, seed, period),
        PatternLook::FaintCells { darkness } => CellsLook::Faint { darkness }.value(point, seed, period),
        PatternLook::CellPatches => CellsLook::Patches.value(point, seed, period),
        PatternLook::Weave { diagonal } => Weave::Fabric.value(point, diagonal, seed, period),
        PatternLook::Twill { diagonal, disorder } => Weave::Twill { disorder }.value(point, diagonal, seed, period),
        PatternLook::StripWeave { diagonal } => Weave::Strips.value(point, diagonal, seed, period),
        PatternLook::BasketWeave { diagonal } => Weave::Basket.value(point, diagonal, seed, period),
        PatternLook::Brushed { length, rows, vertical } => Brushed { length, rows, vertical }.value(point, seed, period),
        PatternLook::SmoothNoise { detail, stretch } => smooth_noise::value(point, detail, stretch, seed, period),
        PatternLook::RidgedNoise { detail, sharpness } => smooth_noise::ridged_value(point, detail, sharpness, seed, period),
        PatternLook::DomedCells { detail, roundness, variation } => domed_cells::value(point, detail, roundness, variation, seed, period),
        PatternLook::Fur { flow, waviness } => fur::value(point, flow, waviness, seed, period),
        PatternLook::SkinPores { pores, pore_size, creases } => moss::skin_pores(point, pores, pore_size, creases, seed, period),
        PatternLook::Moss { coverage, clump_size, grain } => moss::moss(point, coverage, clump_size, grain, seed, period),
        PatternLook::Camouflage { coverage, wobble } => camouflage::camouflage(point, coverage, wobble, seed, period),
        PatternLook::DigitalCamo { blocks, shape, dark, light, layers } => {
            digital_camo::digital_camo(point, blocks, shape, [dark, light], layers, seed, period)
        }
        PatternLook::Tiles { size, softness, variation } => tile_looks::tiles(point, size, softness, variation, seed, period),
        PatternLook::Bricks { mortar, offset, bevel, variation } => tile_looks::bricks(point, mortar, offset, bevel, variation, seed, period),
        PatternLook::RandomTiles { splits, gap, bevel, variation } => tile_looks::random_tiles(point, splits, gap, bevel, variation, seed, period),
        PatternLook::Hexagons { outline, gap, fill, variation } => tile_looks::hexagons(point, outline, gap, fill, variation, seed, period),
        PatternLook::TreadPlate { bars, length, width, base, grain } => tile_looks::tread_plate(point, bars, [length, width], base, grain, seed, period),
        PatternLook::StripFlooring { rows, boards, gap, variation } => planks::strip_flooring(point, rows, boards, gap, variation, seed, period),
        PatternLook::Herringbone { zigzags, length, gap, variation } => planks::herringbone(point, zigzags, length, gap, variation, seed, period),
        PatternLook::GooseEye { bands, width, threads } => prints::goose_eye(point, bands, width, threads),
        PatternLook::DiamondBrocade { width, length, split, threads } => prints::diamond_brocade(point, width, length, split, threads),
        PatternLook::Houndstooth { teeth, threads } => prints::houndstooth(point, teeth, threads),
        PatternLook::Chevron { columns, dash, threads } => prints::chevron(point, columns, dash, threads),
        PatternLook::Knit { fuzz, slant, wander } => knit::knit(point, fuzz, slant, wander, seed, period),
        PatternLook::Checker { variation, dark } => line_looks::checker(point, variation, dark, seed, period),
        PatternLook::Stripes { width, softness, slant } => line_looks::stripes(point, width, softness, slant),
        PatternLook::HalftoneDots { dots, size, tone } => line_looks::halftone_dots(point, dots, size, tone, seed, period),
        PatternLook::WaveScales { rings, line, outline, shade } => line_looks::wave_scales(point, rings, line, outline, shade),
        PatternLook::Gradient { direction, mirror, curve } => line_looks::gradient(point, direction, mirror, curve),
        PatternLook::RoundGradient { around, centre_x, centre_y, angle, radius } => {
            line_looks::round_gradient(point, around, Vec2::new(centre_x, centre_y), angle, radius)
        }
    }
}

/// The noise layers `look` of `kind` sums and how far its Disorder pushes a point (in repeats), for the looks drawn as a stack of turned noise layers (the Clouds family and Fine noise): the GPU reads the same table
pub fn cloud_octaves(kind: ProceduralKind, look: &PatternLook) -> Option<(&'static CloudOctaves, f32)> {
    match *look {
        PatternLook::Clouds { disorder } => Some((clouds::octaves(kind), disorder * DISORDER_REACH)),
        PatternLook::Noise { disorder } => Some((&fine_noise::FINE_NOISE, disorder * DISORDER_REACH)),
        _ => None,
    }
}

/// `index` of a lattice brought into `0..period` when the lattice repeats every `period` cells
pub(crate) fn wrap(index: i32, period: Option<u32>) -> i32 {
    match lattice_length(period) {
        Some(length) => index.rem_euclid(length),
        None => index,
    }
}

/// The `COUNT` lattice indices from `first` on, each brought into `0..period` as [`wrap`] does, with one division for the whole run
pub(crate) fn wrapped_run<const COUNT: usize>(first: i32, period: Option<u32>) -> [i32; COUNT] {
    let Some(length) = lattice_length(period) else { return std::array::from_fn(|offset| first.wrapping_add(offset as i32)) };

    let mut index = first.rem_euclid(length);
    std::array::from_fn(|_| {
        let current = index;
        index = if index + 1 == length { 0 } else { index + 1 };
        current
    })
}

/// The lattice cell holding `x` and how far into it `x` lies
pub(crate) fn lattice_cell(x: f32) -> (i32, f32) {
    let base = x.floor();
    (base as i32, x - base)
}

/// Three 0..1 random values of feature `index` of lattice cell `cell`, the cell brought into `periods` (across, down) first so the lattice repeats
pub(crate) fn lattice_feature(cell: [i32; 2], seed: u32, periods: [Option<u32>; 2], index: u32) -> [f32; 3] {
    wrapped_feature([wrap(cell[0], periods[0]), wrap(cell[1], periods[1])], seed, index)
}

/// [`lattice_feature`] of a cell already brought into its periods, for loops that wrap a whole run of cells at once with [`wrapped_run`]
pub(crate) fn wrapped_feature(wrapped: [i32; 2], seed: u32, index: u32) -> [f32; 3] {
    const SEED_SALT: u32 = 0xC2B2_AE35;
    const SEED_STRIDE: u32 = 7;
    const INDEX_STRIDE: u32 = 0x9E37;
    let hash = noise::pcg3d(
        wrapped[0] as u32 ^ seed.wrapping_mul(SEED_SALT),
        wrapped[1] as u32,
        seed.wrapping_mul(SEED_STRIDE).wrapping_add(index.wrapping_mul(INDEX_STRIDE)),
    );
    hash.map(|component| component as f32 / u32::MAX as f32)
}

/// `period` as a count of lattice cells, None when the lattice never repeats
fn lattice_length(period: Option<u32>) -> Option<i32> {
    period.and_then(|period| i32::try_from(period).ok()).filter(|period| *period > 0)
}

/// `point` pushed up to `disorder` × [`DISORDER_REACH`] by a wave of one cycle per repeat, so the pattern still tiles
fn disordered(point: Vec2, disorder: f32, seed: u32, period: Option<u32>) -> Vec2 {
    if disorder <= 0.0 {
        return point;
    }

    // Two independent waves, one per axis
    const ACROSS_SALT: u32 = 0x6A09_E667;
    const DOWN_SALT: u32 = 0xBB67_AE85;
    let wave = |salt: u32| noise::tiled_gradient(point.to_array(), period, seed ^ salt) * 2.0 - 1.0;
    point + Vec2::new(wave(ACROSS_SALT), wave(DOWN_SALT)) * disorder * DISORDER_REACH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrapped_run_brings_each_index_into_the_period_as_wrap_does() {
        for period in [None, Some(1), Some(2), Some(3), Some(5), Some(48)] {
            for first in [-7, -5, -1, 0, 2, 4, 46, 1_000_003] {
                let run = wrapped_run::<5>(first, period);

                assert_eq!(run, std::array::from_fn(|offset| wrap(first + offset as i32, period)), "from {first} with period {period:?}");
            }
        }
    }
}
