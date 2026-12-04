//! Dirt blots: ragged blots and rings of dirt with fine specks round them

use std::f32::consts::{PI, TAU};

use texturecraft_texel::noise;

use super::super::{AA, AlphaControl, AlphaOption, BREAKUP, DENSITY, Gen, LibraryAlphaParams, fbm, fill, len, random_seed, rnd, smoothstep};
use super::{border, polar};

pub(super) const BLOTS: AlphaOption = AlphaOption::new(AlphaControl::Count, "Blot count", 1.0, 72.0, 40.0);
pub(super) const BLOT_SIZE: AlphaOption = AlphaOption::new(AlphaControl::Scale, "Blot size", 0.25, 2.0, 1.0);

/// One blot of dirt
struct Blot {
    centre: [f32; 2],
    radius: f32,
    /// Width across over length along its turn, 1 for round
    aspect: f32,
    /// Cosine and sine of the blot's turn
    turn: [f32; 2],
    tone: f32,
    /// The ring's width as a share of the radius, or none for a filled blot
    ring: Option<f32>,
}

/// The radius where the dirt has faded out
const DIRT_REACH: f32 = 0.95;

/// Ragged dirt blots, some stretched or clustered, bitten through with holes; high Breakup turns more of them into rings
pub(super) fn dirt_blots(params: &LibraryAlphaParams) -> Gen {
    let seed = random_seed(params);
    let size = BLOT_SIZE.value(params);
    let density = DENSITY.value(params);
    let breakup = BREAKUP.value(params);
    let rings = 0.15 + 0.7 * smoothstep(1.0, 2.0, breakup);

    let mut blots: Vec<Blot> = Vec::new();
    for i in 0..BLOTS.value(params) as u32 {
        let radius = (0.014 + 0.12 * rnd(i, 2, seed).powf(2.6)) * size;
        let angle = rnd(i, 0, seed) * TAU;
        let parent = blots.get((rnd(i, 6, seed) * blots.len() as f32) as usize).filter(|_| rnd(i, 5, seed) < 0.3);
        let centre = match parent {
            // A cluster: sits on an earlier blot's edge and merges with it
            Some(parent) => polar(parent.centre, angle, parent.radius * 0.9),
            None => polar([0.0, 0.0], angle, 0.78 * rnd(i, 1, seed).sqrt()),
        };
        // Blots, with their ragged edges 1.4 radii out, end by 0.86 from the middle; those left under 0.006 are dropped
        let radius = radius.min((0.86 - len(centre[0], centre[1])) / 1.4);
        if radius < 0.006 {
            continue;
        }

        let aspect = if rnd(i, 7, seed) < 0.6 { 1.0 } else { 0.45 + 0.4 * rnd(i, 8, seed) };
        let turn = rnd(i, 9, seed) * PI;
        let blot_index = blots.len() as u32;
        let ring = (rnd(i, 4, seed) < rings).then(|| 0.07 + 0.08 * rnd(blot_index, 11, seed));
        blots.push(Blot { centre, radius, aspect, turn: [turn.cos(), turn.sin()], tone: 0.3 + 0.7 * rnd(i, 3, seed), ring });
    }

    let warp = 0.7 * (0.4 + 0.6 * breakup.min(1.0));
    Box::new(move |x, y| {
        let reach = len(x, y);
        if reach >= DIRT_REACH {
            return 0.0;
        }

        let mut out = 0.0f32;
        for (i, blot) in blots.iter().enumerate() {
            // Skip blots whose ragged edge, 1.45 radii and a hair more, falls short of the pixel
            let (dx, dy) = ((x - blot.centre[0]) / blot.radius, (y - blot.centre[1]) / blot.radius);
            if dx.abs().max(dy.abs()) > 1.45 + 0.01 / blot.radius {
                continue;
            }

            // Each blot reads its own stretch of the noise
            let noise_offset = i as f32 * 7.31;
            let u = dx * blot.turn[0] + dy * blot.turn[1];
            let v = (-dx * blot.turn[1] + dy * blot.turn[0]) / blot.aspect;
            let (u, v) =
                (u + warp * (fbm(u * 1.3 + noise_offset, v * 1.3, 1.0, 2, seed) - 0.5), v + warp * (fbm(u * 1.3, v * 1.3 + noise_offset, 2.0, 2, seed) - 0.5));
            // An fbm threshold erodes a ragged edge
            let edge_noise = fbm(u * 3.2 + noise_offset, v * 3.2, 3.0, 4, seed) - 0.5;
            let mut sd = (len(u, v) - 1.0 + 0.75 * edge_noise * breakup.min(1.2)) * blot.radius * (blot.aspect + 0.3).min(1.0);
            if blot.ring.is_none() {
                let bite = fbm(u * 2.4 + noise_offset, v * 2.4, 4.0, 3, seed) - 0.5;
                sd = sd.max((bite - (0.22 - 0.06 * breakup.min(2.0))) * blot.radius * 0.8);
            }
            if sd > AA {
                continue;
            }

            let tone = blot.tone * (0.82 + 0.36 * (fbm(x * 16.0, y * 16.0, 5.0 + i as f32, 2, seed) - 0.5));
            let coverage = match blot.ring {
                // A ring, with a faint 0.08 stain left inside it
                Some(width) => {
                    let width = blot.radius * width * (1.0 + 1.2 * edge_noise);
                    fill(sd) * (1.0 - fill(sd + width)) + fill(sd + width) * 0.08
                }
                // A little pigment builds up at the rim
                None => 0.85 * fill(sd) * (1.0 + 0.15 * smoothstep(-0.12 * blot.radius, 0.0, sd)),
            };
            out = out.max((coverage * tone).clamp(0.0, 1.0));
        }

        // Fine specks gather in patches, more of them with Density
        let patch = smoothstep(0.38, 0.62, fbm(x * 2.5, y * 2.5, 8.0, 2, seed));
        // Two layers of specks: cells per stamp unit, share kept at Density 1, and tone
        for (k, (frequency, keep, amount)) in [(55.0, 0.12, 0.8), (120.0, 0.18, 0.55)].into_iter().enumerate() {
            let (distance, id) = specks(x * frequency, y * frequency, seed + 11 * k as u32);
            if id < keep * density * (0.25 + 0.75 * patch) {
                // Each speck's radius 0.12 to 0.34 of its cell and its tone from its id; 0.75 softens its edge
                let radius = 0.12 + 0.22 * (id * 7.31).fract();
                out = out.max(((radius - distance) * frequency * 0.75).clamp(0.0, 1.0) * amount * (0.5 + 0.5 * (id * 13.7).fract()));
            }
        }
        out * (1.0 - smoothstep(0.65, DIRT_REACH, reach)) * border(x, y)
    })
}

/// The nearest of one jittered point per lattice cell around (x, y): its distance and a 0..1 id
fn specks(x: f32, y: f32, seed: u32) -> (f32, f32) {
    let (cx, cy) = (x.floor(), y.floor());
    let mut best = (f32::MAX, 0.0);
    for j in -1..=1 {
        for i in -1..=1 {
            let (ix, iy) = (cx as i32 + i, cy as i32 + j);
            let px = cx + i as f32 + 0.5 + (noise::cell_hash(ix, iy, 0, seed) - 0.5) * 0.8;
            let py = cy + j as f32 + 0.5 + (noise::cell_hash(ix, iy, 1, seed) - 0.5) * 0.8;
            let d = len(px - x, py - y);
            if d < best.0 {
                best = (d, noise::cell_hash(ix, iy, 2, seed));
            }
        }
    }
    best
}
