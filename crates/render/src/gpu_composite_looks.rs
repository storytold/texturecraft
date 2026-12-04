//! Patterns drawn with a look (`PatternLook`) on the GPU: one opcode per look family in [`LOOK_OPCODES`], drawn by `composite_looks.wgsl`
//!
//! A look's operation keeps the shared pattern words of `source_operation` (seed, invert, contrast, balance, ramp, projection) with its whole repeats per projection unit in `uv[2]`, and holds the side-table offset of its record in `high[3]` (a float, exact below [`MAX_RECORD_OFFSET`], as the Tile Generator holds its settings). The record's words, read with `look_word` in WGSL:
//!
//! | Word | Holds |
//! |---|---|
//! | [`PERIOD_WORD`] | the repeats after which the look meets itself, 0 when it never does |
//! | [`FIRST_FAMILY_WORD`].. | the family's words: the hidden values of the kind drawn (read from compose's own tables, so both sides draw one preset), then the look's controls, f32 bits or counts in the order the family's WGSL reads them |
//!
//! A look that can't draw on the GPU, or whose record doesn't fit, lowers to None, so its layer composites on the CPU rather than with its kind's earlier drawing

use std::ops::Range;

use texturecraft_compose::pattern::look_period;
use texturecraft_core::{Procedural, Projection};

use super::{Operation, ProceduralInputs};

#[path = "gpu_composite_looks/look_lowering.rs"]
mod look_lowering;

use look_lowering::LookLowering;

/// The opcodes of the look families (`ids[1]`): above the extended patterns and the Tile Generator (48..=80), below the GPU port packages (128..)
pub(super) const LOOK_OPCODES: Range<u32> = 81..128;

/// Record word: the repeats after which the look meets itself, 0 when it never does
const PERIOD_WORD: usize = 0;
/// Record word: the family's first word
const FIRST_FAMILY_WORD: usize = 1;

/// The largest record offset `high[3]` holds exactly
const MAX_RECORD_OFFSET: u32 = 1 << 24;

/// The cloud stack (`look_clouds` in WGSL): the Clouds family and Fine noise, layers of tiling gradient noise on turned lattices, raised and toned
const CLOUDS_OPCODE: u32 = 81;

/// The cells (`look_cells` in WGSL): Cells, Cell outlines, Faint cells and Cell patches around the nearest of points scattered about a lattice
const CELLS_OPCODE: u32 = 82;

/// Crumpled foil (`look_crumpled_foil` in WGSL): crushed tilted facets at seven sizes; no family words
const CRUMPLED_FOIL_OPCODE: u32 = 83;

/// The weaves (`look_weave` in WGSL): Fabric, Twill, Strip and Basket weave
const WEAVE_OPCODE: u32 = 84;

/// The weaves' styles, their first family word (the WEAVE_* styles in WGSL), then whether turned 45° and the Twill's Disorder
const WEAVE_FABRIC: u32 = 0;
const WEAVE_TWILL: u32 = 1;
const WEAVE_STRIPS: u32 = 2;
const WEAVE_BASKET: u32 = 3;

/// The noise family (`look_noise` in WGSL): Smooth noise (its style, then its layers and squash) and Ridged noise (its style, then its layers and sharpness)
const NOISE_OPCODE: u32 = 85;
const NOISE_SMOOTH: u32 = 0;
const NOISE_RIDGED: u32 = 1;

/// The cell fields (`look_cell_fields` in WGSL), drawn from the distance to the nearby cell points: Domed cells (its style, then its layers, roundness and variation) and Hammered (its style, then its depth, roundness and variation)
const CELL_FIELDS_OPCODE: u32 = 86;
const CELL_FIELDS_DOMES: u32 = 0;
const CELL_FIELDS_DENTS: u32 = 1;

/// The strands (`look_strands` in WGSL): Fur, tapered strands rooted in a lattice (its style, then its flow, the FUR_FLOW_* values in WGSL, and waviness), and Brushed, rows of streaks (its style, then its length, rows and whether vertical)
const STRANDS_OPCODE: u32 = 87;
const STRANDS_FUR: u32 = 0;
const STRANDS_BRUSHED: u32 = 1;

/// The moss family (`look_moss` in WGSL), scattered blobs on a jittered lattice over tiling noise: Moss (its style, then coverage, clump size and grain) and Skin pores (its style, then pores, pore size and creases)
const MOSS_OPCODE: u32 = 88;
const MOSS_CLUMPS: u32 = 0;
const MOSS_SKIN_PORES: u32 = 1;

/// The tile looks (`look_geo` in WGSL), shapes on a lattice of whole cells: Tiles (its style, then size, softness and variation), Bricks (mortar, offset, bevel, variation), Random tiles (splits, gap, bevel, variation), Hexagons (outline, gap, fill, variation) and Tread plate (bars, length, width, base, grain)
const GEO_OPCODE: u32 = 89;
const GEO_TILES: u32 = 0;
const GEO_BRICKS: u32 = 1;
const GEO_RANDOM_TILES: u32 = 2;
const GEO_HEXAGONS: u32 = 3;
const GEO_TREAD_PLATE: u32 = 4;

/// The board looks (`look_planks` in WGSL), wooden boards over one wood grain: Strip flooring (its style, then rows, boards, gap, variation) and Herringbone (zig-zags, length, gap, variation)
const PLANKS_OPCODE: u32 = 90;
const PLANKS_STRIPS: u32 = 0;
const PLANKS_HERRINGBONE: u32 = 1;

/// The print looks (`look_prints` in WGSL), flat two-tone woven prints: Goose-eye (its style, then bands, width, threads), Diamond brocade (width, length, split, threads), Houndstooth (teeth, threads) and Chevron (columns, dash, threads)
const PRINTS_OPCODE: u32 = 91;
const PRINTS_GOOSE_EYE: u32 = 0;
const PRINTS_BROCADE: u32 = 1;
const PRINTS_HOUNDSTOOTH: u32 = 2;
const PRINTS_CHEVRON: u32 = 3;

/// Knit stitches (`look_knit` in WGSL): fuzz, slant, then wander
const KNIT_OPCODE: u32 = 92;

/// Woodland camouflage (`look_camouflage` in WGSL), warped tiling noise cut hard into blobs: coverage, then wobble
const CAMOUFLAGE_OPCODE: u32 = 93;

/// The line, dot and ramp looks in the tile family: Checker (its style, then variation and dark), Stripes (width, softness, slant), Halftone dots (dots, size, tone), Wave scales (rings, line, outline, shade), Gradient (direction, mirror, curve) and Round gradient (around, centre across and down, angle, radius)
const GEO_CHECKER: u32 = 5;
const GEO_STRIPES: u32 = 6;
const GEO_HALFTONE_DOTS: u32 = 7;
const GEO_WAVE_SCALES: u32 = 8;
const GEO_GRADIENT: u32 = 9;
const GEO_ROUND_GRADIENT: u32 = 10;

/// Digital camo in the tile family: its style, then blocks, shape, dark, light and layers
const GEO_DIGITAL_CAMO: u32 = 11;

/// The cells' styles, their first family word (the CELLS_* styles in WGSL)
const CELLS_ROUND: u32 = 0;
const CELLS_OUTLINES: u32 = 1;
const CELLS_FAINT: u32 = 2;
const CELLS_PATCHES: u32 = 3;

/// Lowers `pattern`'s look into `op` after `source_operation` filled the shared pattern words, leaving a pattern without a look as it is; None when the look can't draw on the GPU or its record doesn't fit
pub(super) fn lower(pattern: &Procedural, projection: &Projection, op: &mut Operation, inputs: &mut ProceduralInputs) -> Option<()> {
    let Some(look) = pattern.active_look() else { return Some(()) };
    let lowering = LookLowering::of(pattern.kind, &look)?;
    let repeats = pattern.look_repeats()?;
    let offset = inputs.pack_words(&lowering.record(look_period(Some(repeats), projection)))?;
    if offset >= MAX_RECORD_OFFSET {
        return None;
    }

    op.ids[1] = lowering.opcode;
    op.uv[2] = repeats as f32;
    op.high[3] = offset as f32;
    Some(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use texturecraft_compose::{BakedMaps, ImageStore, PixelStore};
    use texturecraft_core::{
        Channel, ChannelKind, Effect, EffectKind, Fill, FurFlow, HalftoneTone, Layer, LayerKind, Mask, MaskBackground, OutputResolution, PatternLook,
        ProceduralKind, Project, RampDirection, Sampling, Source, TextureSet,
    };
    use texturecraft_geom::primitives;

    use super::*;
    use crate::gpu_composite::oracle::{OracleCase, Tolerance, assert_matches_cpu, headless};

    /// The texels per side of the GPU safety cases, as the gate and `material_patterns_match_cpu_as_fills_and_masks` run them
    const SIZE: u32 = 128;

    /// `look` on `kind` with the gate's shared controls (scale, seed, contrast, balance, invert)
    fn gate_pattern(kind: ProceduralKind, look: PatternLook) -> Procedural {
        Procedural { scale: 9.7, seed: 73, contrast: 1.1, balance: -0.03, invert: true, look: Some(look), ..Procedural::new(kind) }
    }

    /// Composite each of `patterns` on the GPU and the CPU in the gate's two cases (a UV fill, a triplanar fill in a mask) and compare the Base Color, allowing `flips` texels across hard edges
    fn assert_looks_match_cpu(patterns: &[Procedural], flips: usize) {
        let uv = Projection::Uv { scale: [1.15, 0.76], rotation: 13.0, offset: [-0.51, 0.12] };
        let triplanar =
            Projection::Triplanar { scale: 0.65, sharpness: 6.0, offset: [-0.23, 0.12, 0.43], uv: Default::default(), projector: Default::default() };
        assert_looks_match_cpu_through(patterns, &[(&uv, false), (&triplanar, true)], flips);
    }

    /// Composite each of `patterns` on the GPU and the CPU through each projection (as a fill, or in a mask when its flag is set) and compare the Base Color, allowing `flips` texels across hard edges
    fn assert_looks_match_cpu_through(patterns: &[Procedural], projections: &[(&Projection, bool)], flips: usize) {
        let Some(mut gpu) = headless() else { return };
        let mesh = Arc::new(primitives::plane(1.0, 1));
        let (pixels, baked, images) = (PixelStore::default(), BakedMaps::default(), ImageStore::default());
        for pattern in patterns {
            for &(projection, in_mask) in projections {
                let source = Source::Procedural { pattern: pattern.clone(), low: [0.0; 3], high: [1.0; 3], ramp: Vec::new() };
                let mut project = Project::new("Look", "builtin:plane");
                project.texture_sets.push(TextureSet::new("Plane", 0, SIZE));
                let fill = Fill {
                    sources: BTreeMap::from([(Channel::BaseColor, if in_mask { Source::Uniform([0.9; 3]) } else { source.clone() })]),
                    projection: projection.clone(),
                    ..Fill::default()
                };
                let mut layer = Layer::new(project.alloc_id(), "Look fill", LayerKind::Fill(fill), &[Channel::BaseColor]);
                if in_mask {
                    let mut mask = Mask::new(MaskBackground::Black);
                    let effect = EffectKind::Fill { source, projection: projection.clone(), sampling: Sampling::SAVED_BEFORE };
                    mask.effects.push(Effect::new(project.alloc_id(), effect));
                    layer.mask = Some(mask);
                }
                project.insert_layer(0, layer, None, false).expect("a layer at the top");

                let case = OracleCase::new(&project, &pixels, &baked, &images, &mesh);
                let label = format!("{:?} {:?}, mask={in_mask}", pattern.kind, pattern.look);
                assert_matches_cpu(&mut gpu, &case, Tolerance { lsb: 3, ..Tolerance::POINT }.with_flips(flips), &label);
            }
        }
    }

    #[test]
    fn a_pattern_with_a_look_never_composites_as_its_kinds_earlier_drawing() {
        let projections = [Projection::default(), Projection::triplanar()];
        for kind in ProceduralKind::ALL.into_iter().filter(|kind| PatternLook::default_for(*kind).is_some()) {
            for projection in &projections {
                let source = Source::Procedural { pattern: Procedural::with_look(kind), low: [0.0; 3], high: [1.0; 3], ramp: Vec::new() };
                let lowered = super::super::source_operation(
                    Some(&source),
                    projection,
                    Sampling::default(),
                    [0.0; 3],
                    ChannelKind::Color,
                    &mut ProceduralInputs::new(64),
                );

                let Some(op) = lowered else { panic!("{kind:?} through {projection:?} composites on the CPU") };
                assert!(LOOK_OPCODES.contains(&op.ids[1]), "{kind:?} through {projection:?} drew opcode {}", op.ids[1]);
            }
        }
    }

    #[test]
    fn a_reduced_look_a_whole_uv_tile_over_matches_the_cpu() {
        // A look drawn coarse a whole UV tile over samples the same grid as the CPU, which lays it inside the first UV tile
        let reduced = Procedural {
            resolution: OutputResolution { factor: -3, ..OutputResolution::default() },
            ..gate_pattern(ProceduralKind::Clouds, PatternLook::Clouds { disorder: 0.0 })
        };
        let tile_over = Projection::Uv { scale: [1.0, 1.0], rotation: 0.0, offset: [2.0, 1.0] };
        assert_looks_match_cpu_through(&[reduced], &[(&tile_over, false)], 0);
    }

    #[test]
    fn cloud_stacks_match_the_cpu() {
        let kinds = [ProceduralKind::Clouds, ProceduralKind::SoftClouds, ProceduralKind::DarkClouds];
        let clouds = kinds.into_iter().flat_map(|kind| [0.0, 1.0].map(|disorder| gate_pattern(kind, PatternLook::Clouds { disorder })));
        let fine_noise = [0.0, 1.0].map(|disorder| gate_pattern(ProceduralKind::Noise, PatternLook::Noise { disorder }));

        // Smooth noise: no hard edge to flip
        assert_looks_match_cpu(&clouds.chain(fine_noise).collect::<Vec<_>>(), 0);
    }

    #[test]
    fn cells_match_the_cpu() {
        let looks = [
            (ProceduralKind::Cells, PatternLook::Cells),
            (ProceduralKind::CellOutlines, PatternLook::CellOutlines { width: 0.0 }),
            (ProceduralKind::CellOutlines, PatternLook::CellOutlines { width: PatternLook::default_outline_width() }),
            (ProceduralKind::CellOutlines, PatternLook::CellOutlines { width: 4.0 }),
            (ProceduralKind::FaintCells, PatternLook::FaintCells { darkness: 0.0 }),
            (ProceduralKind::FaintCells, PatternLook::FaintCells { darkness: 1.0 }),
            (ProceduralKind::CellPatches, PatternLook::CellPatches),
        ];

        // Cell borders, edges and outlines are hard decisions: allow 0.1 % of the texels to flip
        let flips = (SIZE * SIZE / 1000) as usize;
        assert_looks_match_cpu(&looks.map(|(kind, look)| gate_pattern(kind, look)), flips);
    }

    #[test]
    fn crumpled_foil_matches_the_cpu() {
        // Facets meet in hard steps where the nearest point changes: allow 0.1 % of the texels to flip, as the cells
        let flips = (SIZE * SIZE / 1000) as usize;
        assert_looks_match_cpu(&[gate_pattern(ProceduralKind::CrumpledFoil, PatternLook::CrumpledFoil)], flips);
    }

    #[test]
    fn smooth_noise_matches_the_cpu() {
        let looks =
            [(1, 1), (8, 1), (1, 8), (8, 8)].map(|(detail, stretch)| gate_pattern(ProceduralKind::Perlin, PatternLook::SmoothNoise { detail, stretch }));

        // Smooth noise: no hard edge to flip
        assert_looks_match_cpu(&looks, 0);
    }

    #[test]
    fn ridged_noise_matches_the_cpu() {
        let looks =
            [(4, 0.5), (1, 0.0), (8, 1.0)].map(|(detail, sharpness)| gate_pattern(ProceduralKind::RidgedNoise, PatternLook::RidgedNoise { detail, sharpness }));

        // Creases fold the noise without a step: no hard edge to flip
        assert_looks_match_cpu(&looks, 0);
    }

    #[test]
    fn hammered_matches_the_cpu() {
        let looks = [(0.5, 0.8, 0.2), (1.0, 0.0, 1.0), (0.0, 1.0, 0.0)]
            .map(|(depth, roundness, variation)| gate_pattern(ProceduralKind::Hammered, PatternLook::Hammered { depth, roundness, variation }));

        // Dents meet where the deeper one takes over, without a step: no hard edge to flip
        assert_looks_match_cpu(&looks, 0);
    }

    #[test]
    fn brushed_matches_the_cpu() {
        let looks = [(0.25, 256, false), (1.0, 64, true), (1.0 / 512.0, 512, false)]
            .map(|(length, rows, vertical)| gate_pattern(ProceduralKind::Brushed, PatternLook::Brushed { length, rows, vertical }));

        // Rows meet with a hard edge, thousands of them across the gate's scale: allow 0.5 % of the texels to round into the next row
        let flips = (SIZE * SIZE / 200) as usize;
        assert_looks_match_cpu(&looks, flips);
    }

    #[test]
    fn domed_cells_match_the_cpu() {
        let looks = [(1, 0.3, 0.45), (5, 0.0, 1.0), (3, 1.0, 0.0)]
            .map(|(detail, roundness, variation)| gate_pattern(ProceduralKind::Voronoi, PatternLook::DomedCells { detail, roundness, variation }));

        // Domes blend where they meet: no hard edge to flip
        assert_looks_match_cpu(&looks, 0);
    }

    #[test]
    fn fur_matches_the_cpu() {
        let looks = [(FurFlow::Straight, 0.35), (FurFlow::Flowing, 1.0), (FurFlow::Parted, 1.0)]
            .map(|(flow, waviness)| gate_pattern(ProceduralKind::SmoothFur, PatternLook::Fur { flow, waviness }));

        // Strands fade in and out at their ends and sides: no hard edge to flip
        assert_looks_match_cpu(&looks, 0);
    }

    #[test]
    fn moss_matches_the_cpu() {
        let moss = [(0.5, 1.0, 0.7), (1.0, 0.5, 1.0), (0.0, 1.0, 0.0)]
            .map(|(coverage, clump_size, grain)| gate_pattern(ProceduralKind::Moss, PatternLook::Moss { coverage, clump_size, grain }));
        let pores = [(0.85, 1.0, 0.7), (1.0, 2.0, 1.0), (0.5, 0.4, 0.0)]
            .map(|(pores, pore_size, creases)| gate_pattern(ProceduralKind::Pores, PatternLook::SkinPores { pores, pore_size, creases }));

        // Whether a cell holds a blob is a hard decision on a random value: allow 0.1 % of the texels to flip
        let flips = (SIZE * SIZE / 1000) as usize;
        assert_looks_match_cpu(&moss.into_iter().chain(pores).collect::<Vec<_>>(), flips);
    }

    #[test]
    fn digital_camo_matches_the_cpu() {
        let looks = [(8, 4, 0.34, 0.3, 4), (32, 12, 0.6, 0.1, 1), (2, 3, 0.1, 0.6, 2), (13, 5, 0.34, 0.3, 3)].map(|(blocks, shape, dark, light, layers)| {
            gate_pattern(ProceduralKind::DigitalCamo, PatternLook::DigitalCamo { blocks, shape, dark, light, layers })
        });

        // Which block a texel lies in is a hard decision on its position: allow 0.1 % of the texels to flip
        let flips = (SIZE * SIZE / 1000) as usize;
        assert_looks_match_cpu(&looks, flips);
    }

    #[test]
    fn camouflage_matches_the_cpu() {
        let looks = [(0.5, 0.3), (1.0, 1.0), (0.0, 0.0)]
            .map(|(coverage, wobble)| gate_pattern(ProceduralKind::Camouflage, PatternLook::Camouflage { coverage, wobble }));

        // A blob's edge is a hard cut: allow 0.1 % of the texels to flip there
        let flips = (SIZE * SIZE / 1000) as usize;
        assert_looks_match_cpu(&looks, flips);
    }

    #[test]
    fn tiles_match_the_cpu() {
        let looks = [
            gate_pattern(ProceduralKind::Tiles, PatternLook::Tiles { size: 0.765, softness: 0.235, variation: 0.0 }),
            gate_pattern(ProceduralKind::Tiles, PatternLook::Tiles { size: 1.2, softness: 0.0, variation: 1.0 }),
            gate_pattern(ProceduralKind::Bricks, PatternLook::Bricks { mortar: 0.031, offset: 0.5, bevel: 0.0, variation: 0.0 }),
            gate_pattern(ProceduralKind::Bricks, PatternLook::Bricks { mortar: 0.2, offset: 0.0, bevel: 0.25, variation: 1.0 }),
            gate_pattern(ProceduralKind::RandomTiles, PatternLook::RandomTiles { splits: 1, gap: 0.02, bevel: 0.06, variation: 0.0 }),
            gate_pattern(ProceduralKind::RandomTiles, PatternLook::RandomTiles { splits: 4, gap: 0.1, bevel: 0.0, variation: 1.0 }),
            gate_pattern(ProceduralKind::HexagonTiles, PatternLook::Hexagons { outline: 0.095, gap: 0.056, fill: 0.0, variation: 0.0 }),
            gate_pattern(ProceduralKind::HexagonTiles, PatternLook::Hexagons { outline: 0.3, gap: 0.0, fill: 1.0, variation: 1.0 }),
            gate_pattern(ProceduralKind::TreadPlate, PatternLook::TreadPlate { bars: 1, length: 0.46, width: 0.13, base: 0.12, grain: 0.05 }),
            gate_pattern(ProceduralKind::TreadPlate, PatternLook::TreadPlate { bars: 5, length: 0.15, width: 0.03, base: 0.5, grain: 0.3 }),
        ];

        // Edges and cuts are sharp steps: allow 0.1 % of the texels to flip
        let flips = (SIZE * SIZE / 1000) as usize;
        assert_looks_match_cpu(&looks, flips);
    }

    #[test]
    fn knit_matches_the_cpu() {
        let looks = [
            gate_pattern(ProceduralKind::Knit, PatternLook::Knit { fuzz: 0.8, slant: 1.1, wander: 0.5 }),
            gate_pattern(ProceduralKind::Knit, PatternLook::Knit { fuzz: 0.0, slant: 2.5, wander: 1.0 }),
            gate_pattern(ProceduralKind::Knit, PatternLook::Knit { fuzz: 1.0, slant: 0.5, wander: 0.0 }),
        ];

        // A stitch's tone steps from one leg to the next: allow 0.1 % of the texels to flip there
        let flips = (SIZE * SIZE / 1000) as usize;
        assert_looks_match_cpu(&looks, flips);
    }

    #[test]
    fn boards_match_the_cpu() {
        let looks = [
            gate_pattern(ProceduralKind::StripFlooring, PatternLook::StripFlooring { rows: 12, boards: 2, gap: 0.03, variation: 0.9 }),
            gate_pattern(ProceduralKind::StripFlooring, PatternLook::StripFlooring { rows: 4, boards: 6, gap: 0.3, variation: 0.0 }),
            gate_pattern(ProceduralKind::HerringbonePlanks, PatternLook::Herringbone { zigzags: 2, length: 4, gap: 0.03, variation: 0.8 }),
            gate_pattern(ProceduralKind::HerringbonePlanks, PatternLook::Herringbone { zigzags: 1, length: 6, gap: 0.3, variation: 1.0 }),
        ];

        // Joints and the growth rings' latewood lines are sharp steps: allow 0.1 % of the texels to flip
        let flips = (SIZE * SIZE / 1000) as usize;
        assert_looks_match_cpu(&looks, flips);
    }

    #[test]
    fn prints_match_the_cpu() {
        let looks = [
            gate_pattern(ProceduralKind::GooseEye, PatternLook::GooseEye { bands: 4, width: 0.28, threads: 0.0 }),
            gate_pattern(ProceduralKind::GooseEye, PatternLook::GooseEye { bands: 8, width: 0.6, threads: 1.0 }),
            gate_pattern(ProceduralKind::DiamondBrocade, PatternLook::DiamondBrocade { width: 0.25, length: 0.61, split: 0.028, threads: 0.0 }),
            gate_pattern(ProceduralKind::DiamondBrocade, PatternLook::DiamondBrocade { width: 0.125, length: 0.6875, split: 0.0625, threads: 0.5 }),
            gate_pattern(ProceduralKind::Houndstooth, PatternLook::Houndstooth { teeth: 1, threads: 0.0 }),
            gate_pattern(ProceduralKind::Houndstooth, PatternLook::Houndstooth { teeth: 3, threads: 1.0 }),
            gate_pattern(ProceduralKind::Chevron, PatternLook::Chevron { columns: 4, dash: 2, threads: 0.0 }),
            gate_pattern(ProceduralKind::Chevron, PatternLook::Chevron { columns: 7, dash: 3, threads: 1.0 }),
        ];

        // Every edge of a print is a sharp step: allow 0.1 % of the texels to flip
        let flips = (SIZE * SIZE / 1000) as usize;
        assert_looks_match_cpu(&looks, flips);
    }

    #[test]
    fn lines_dots_and_ramps_match_the_cpu() {
        let looks = [
            gate_pattern(ProceduralKind::Checker, PatternLook::Checker { variation: 0.0, dark: 0.0 }),
            gate_pattern(ProceduralKind::Checker, PatternLook::Checker { variation: 1.0, dark: 0.4 }),
            gate_pattern(ProceduralKind::Stripes, PatternLook::Stripes { width: 0.5, softness: 0.0, slant: -1 }),
            gate_pattern(ProceduralKind::Stripes, PatternLook::Stripes { width: 0.3, softness: 0.5, slant: 3 }),
            gate_pattern(ProceduralKind::HalftoneDots, PatternLook::HalftoneDots { dots: 24, size: 0.672, tone: HalftoneTone::Ramp }),
            gate_pattern(ProceduralKind::HalftoneDots, PatternLook::HalftoneDots { dots: 16, size: 0.72, tone: HalftoneTone::Cloudy }),
            gate_pattern(ProceduralKind::HalftoneDots, PatternLook::HalftoneDots { dots: 4, size: 0.3, tone: HalftoneTone::Mirrored }),
            gate_pattern(ProceduralKind::WaveScales, PatternLook::WaveScales { rings: 4, line: 0.28, outline: 0.07, shade: 0.25 }),
            gate_pattern(ProceduralKind::WaveScales, PatternLook::WaveScales { rings: 8, line: 0.9, outline: 0.0, shade: 1.0 }),
            gate_pattern(ProceduralKind::Gradient, PatternLook::Gradient { direction: RampDirection::Up, mirror: false, curve: 1.0 }),
            gate_pattern(ProceduralKind::Gradient, PatternLook::Gradient { direction: RampDirection::Left, mirror: true, curve: 4.0 }),
            gate_pattern(ProceduralKind::RoundGradient, PatternLook::RoundGradient { around: true, centre_x: 0.5, centre_y: 0.5, angle: 0.0, radius: 0.5 }),
            gate_pattern(ProceduralKind::RoundGradient, PatternLook::RoundGradient { around: false, centre_x: 0.2, centre_y: 0.7, angle: 90.0, radius: 1.0 }),
        ];

        // Dot, stripe and square edges are sharp steps, and the ramp around flips at its seam: allow 0.1 % of the texels to flip
        let flips = (SIZE * SIZE / 1000) as usize;
        assert_looks_match_cpu(&looks, flips);
    }

    #[test]
    fn weaves_match_the_cpu() {
        let looks = [false, true].into_iter().flat_map(|diagonal| {
            [
                (ProceduralKind::Weave, PatternLook::Weave { diagonal }),
                (ProceduralKind::Twill, PatternLook::Twill { diagonal, disorder: 0.0 }),
                (ProceduralKind::Twill, PatternLook::Twill { diagonal, disorder: 1.0 }),
                (ProceduralKind::StripWeave, PatternLook::StripWeave { diagonal }),
                (ProceduralKind::BasketWeave, PatternLook::BasketWeave { diagonal }),
            ]
        });

        // Strip edges and block borders are hard steps: allow 0.1 % of the texels to flip
        let flips = (SIZE * SIZE / 1000) as usize;
        assert_looks_match_cpu(&looks.map(|(kind, look)| gate_pattern(kind, look)).collect::<Vec<_>>(), flips);
    }
}
