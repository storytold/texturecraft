//! Paint chips: flat flakes of paint knocked off a surface

use std::f32::consts::{PI, TAU};

use super::super::{AlphaControl, AlphaOption, BREAKUP, Gen, LibraryAlphaParams, fill, len, random_seed, rnd};
use super::{border, bounds, inside, polar, polygon, value_fbm};

pub(super) const CHIPS: AlphaOption = AlphaOption::new(AlphaControl::Count, "Chip count", 1.0, 96.0, 30.0);
pub(super) const CHIP_SIZE: AlphaOption = AlphaOption::new(AlphaControl::Scale, "Chip size", 0.25, 2.0, 1.0);

/// One jagged flake of paint
struct Chip {
    centre: [f32; 2],
    radius: f32,
    corners: Vec<[f32; 2]>,
    bounds: [f32; 4],
}

impl Chip {
    /// One to four big jagged flakes first, then smaller ones, most gathered round the edge of an earlier chip and the rest scattered
    fn list(params: &LibraryAlphaParams) -> Vec<Chip> {
        let seed = random_seed(params);
        let count = CHIPS.value(params) as u32;
        let size = CHIP_SIZE.value(params);
        let big_count = (count / 8 + 1).clamp(1, 4) as usize;

        let mut chips: Vec<Chip> = Vec::new();
        for i in 0..count {
            let scattered = |reach: f32| polar([0.0, 0.0], rnd(i, 1, seed) * TAU, reach * rnd(i, 2, seed).sqrt());
            // Big chips 0.16 to 0.26 across the middle, the rest 0.012 to 0.13 and mostly small
            let (radius, centre) = if (i as usize) < big_count {
                ((0.16 + 0.1 * rnd(i, 0, seed)) * size, scattered(0.45))
            } else {
                let radius = (0.012 + 0.11 * rnd(i, 0, seed).powf(1.8)) * size;
                // Most of the smaller chips gather round the edge of an earlier one
                match chips.get((rnd(i, 4, seed) * big_count as f32) as usize).filter(|_| rnd(i, 3, seed) < 0.7) {
                    Some(host) => {
                        let (angle, distance) = (rnd(i, 1, seed) * TAU, host.radius * (1.05 + 0.9 * rnd(i, 2, seed)) + radius);
                        (radius, polar(host.centre, angle, distance))
                    }
                    None => (radius, scattered(0.85)),
                }
            };

            // Chips shrink to end by 0.9 from the middle, and those centred past 0.86 or left under 0.006 are dropped
            let reach = len(centre[0], centre[1]);
            let radius = if reach < 0.86 { radius.min(0.9 - reach) } else { -1.0 };
            if radius <= 0.006 {
                continue;
            }

            // A ring of jittered corners on a squashed ellipse, turned its own way
            let corners_count = 6 + (rnd(i, 5, seed) * 6.0) as u32;
            let (aspect, turn) = (0.55 + 0.45 * rnd(i, 6, seed), rnd(i, 7, seed) * PI);
            let corners: Vec<[f32; 2]> = (0..corners_count)
                .map(|k| {
                    let angle = (k as f32 + 0.7 * (rnd(i * 13 + k, 8, seed) - 0.5)) / corners_count as f32 * TAU;
                    let corner_radius = radius * (0.45 + 0.55 * rnd(i * 13 + k, 9, seed));
                    let (u, v) = (angle.cos() * corner_radius, angle.sin() * corner_radius * aspect);
                    [centre[0] + u * turn.cos() - v * turn.sin(), centre[1] + u * turn.sin() + v * turn.cos()]
                })
                .collect();
            // The box takes in the edge jag too
            let bounds = bounds(&corners, 0.02);
            chips.push(Chip { centre, radius, corners, bounds });
        }

        chips
    }
}

/// Flat flakes of paint knocked off: angular, jagged edged by Breakup
pub(super) fn paint_chips(params: &LibraryAlphaParams) -> Gen {
    let seed = random_seed(params);
    let breakup = BREAKUP.value(params);
    let chips = Chip::list(params);

    Box::new(move |x, y| {
        let mut out = 0.0f32;
        // The edge jag is the same for every chip, so it is read once and only where a chip covers the pixel
        let mut jag = None;
        for chip in &chips {
            if !inside(&chip.bounds, x, y) {
                continue;
            }

            // A fine jag up to 0.008 each way at Breakup 1, smaller on chips under 0.08 across
            let jag = *jag.get_or_insert_with(|| (value_fbm(x * 45.0, y * 45.0, 3.3, 2, seed) - 0.5) * 0.016 * breakup);
            out = out.max(fill(polygon(x, y, &chip.corners) + jag * (chip.radius / 0.08).min(1.0)));
        }
        out * border(x, y)
    })
}
