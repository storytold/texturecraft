//! Scratch stamps, one per job: a dense worn field, a few deep gouges, a rubbed wear patch and sparse hairlines

use std::f32::consts::PI;

use texturecraft_texel::noise;

use super::super::{
    AA, AlphaControl, AlphaOption, BREAKUP, DENSITY, GRUNGE, Gen, LibraryAlphaParams, SEED_OPTION, ShapeDef, THICKNESS, fbm, len, random_seed, rnd, smoothstep,
    soft_fill,
};
use super::scratch_layout::ScratchLayout;
use super::scratch_lens::ScratchLens;
use super::scratch_look::ScratchLook;
use super::scratch_spread::ScratchSpread;
use super::{border, bounds, culling, inside, value};

/// How sharply a cell-hashed scratch narrows to its ends
const CELL_END_EXPONENT: f32 = 0.6;
/// The span of turns off the axis cell-hashed scratches spread over, as a share of their look's spread at Breakup 1
const CELL_TURN_SPAN: f32 = 2.2;
/// How much further the share of scratches that stray turn
const STRAY_TURN: f32 = 1.8;
/// How far out a cell's scratches can be from it, in cells, with culling off
const UNCULLED_CELLS: i32 = 12;

const GOUGES: AlphaOption = AlphaOption::new(AlphaControl::Count, "Gouge count", 1.0, 24.0, 9.0);
const HAIRLINES: AlphaOption = AlphaOption::new(AlphaControl::Count, "Line count", 1.0, 96.0, 46.0);

pub(super) const SHAPES: &[ShapeDef] = &[
    ("scratch_field", "Scratch field", GRUNGE, &[SEED_OPTION, DENSITY, THICKNESS, BREAKUP], scratch_field),
    ("deep_gouges", "Deep gouges", GRUNGE, &[SEED_OPTION, GOUGES, THICKNESS, BREAKUP], deep_gouges),
    ("rubbed_wear_patch", "Rubbed wear patch", GRUNGE, &[SEED_OPTION, DENSITY, THICKNESS, BREAKUP], rubbed_wear_patch),
    ("sparse_hairlines", "Sparse hairlines", GRUNGE, &[SEED_OPTION, HAIRLINES, THICKNESS, BREAKUP], sparse_hairlines),
];

const FIELD: ScratchLook = ScratchLook {
    layout: ScratchLayout::Cells { across: 0.05, along: 0.13, per_cell: 3, ellipse: [0.74, 0.7], kept_outside: 0.4, rubbed: false, centre_glow: 0.5 },
    seed: 11,
    spread: 0.26,
    half_length: ScratchSpread { low: 0.03, high: 0.24, gamma: 2.0 },
    half_width: ScratchSpread { low: 0.0026, high: 0.0075, gamma: 2.5 },
    depth: [0.6, 1.0],
    profile: 0.75,
    value_fade: 0.4,
};

const RUBBED: ScratchLook = ScratchLook {
    layout: ScratchLayout::Cells { across: 0.024, along: 0.3, per_cell: 2, ellipse: [0.66, 0.74], kept_outside: 0.3, rubbed: true, centre_glow: 0.0 },
    seed: 23,
    spread: 0.01,
    half_length: ScratchSpread { low: 0.22, high: 0.56, gamma: 1.0 },
    half_width: ScratchSpread { low: 0.002, high: 0.012, gamma: 2.0 },
    depth: [0.25, 1.0],
    profile: 0.8,
    value_fade: 0.25,
};

const GOUGED: ScratchLook = ScratchLook {
    layout: ScratchLayout::List { count: GOUGES, row: false, end_exponent: 1.1, tilt: 0.25 },
    seed: 37,
    spread: 0.55,
    half_length: ScratchSpread { low: 0.46, high: 0.72, gamma: 0.8 },
    half_width: ScratchSpread { low: 0.021, high: 0.036, gamma: 1.0 },
    depth: [0.85, 1.0],
    profile: 0.55,
    value_fade: 0.0,
};

const HAIRLINE: ScratchLook = ScratchLook {
    layout: ScratchLayout::List { count: HAIRLINES, row: true, end_exponent: 0.8, tilt: 0.03 },
    seed: 53,
    spread: 0.012,
    half_length: ScratchSpread { low: 0.26, high: 0.5, gamma: 0.8 },
    half_width: ScratchSpread { low: 0.003, high: 0.008, gamma: 2.0 },
    depth: [0.35, 1.0],
    profile: 0.55,
    value_fade: 1.3,
};

/// Hundreds of hairlines crossing in a fine mesh, packed in a central ellipse with short fragments out to the border
fn scratch_field(params: &LibraryAlphaParams) -> Gen {
    scratches(params, FIELD)
}

/// A few long deep gouges with a rounded profile and a bright core, fanned so they cross
fn deep_gouges(params: &LibraryAlphaParams) -> Gen {
    scratches(params, GOUGED)
}

/// Parallel streaks rubbed into a patch, eaten through by ragged holes (Breakup: how much is worn away)
fn rubbed_wear_patch(params: &LibraryAlphaParams) -> Gen {
    scratches(params, RUBBED)
}

/// Separate near-parallel hairlines spread evenly across the stamp, fading out at both ends
fn sparse_hairlines(params: &LibraryAlphaParams) -> Gen {
    scratches(params, HAIRLINE)
}

/// The scratches of one look, in a frame whose axis is near vertical: hashed per lattice cell round each pixel, or laid out once as a list
fn scratches(params: &LibraryAlphaParams, look: ScratchLook) -> Gen {
    let seed = random_seed(params) + look.seed;
    let thickness = THICKNESS.value(params);
    let breakup = BREAKUP.value(params);
    let tilt = match look.layout {
        ScratchLayout::List { tilt, .. } => tilt,
        // Cell looks lean their axis over this full range off vertical, in radians
        ScratchLayout::Cells { .. } => 0.25,
    };
    // Near vertical: the stamp turns anyway
    let base = PI / 2.0 + (rnd(0, 9, seed) - 0.5) * tilt;
    let (ux, uy) = (base.cos(), base.sin());
    // Scratches fade out towards the rim, from about 0.93 to 1.07 out
    let finish = move |x: f32, y: f32, strength: f32| strength * (1.0 - smoothstep(0.86, 0.98, len(x, y) * 0.92)) * border(x, y);

    match look.layout {
        ScratchLayout::Cells { across, along, per_cell, ellipse, kept_outside, rubbed, centre_glow } => {
            let density = DENSITY.value(params).sqrt();
            let (cell_across, cell_along) = (across / density, along / density);
            // The farthest a scratch reaches from its centre across and along the axis: its longest length turned its furthest, plus its width
            let longest = look.half_length.high.min(1.9 * cell_along);
            let widest = (look.half_width.high * thickness).max(AA * 0.5);
            let furthest_turn = (0.5 * look.spread * CELL_TURN_SPAN * STRAY_TURN * (0.3 + 0.7 * breakup)).min(PI / 2.0);
            let (cells_across, cells_along) = if culling() {
                (((longest * furthest_turn.sin() + widest) / cell_across).ceil() as i32, ((longest + widest) / cell_along).ceil() as i32)
            } else {
                (UNCULLED_CELLS, UNCULLED_CELLS)
            };
            Box::new(move |x, y| {
                // Frame coordinates: across and along the scratch axis
                let (frame_across, frame_along) = (x * uy - y * ux, x * ux + y * uy);
                let (ix0, iy0) = ((frame_across / cell_across).floor() as i32, (frame_along / cell_along).floor() as i32);

                // Only the cells within a scratch's reach of the pixel can touch it
                let mut out = 0.0f32;
                for dj in -cells_along..=cells_along {
                    for di in -cells_across..=cells_across {
                        let (ix, iy) = (ix0 + di, iy0 + dj);
                        for k in 0..per_cell {
                            let cell_hash = |n: u32| noise::cell_hash(ix, iy, (k * 16 + n) as i32, seed);
                            let (scratch_across, scratch_along) = ((ix as f32 + cell_hash(0)) * cell_across, (iy as f32 + cell_hash(1)) * cell_along);
                            let ellipse_reach = len(scratch_across / ellipse[0], scratch_along / ellipse[1]);
                            // Everything inside the ellipse, a thinning share of short faint fragments outside
                            let keep = if ellipse_reach < 1.0 { 1.0 } else { kept_outside * (1.0 - smoothstep(1.0, 1.6, ellipse_reach)) };
                            if cell_hash(2) >= keep {
                                continue;
                            }

                            // A share of 0.15 of the scratches stray 1.8 times further off the axis; those outside the ellipse are under half as long
                            let outside = ellipse_reach >= 1.0;
                            let stray = if cell_hash(3) < 0.15 { STRAY_TURN } else { 1.0 };
                            let angle = (cell_hash(4) - 0.5) * look.spread * CELL_TURN_SPAN * stray * (0.3 + 0.7 * breakup);
                            let half_length = (look.half_length.at(cell_hash(5)) * if outside { 0.45 } else { 1.0 }).min(1.9 * cell_along);
                            // Skip a scratch whose box, with 0.05 to spare, misses the pixel
                            if culling() && (frame_across - scratch_across).abs().max((frame_along - scratch_along).abs()) > half_length + 0.05 {
                                continue;
                            }

                            let lens = ScratchLens {
                                centre: [scratch_across, scratch_along],
                                direction: [angle.sin(), angle.cos()],
                                half_length,
                                half_width: look.half_width.at(cell_hash(6)) * thickness,
                                // Fragments outside the ellipse are fainter
                                depth: (look.depth[0] + (look.depth[1] - look.depth[0]) * cell_hash(7))
                                    * if outside { 0.55 } else { 1.0 }
                                    * (1.0 - centre_glow * ellipse_reach.clamp(0.0, 1.0).powi(2)),
                                // The widest point sits up to 0.35 of the half length off the middle
                                skew: (cell_hash(8) - 0.5) * 0.7,
                            };
                            let mut scratch = lens.value(frame_across, frame_along, look.profile, CELL_END_EXPONENT, look.value_fade);
                            if scratch > 0.0 && breakup > 0.0 && !rubbed {
                                // A few scratches break up along their length, in about three runs, more of them gone with Breakup
                                let along_scratch =
                                    ((frame_across - scratch_across) * lens.direction[0] + (frame_along - scratch_along) * lens.direction[1]) / half_length;
                                let run_noise = value(along_scratch * 3.0 + cell_hash(9) * 50.0, k as f32 * 7.1, 0.5, seed);
                                scratch *= smoothstep(0.12 * breakup - 0.08, 0.12 * breakup + 0.08, run_noise);
                            }
                            out = out.max(scratch);
                        }
                    }
                }

                if rubbed {
                    // The rubbed patch, 0.7 across by 0.8 along: a brighter middle, ragged holes and bitten borders
                    let reach = len(frame_across / 0.7, frame_along / 0.8);
                    let wear_noise = fbm(x * 11.0 + 1.3, y * 11.0, 3.0, 3, seed) + 0.45 * (fbm(x * 38.0, y * 38.0, 5.0, 2, seed) - 0.5);
                    // More is eaten away towards the patch's edge and with Breakup; the middle glows and carries a faint 0.22 sheen
                    let threshold = 0.4 + 0.22 * smoothstep(0.2, 1.1, reach) + 0.06 * (breakup - 1.0);
                    let eaten = soft_fill((threshold - wear_noise) * 0.15, 1.0);
                    let glow = 1.0 - smoothstep(0.2, 1.15, reach);
                    let sheen = 0.22 * glow * (0.7 + 0.3 * fbm(frame_across * 40.0, frame_along * 2.0, 8.0, 2, seed));
                    out = (out * (0.45 + 0.55 * glow)).max(sheen) * eaten;
                }
                finish(x, y, out)
            })
        }
        ScratchLayout::List { count, row, end_exponent, .. } => {
            let count = count.value(params) as u32;
            let mut lenses = Vec::new();
            for i in 0..count {
                let (scratch_across, scratch_along, angle) = if row {
                    // Stratified across the middle 1.56 so lines stay apart, centres within 0.2 of the middle along
                    let scratch_across = -0.78 + 1.56 * (i as f32 + 0.2 + 0.6 * rnd(i, 0, seed)) / count as f32;
                    (scratch_across, (rnd(i, 1, seed) - 0.5) * 0.4, (rnd(i, 2, seed) - 0.5) * look.spread * (0.3 + 0.7 * breakup))
                } else {
                    // Fanned round the axis from centres over the middle 1.35 by 0.7, leaning against their offset so they cross
                    let scratch_across = (rnd(i, 0, seed) - 0.5) * 1.35;
                    (scratch_across, (rnd(i, 1, seed) - 0.5) * 0.7, (rnd(i, 2, seed) - 0.5) * 2.0 * look.spread * (0.3 + 0.7 * breakup) - scratch_across * 0.35)
                };
                let mut half_length = look.half_length.at(rnd(i, 3, seed));
                let half_width = look.half_width.at(rnd(i, 4, seed)) * thickness;
                let depth = look.depth[0] + (look.depth[1] - look.depth[0]) * rnd(i, 5, seed);
                // The widest point sits up to 0.4 of the half length off the middle
                let skew = (rnd(i, 6, seed) - 0.5) * 0.8;
                let centre = [scratch_across * uy + scratch_along * ux, -scratch_across * ux + scratch_along * uy];
                let direction = [(base + angle).cos(), (base + angle).sin()];

                // Shorten by a tenth at a time, up to six times, until both ends sit within 1.12 of the middle
                for _ in 0..6 {
                    let end_reach = len(centre[0] + direction[0] * half_length, centre[1] + direction[1] * half_length)
                        .max(len(centre[0] - direction[0] * half_length, centre[1] - direction[1] * half_length));
                    if end_reach <= 1.12 {
                        break;
                    }

                    half_length *= 0.9;
                }

                let ends = [
                    [centre[0] - direction[0] * half_length, centre[1] - direction[1] * half_length],
                    [centre[0] + direction[0] * half_length, centre[1] + direction[1] * half_length],
                ];
                lenses.push((bounds(&ends, half_width + 2.0 * AA), ScratchLens { centre, direction, half_length, half_width, depth, skew }));
            }

            Box::new(move |x, y| {
                let out = lenses
                    .iter()
                    .filter(|(bounds, _)| inside(bounds, x, y))
                    .map(|(_, lens)| lens.value(x, y, look.profile, end_exponent, look.value_fade))
                    .fold(0.0f32, f32::max);
                finish(x, y, out)
            })
        }
    }
}
