//! Seam stitches (height): hand-sewn overcast stitches of three twisted plies over a seam between two soft cloth panels

use std::f32::consts::{PI, TAU};

use super::super::{
    AlphaControl, AlphaOption, BREAKUP, Gen, HARD, LibraryAlphaParams, SEED_OPTION, ShapeDef, THICKNESS, fbm, fill, len, random_seed, rnd, seg, smoothstep,
};
use super::seam_stitch::{CURVE_POINTS, SeamStitch};
use super::{FAR, border, bounds, inside, value};

const STITCHES: AlphaOption = AlphaOption::new(AlphaControl::Count, "Stitch count", 1.0, 20.0, 7.0);

pub(super) const SHAPES: &[ShapeDef] = &[("seam_stitches", "Seam stitches", HARD, &[SEED_OPTION, STITCHES, THICKNESS, BREAKUP], seam_stitches)];

/// Added to the user's seed so each look draws its own pattern
const SEAM_SEED: u32 = 301;
/// A stitch's lean jitter at Breakup 1: two factors, multiplied in this order so the look keeps its exact rounding
const LEAN_JITTER: [f32; 2] = [0.32, 3.0];
/// How far each needle hole sits above or below the seam, in stamp units
const RISE: f32 = 0.17;
/// How far each cloth panel reaches from the seam, in stamp units
const PANEL_HALF_WIDTH: f32 = 0.3;
/// How far the cloth dips along the fold
const FOLD_DEPTH: f32 = 0.55;
/// The fold's half width, in stamp units
const FOLD_WIDTH: f32 = 0.018;
/// The cloth's height under the thread
const CLOTH_LEVEL: f32 = 0.2;
/// How far off a thread the cloth's bunching has faded under half an 8-bit level
const BUNCH_FADE: f32 = 0.07;
/// Plies twisted into each thread
const PLIES: u32 = 3;
/// How far a ply swings off the thread's middle, as a share of the thread's half width
const PLY_SWING: f32 = 0.5;
/// A ply's half width, as a share of the thread's half width
const PLY_HALF_WIDTH: f32 = 0.52;
/// A ply's base height, then how much the helix, its round profile and its fibres add
const PLY_HEIGHT: [f32; 4] = [0.55, 0.22, 0.3, 0.12];

/// Hand-sewn stitches over a seam: every stitch its own spacing, lean, rise, bow, tension and twist (Breakup: how uneven)
fn seam_stitches(params: &LibraryAlphaParams) -> Gen {
    let seed = random_seed(params) + SEAM_SEED;
    let count = STITCHES.value(params) as u32;
    let thickness = THICKNESS.value(params);
    let breakup = BREAKUP.value(params);
    // Width of the stamp the stitches spread over, in stamp units
    let span = 1.56;
    let pitch = span / count as f32;
    // The thread's half width at Thickness 1 and its slant, both capped so stitches never touch
    let thread_half_width = (0.036 * thickness).min(pitch * 0.26);
    let slant = (0.075f32).min(pitch * 0.33);

    // The seam wanders up to 0.025 either way at Breakup 1
    let seam_y = move |x: f32| 0.025 * breakup * (fbm(x * 1.3, 0.5, 31.0, 2, seed) - 0.5) * 2.0;

    let stitches: Vec<SeamStitch> = (0..count)
        .map(|i| {
            // At Breakup 1 a stitch slides up to 0.12 of the pitch, its rise varies by a tenth and each hole moves up to 0.01
            let jitter = |k: u32| rnd(i, k, seed) - 0.5;
            let cx = -span / 2.0 + (i as f32 + 0.5) * pitch + jitter(0) * 0.24 * pitch * breakup;
            let cy = seam_y(cx);
            let lean = slant * (1.0 + jitter(2) * LEAN_JITTER[0] * breakup * LEAN_JITTER[1]);
            let rise = RISE * (1.0 + jitter(3) * 0.2 * breakup);
            let low_hole = [cx - lean + jitter(4) * 0.02 * breakup, cy - rise + jitter(5) * 0.02 * breakup];
            let high_hole = [cx + lean + jitter(6) * 0.02 * breakup, cy + rise + jitter(7) * 0.02 * breakup];
            let length = len(high_hole[0] - low_hole[0], high_hole[1] - low_hole[1]);
            let normal = [-(high_hole[1] - low_hole[1]) / length, (high_hole[0] - low_hole[0]) / length];

            // The thread pulled into a slight curve, bowing up to 0.035 at Breakup 1
            let bow = jitter(8) * 0.07 * breakup;
            let bow_point = [(low_hole[0] + high_hole[0]) / 2.0 + normal[0] * bow, (low_hole[1] + high_hole[1]) / 2.0 + normal[1] * bow];
            let curve = std::array::from_fn(|k| {
                let t = k as f32 / (CURVE_POINTS - 1) as f32;
                let (u, v, w) = ((1.0 - t) * (1.0 - t), 2.0 * (1.0 - t) * t, t * t);
                [u * low_hole[0] + v * bow_point[0] + w * high_hole[0], u * low_hole[1] + v * bow_point[1] + w * high_hole[1]]
            });

            // Width varies by 0.11 and tone by 0.06 either way at Breakup 1; one ply twist runs 3.6 half widths, give or take an eighth
            let width = thread_half_width * (1.0 + jitter(9) * 0.22 * breakup);
            SeamStitch {
                curve,
                holes: [low_hole, high_hole],
                length,
                width,
                tone: 1.0 + jitter(10) * 0.12 * breakup,
                twist: 3.6 * width * (1.0 + jitter(11) * 0.25),
                phase: rnd(i, 12, seed) * TAU,
                bounds: bounds(&curve, width * 2.2 + BUNCH_FADE),
            }
        })
        .collect();

    Box::new(move |x, y| {
        let across = y - seam_y(x);
        // Two panels butted at a soft fold, their edges wavering 0.03, ending 0.72 to 0.93 out either side, with a fine cloth tooth
        let edge = PANEL_HALF_WIDTH + 0.03 * (fbm(x * 4.0, 1.5, 32.0, 2, seed) - 0.5) * 2.0;
        let band = (1.0 - smoothstep(edge - 0.12, edge + 0.03, across.abs()))
            * (1.0 - smoothstep(0.72, 0.93, x.abs() + 0.05 * (fbm(y * 5.0, 2.5, 37.0, 2, seed) - 0.5)));
        let fold = 1.0 - FOLD_DEPTH * (-(across / FOLD_WIDTH).powi(2)).exp();
        let cloth = 0.012 * (value(x * 150.0, y * 150.0, 33.0, seed) - 0.5) + 0.03 * (fbm(x * 9.0, y * 9.0, 34.0, 2, seed) - 0.5);
        let mut fabric = (CLOTH_LEVEL + cloth) * fold * band;

        let (mut thread, mut near) = (-1.0f32, FAR);
        for (i, stitch) in stitches.iter().enumerate().filter(|(_, stitch)| inside(&stitch.bounds, x, y)) {
            // The nearest point on the curve: distance, where along it 0..1, and which side
            let (mut best, mut position, mut side) = (FAR, 0.0f32, 1.0f32);
            for (k, pair) in stitch.curve.windows(2).enumerate() {
                let (a, b) = (pair[0], pair[1]);
                let (distance, t) = seg(x, y, a, b);
                if distance < best {
                    best = distance;
                    position = (k as f32 + t) / (CURVE_POINTS - 1) as f32;
                    side = if (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) >= 0.0 { 1.0 } else { -1.0 };
                }
            }
            // The thread thins to 0.6 of its width and dives into the holes at both ends; 1.02 lets the twist run a little past them
            let dive = (PI * position.clamp(0.0, 1.0)).sin().max(0.0).powf(0.45);
            let width_here = stitch.width * (0.6 + 0.4 * dive);
            let across_thread = side * best / width_here;
            let along = position * stitch.length * 1.02;

            // Plies on a helix: each swings across the thread and dips behind its neighbours
            let mut height = -1.0f32;
            for k in 0..PLIES {
                let angle = TAU * along / stitch.twist + stitch.phase + k as f32 * TAU / PLIES as f32;
                let ply_across = (across_thread - PLY_SWING * angle.cos()) / PLY_HALF_WIDTH;
                if ply_across.abs() < 1.0 {
                    let profile = (1.0 - ply_across * ply_across).max(0.0).sqrt();
                    // Fibres run along each ply, a little finer than the thread is wide
                    let fibre = value(ply_across * 4.0 + k as f32 * 17.0 + i as f32 * 5.3, along / stitch.width * 0.8, 35.0, seed);
                    height = height.max(PLY_HEIGHT[0] + PLY_HEIGHT[1] * angle.sin() + PLY_HEIGHT[2] * profile + PLY_HEIGHT[3] * (fibre - 0.5));
                }
            }
            // The thread sinks to 0.55 of its height where it dives
            let height = height * (0.55 + 0.45 * dive) * stitch.tone;
            let cover = fill(across_thread.abs() * width_here - width_here);
            if cover > 0.0 {
                thread = thread.max(height * cover + fabric * (1.0 - cover));
            }
            near = near.min(best - width_here);
            // The cloth dimples 0.7 deep at each needle hole
            for hole in stitch.holes {
                fabric *= 1.0 - 0.7 * (-(len(x - hole[0], y - hole[1]) / (stitch.width * 0.9)).powi(2)).exp();
            }
        }

        // The cloth bunches 0.06 high within about 0.02 of the thread; faint 0.06 fuzz fibres stray within about 0.012 of it
        let bunch = 0.06 * (-near.max(0.0) / 0.02).exp() * band;
        let fuzz_noise = value(x * 30.0 + y * 12.0, y * 30.0 - x * 12.0, 36.0, seed);
        let fuzz = if near > 0.0 { 0.06 * smoothstep(0.93, 0.98, 1.0 - (fuzz_noise * 2.0 - 1.0).abs()) * (-near / 0.012).exp() } else { 0.0 };
        let base = fabric + bunch + fuzz;
        let out = if thread >= 0.0 { thread.max(base) } else { base };
        out.clamp(0.0, 1.0) * border(x, y)
    })
}
