use texturecraft_compose::cloud_octaves;
use texturecraft_core::{FurFlow, PatternLook, ProceduralKind};

use super::{
    CAMOUFLAGE_OPCODE, CELL_FIELDS_DENTS, CELL_FIELDS_DOMES, CELL_FIELDS_OPCODE, CELLS_FAINT, CELLS_OPCODE, CELLS_OUTLINES, CELLS_PATCHES, CELLS_ROUND,
    CLOUDS_OPCODE, CRUMPLED_FOIL_OPCODE, FIRST_FAMILY_WORD, GEO_BRICKS, GEO_CHECKER, GEO_DIGITAL_CAMO, GEO_GRADIENT, GEO_HALFTONE_DOTS, GEO_HEXAGONS,
    GEO_OPCODE, GEO_RANDOM_TILES, GEO_ROUND_GRADIENT, GEO_STRIPES, GEO_TILES, GEO_TREAD_PLATE, GEO_WAVE_SCALES, KNIT_OPCODE, MOSS_CLUMPS, MOSS_OPCODE,
    MOSS_SKIN_PORES, NOISE_OPCODE, NOISE_RIDGED, NOISE_SMOOTH, PERIOD_WORD, PLANKS_HERRINGBONE, PLANKS_OPCODE, PLANKS_STRIPS, PRINTS_BROCADE, PRINTS_CHEVRON,
    PRINTS_GOOSE_EYE, PRINTS_HOUNDSTOOTH, PRINTS_OPCODE, STRANDS_BRUSHED, STRANDS_FUR, STRANDS_OPCODE, WEAVE_BASKET, WEAVE_FABRIC, WEAVE_OPCODE, WEAVE_STRIPS,
    WEAVE_TWILL,
};

/// How a look family draws one look on the GPU
pub(super) struct LookLowering {
    /// The family's opcode, in [`LOOK_OPCODES`](super::LOOK_OPCODES)
    pub(super) opcode: u32,
    /// The family's words of the record
    pub(super) words: Vec<u32>,
}

impl LookLowering {
    /// How `look` of `kind` draws on the GPU, None when a Clouds or Fine noise look has no octaves for `kind`
    pub(super) fn of(kind: ProceduralKind, look: &PatternLook) -> Option<LookLowering> {
        match *look {
            PatternLook::Clouds { .. } | PatternLook::Noise { .. } => {
                let (octaves, reach) = cloud_octaves(kind, look)?;
                let tone = [octaves.persistence, octaves.gamma, octaves.raised_mean, octaves.raised_spread, octaves.mean, octaves.spread, reach];
                let words = [octaves.base_frequency, octaves.layers].into_iter().chain(tone.map(f32::to_bits)).chain([octaves.layers_per_doubling]).collect();
                Some(LookLowering { opcode: CLOUDS_OPCODE, words })
            }
            // The style, then its control
            PatternLook::Cells => Some(LookLowering { opcode: CELLS_OPCODE, words: vec![CELLS_ROUND, 0] }),
            PatternLook::CellOutlines { width } => Some(LookLowering { opcode: CELLS_OPCODE, words: vec![CELLS_OUTLINES, width.to_bits()] }),
            PatternLook::FaintCells { darkness } => Some(LookLowering { opcode: CELLS_OPCODE, words: vec![CELLS_FAINT, darkness.to_bits()] }),
            PatternLook::CellPatches => Some(LookLowering { opcode: CELLS_OPCODE, words: vec![CELLS_PATCHES, 0] }),
            PatternLook::CrumpledFoil => Some(LookLowering { opcode: CRUMPLED_FOIL_OPCODE, words: Vec::new() }),
            PatternLook::Weave { diagonal } => Some(LookLowering::weave(WEAVE_FABRIC, diagonal, 0.0)),
            PatternLook::Twill { diagonal, disorder } => Some(LookLowering::weave(WEAVE_TWILL, diagonal, disorder)),
            PatternLook::StripWeave { diagonal } => Some(LookLowering::weave(WEAVE_STRIPS, diagonal, 0.0)),
            PatternLook::BasketWeave { diagonal } => Some(LookLowering::weave(WEAVE_BASKET, diagonal, 0.0)),
            PatternLook::SmoothNoise { detail, stretch } => Some(LookLowering { opcode: NOISE_OPCODE, words: vec![NOISE_SMOOTH, detail, stretch] }),
            PatternLook::RidgedNoise { detail, sharpness } => {
                Some(LookLowering { opcode: NOISE_OPCODE, words: vec![NOISE_RIDGED, detail, sharpness.to_bits()] })
            }
            PatternLook::DomedCells { detail, roundness, variation } => {
                Some(LookLowering { opcode: CELL_FIELDS_OPCODE, words: vec![CELL_FIELDS_DOMES, detail, roundness.to_bits(), variation.to_bits()] })
            }
            PatternLook::Fur { flow, waviness } => {
                let flow = match flow {
                    FurFlow::Straight => 0,
                    FurFlow::Flowing => 1,
                    FurFlow::Parted => 2,
                };
                Some(LookLowering { opcode: STRANDS_OPCODE, words: vec![STRANDS_FUR, flow, waviness.to_bits()] })
            }
            PatternLook::Hammered { depth, roundness, variation } => {
                Some(LookLowering { opcode: CELL_FIELDS_OPCODE, words: vec![CELL_FIELDS_DENTS, depth.to_bits(), roundness.to_bits(), variation.to_bits()] })
            }
            PatternLook::Brushed { length, rows, vertical } => {
                Some(LookLowering { opcode: STRANDS_OPCODE, words: vec![STRANDS_BRUSHED, length.to_bits(), rows, u32::from(vertical)] })
            }
            PatternLook::Moss { coverage, clump_size, grain } => {
                Some(LookLowering { opcode: MOSS_OPCODE, words: vec![MOSS_CLUMPS, coverage.to_bits(), clump_size.to_bits(), grain.to_bits()] })
            }
            PatternLook::SkinPores { pores, pore_size, creases } => {
                Some(LookLowering { opcode: MOSS_OPCODE, words: vec![MOSS_SKIN_PORES, pores.to_bits(), pore_size.to_bits(), creases.to_bits()] })
            }
            PatternLook::DigitalCamo { blocks, shape, dark, light, layers } => {
                Some(LookLowering { opcode: GEO_OPCODE, words: vec![GEO_DIGITAL_CAMO, blocks, shape, dark.to_bits(), light.to_bits(), layers] })
            }
            PatternLook::Camouflage { coverage, wobble } => Some(LookLowering { opcode: CAMOUFLAGE_OPCODE, words: vec![coverage.to_bits(), wobble.to_bits()] }),
            PatternLook::Tiles { size, softness, variation } => {
                Some(LookLowering { opcode: GEO_OPCODE, words: vec![GEO_TILES, size.to_bits(), softness.to_bits(), variation.to_bits()] })
            }
            PatternLook::Bricks { mortar, offset, bevel, variation } => {
                Some(LookLowering { opcode: GEO_OPCODE, words: vec![GEO_BRICKS, mortar.to_bits(), offset.to_bits(), bevel.to_bits(), variation.to_bits()] })
            }
            PatternLook::RandomTiles { splits, gap, bevel, variation } => {
                Some(LookLowering { opcode: GEO_OPCODE, words: vec![GEO_RANDOM_TILES, splits, gap.to_bits(), bevel.to_bits(), variation.to_bits()] })
            }
            PatternLook::Hexagons { outline, gap, fill, variation } => {
                Some(LookLowering { opcode: GEO_OPCODE, words: vec![GEO_HEXAGONS, outline.to_bits(), gap.to_bits(), fill.to_bits(), variation.to_bits()] })
            }
            PatternLook::TreadPlate { bars, length, width, base, grain } => Some(LookLowering {
                opcode: GEO_OPCODE,
                words: vec![GEO_TREAD_PLATE, bars, length.to_bits(), width.to_bits(), base.to_bits(), grain.to_bits()],
            }),
            PatternLook::StripFlooring { rows, boards, gap, variation } => {
                Some(LookLowering { opcode: PLANKS_OPCODE, words: vec![PLANKS_STRIPS, rows, boards, gap.to_bits(), variation.to_bits()] })
            }
            PatternLook::Herringbone { zigzags, length, gap, variation } => {
                Some(LookLowering { opcode: PLANKS_OPCODE, words: vec![PLANKS_HERRINGBONE, zigzags, length, gap.to_bits(), variation.to_bits()] })
            }
            PatternLook::GooseEye { bands, width, threads } => {
                Some(LookLowering { opcode: PRINTS_OPCODE, words: vec![PRINTS_GOOSE_EYE, bands, width.to_bits(), threads.to_bits()] })
            }
            PatternLook::DiamondBrocade { width, length, split, threads } => {
                Some(LookLowering { opcode: PRINTS_OPCODE, words: vec![PRINTS_BROCADE, width.to_bits(), length.to_bits(), split.to_bits(), threads.to_bits()] })
            }
            PatternLook::Houndstooth { teeth, threads } => {
                Some(LookLowering { opcode: PRINTS_OPCODE, words: vec![PRINTS_HOUNDSTOOTH, teeth, threads.to_bits()] })
            }
            PatternLook::Chevron { columns, dash, threads } => {
                Some(LookLowering { opcode: PRINTS_OPCODE, words: vec![PRINTS_CHEVRON, columns, dash, threads.to_bits()] })
            }
            PatternLook::Knit { fuzz, slant, wander } => {
                Some(LookLowering { opcode: KNIT_OPCODE, words: vec![fuzz.to_bits(), slant.to_bits(), wander.to_bits()] })
            }
            PatternLook::Checker { variation, dark } => {
                Some(LookLowering { opcode: GEO_OPCODE, words: vec![GEO_CHECKER, variation.to_bits(), dark.to_bits()] })
            }
            PatternLook::Stripes { width, softness, slant } => {
                Some(LookLowering { opcode: GEO_OPCODE, words: vec![GEO_STRIPES, width.to_bits(), softness.to_bits(), slant.cast_unsigned()] })
            }
            PatternLook::HalftoneDots { dots, size, tone } => {
                Some(LookLowering { opcode: GEO_OPCODE, words: vec![GEO_HALFTONE_DOTS, dots, size.to_bits(), tone as u32] })
            }
            PatternLook::WaveScales { rings, line, outline, shade } => {
                Some(LookLowering { opcode: GEO_OPCODE, words: vec![GEO_WAVE_SCALES, rings, line.to_bits(), outline.to_bits(), shade.to_bits()] })
            }
            PatternLook::Gradient { direction, mirror, curve } => {
                Some(LookLowering { opcode: GEO_OPCODE, words: vec![GEO_GRADIENT, direction as u32, u32::from(mirror), curve.to_bits()] })
            }
            PatternLook::RoundGradient { around, centre_x, centre_y, angle, radius } => Some(LookLowering {
                opcode: GEO_OPCODE,
                words: vec![GEO_ROUND_GRADIENT, u32::from(around), centre_x.to_bits(), centre_y.to_bits(), angle.to_bits(), radius.to_bits()],
            }),
        }
    }

    /// A weave of `style`, turned 45° when `diagonal`, pushed around by `disorder` (Twill only)
    fn weave(style: u32, diagonal: bool, disorder: f32) -> LookLowering {
        LookLowering { opcode: WEAVE_OPCODE, words: vec![style, u32::from(diagonal), disorder.to_bits()] }
    }

    /// The record's words for a look drawn through a projection that tiles every `period` repeats
    pub(super) fn record(&self, period: Option<u32>) -> Vec<u32> {
        let mut record = vec![0; FIRST_FAMILY_WORD];
        record[PERIOD_WORD] = period.unwrap_or(0);
        record.extend_from_slice(&self.words);
        record
    }
}
