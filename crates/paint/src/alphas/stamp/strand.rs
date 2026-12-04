//! Fur tuft: strands of fur combed into pointed locks

use std::f32::consts::PI;

use super::super::{AA, AlphaControl, AlphaOption, BREAKUP, Gen, LibraryAlphaParams, THICKNESS, fill, random_seed, rnd, smoothstep};
use super::{along, border, bounds, inside, polyline};

pub(super) const STRANDS: AlphaOption = AlphaOption::new(AlphaControl::Count, "Strand count", 1.0, 96.0, 60.0);

/// Points along each strand, from its root to its tip
const STRAND_NODES: usize = 8;
/// How far below the middle the roots start
const ROOT_DEPTH: f32 = 0.9;
/// How far from the middle a strand may reach before it is shrunk towards its root
const STRAND_REACH: f32 = 0.94;

/// One strand of fur, from its root to its tip
struct Strand {
    points: [[f32; 2]; STRAND_NODES],
    /// Half width at each point
    widths: [f32; STRAND_NODES],
    /// Tone of the strand's tip
    bright: f32,
    bounds: [f32; 4],
}

/// A combed tuft of fur: strands gathered into pointed locks that meet at their tips, lighter at the tips and fading into the root
pub(super) fn fur_tuft(params: &LibraryAlphaParams) -> Gen {
    let seed = random_seed(params);
    let thickness = THICKNESS.value(params);
    let breakup = BREAKUP.value(params);

    // The locks lean together and all curl one way
    const LOCKS: u32 = 5;
    let lean = (rnd(0, 40, seed) - 0.5) * 0.5;
    // [direction, length, sway, curl, width] of each lock
    let locks: Vec<[f32; 5]> = (0..LOCKS)
        .map(|lock| {
            let place = (lock as f32 + 0.5) / LOCKS as f32 - 0.5;
            let direction = lean + place * (0.35 + 0.25 * breakup) + (rnd(lock, 0, seed) - 0.5) * 0.15;
            let curl = (0.12 + 0.12 * rnd(lock, 3, seed)) * (0.5 + breakup) * if lean >= 0.0 { 1.0 } else { -1.0 };
            [
                direction,
                1.35 + 0.35 * rnd(lock, 1, seed) - 0.45 * direction.abs(),
                (rnd(lock, 2, seed) - 0.5) * 0.12 * (0.5 + breakup),
                curl,
                0.05 + 0.05 * rnd(lock, 4, seed),
            ]
        })
        .collect();

    // Strands rise from a root band along the bottom and follow their lock
    let mut strands: Vec<Strand> = (0..STRANDS.value(params) as u32)
        .map(|i| {
            let lock = ((rnd(i, 0, seed) * LOCKS as f32) as u32).min(LOCKS - 1);
            let [direction, length, sway, curl, width] = locks[lock as usize];
            // Roots spread 0.3 round their lock's place along a band 0.06 deep at the bottom
            let root =
                [(rnd(i, 1, seed) + rnd(i, 2, seed) - 1.0) * 0.3 + ((lock as f32 + 0.5) / LOCKS as f32 - 0.5) * 0.3, -ROOT_DEPTH + 0.06 * rnd(i, 3, seed)];
            let across = (rnd(i, 5, seed) - 0.5) * 2.0 * width;
            // Some strands end early
            let reach = 0.7 + 0.3 * rnd(i, 4, seed);
            let (dx, dy) = (direction.sin(), direction.cos());
            let mut points = [[0.0; 2]; STRAND_NODES];
            for (k, point) in points.iter_mut().enumerate() {
                let s = k as f32 / (STRAND_NODES - 1) as f32 * reach;
                let lateral = sway * (PI * s).sin() + curl * s.powi(3) + across * (PI * s.min(1.0).powf(0.7)).sin() * (1.0 - s).max(0.0).sqrt();
                *point = [root[0] * (1.0 - s) + dx * s * length + dy * lateral, root[1] + dy * s * length - dx * lateral];
            }

            // A strand reaching past the stamp shrinks towards its root
            let reach_out = points.iter().fold(0.0f32, |m, p| m.max(p[0].abs()).max(p[1].abs()));
            if reach_out > STRAND_REACH {
                let shrink = (STRAND_REACH + ROOT_DEPTH) / (reach_out + ROOT_DEPTH);
                points = points.map(|p| [root[0] + (p[0] - root[0]) * shrink, root[1] + (p[1] - root[1]) * shrink]);
            }

            // Half widths 0.008 to 0.015 at the root at Thickness 1, tapering to a 0.0005 tip
            let root_width = (0.008 + 0.007 * rnd(i, 7, seed)) * thickness;
            let widths = std::array::from_fn(|k| root_width * (1.0 - k as f32 / (STRAND_NODES - 1) as f32).powf(0.9) + 0.0005);
            Strand { points, widths, bright: 0.7 + 0.3 * rnd(i, 8, seed), bounds: bounds(&points, root_width + AA) }
        })
        .collect();

    // Dim strands behind, bright ones in front
    strands.sort_by(|a, b| a.bright.total_cmp(&b.bright));

    // Each strand is darker at its edges than along its core
    Box::new(move |x, y| {
        let mut out = 0.0f32;
        for strand in strands.iter().filter(|strand| inside(&strand.bounds, x, y)) {
            let (sd, s) = polyline(x, y, &strand.points, &strand.widths);
            let cover = fill(sd);
            if cover > 0.0 {
                // The core is the middle 0.7 of the width; strands brighten from half tone at the root and darken to 0.65 at their edges
                let core = (-sd / (along(&strand.widths, s) * 0.7).max(1e-4)).clamp(0.0, 1.0);
                out = out * (1.0 - cover) + cover * strand.bright * (0.5 + 0.5 * s.powf(0.7)) * (0.65 + 0.35 * core);
            }
        }
        // The roots fade in over the bottom of the stamp
        out * smoothstep(-0.95, -0.78, y) * border(x, y)
    })
}
