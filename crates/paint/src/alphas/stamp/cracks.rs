//! Crack stamps, one per job, all height alphas with white the deepest groove: plates, facets, a hairline web and a pebbled grain

use std::f32::consts::{PI, TAU};

use texturecraft_texel::noise;

use super::super::{
    AlphaControl, AlphaOption, BREAKUP, GRUNGE, Gen, LibraryAlphaParams, SEED_OPTION, ShapeDef, THICKNESS, fbm, fill, len, random_seed, smoothstep,
};
use super::crack_border::CrackBorder;
use super::crack_network::CrackNetwork;
use super::{border, groove, value, value_fbm};

/// Moves the crack lattice's origin off the stamp's centre; plates, facets and the web share it
const LATTICE_SHIFT: [f32; 2] = [7.3, 3.1];
/// Moves the pebble lattice's origin off the stamp's centre
const PEBBLE_LATTICE_SHIFT: [f32; 2] = [5.5, 1.7];

const CELL_SIZE: AlphaOption = AlphaOption::new(AlphaControl::Scale, "Cell size", 0.5, 2.0, 1.0);
const PEBBLE_SIZE: AlphaOption = AlphaOption::new(AlphaControl::Scale, "Pebble size", 0.5, 2.0, 1.0);

pub(super) const SHAPES: &[ShapeDef] = &[
    ("crack_plates", "Crack plates", GRUNGE, &[SEED_OPTION, CELL_SIZE, THICKNESS, BREAKUP], crack_plates),
    ("shattered_facets", "Shattered facets", GRUNGE, &[SEED_OPTION, CELL_SIZE, THICKNESS, BREAKUP], shattered_facets),
    ("hairline_crack_web", "Hairline crack web", GRUNGE, &[SEED_OPTION, CELL_SIZE, THICKNESS, BREAKUP], hairline_crack_web),
    ("pebbled_grain", "Pebbled grain", GRUNGE, &[SEED_OPTION, PEBBLE_SIZE, BREAKUP], pebbled_grain),
];

const PLATES: CrackNetwork = CrackNetwork {
    seed: 101,
    frequency: 1.35,
    warp: 0.09,
    jag: 0.006,
    width: 0.015,
    width_spread: 0.9,
    tone: [0.45, 1.0],
    dropped: 0.12,
    reach: [0.55, 1.0],
    facets: false,
    profile: 0.6,
};

const SHARDS: CrackNetwork = CrackNetwork {
    seed: 131,
    frequency: 7.5,
    warp: 0.05,
    jag: 0.003,
    width: 0.0032,
    width_spread: 0.5,
    tone: [0.6, 0.95],
    dropped: 0.08,
    reach: [0.55, 0.75],
    facets: true,
    profile: 0.6,
};

/// A few big plates parted by wide soft grooves that thin out towards the border (dried mud, old plaster)
fn crack_plates(params: &LibraryAlphaParams) -> Gen {
    crack_network(params, PLATES)
}

/// Angular fragments, each a flat facet tilted its own way, bright lines on their borders; loose outlined fragments round the edge
fn shattered_facets(params: &LibraryAlphaParams) -> Gen {
    crack_network(params, SHARDS)
}

/// Grooves along the borders of a jittered cell lattice, thinning towards the rim; with `facets`, each fragment filled as a tilted facet
fn crack_network(params: &LibraryAlphaParams, net: CrackNetwork) -> Gen {
    let seed = random_seed(params) + net.seed;
    let thickness = THICKNESS.value(params);
    let breakup = BREAKUP.value(params);
    let cells_per_unit = net.frequency / CELL_SIZE.value(params);
    let [thin_from, end_at] = net.reach;

    Box::new(move |x, y| {
        // The lattice is bent by a low wobble at 2.2 per stamp unit and a fine jag at 40
        let jag = |z: f32| (value_fbm(x * 40.0, y * 40.0, z, 2, seed) - 0.5) * net.jag * breakup;
        let wx = (fbm(x * 2.2, y * 2.2, 1.0, 2, seed) - 0.5) * 2.0 * net.warp * breakup + jag(2.0);
        let wy = (fbm(x * 2.2, y * 2.2, 4.0, 2, seed) - 0.5) * 2.0 * net.warp * breakup + jag(3.0);
        let (px, py) = ((x + wx) * cells_per_unit + LATTICE_SHIFT[0], (y + wy) * cells_per_unit + LATTICE_SHIFT[1]);
        let nearest_border = CrackBorder::nearest(px, py, seed);
        let distance = nearest_border.distance / cells_per_unit;
        let (shade, tone) = (nearest_border.shared_hash(0, seed), nearest_border.shared_hash(1, seed));

        // Borders thin out towards the stamp edge, which wavers by an eighth either way
        let reach = len(x, y) * (1.0 + 0.25 * (fbm(x * 1.7, y * 1.7, 9.0, 2, seed) - 0.5));
        let taper = 1.0 - smoothstep(thin_from, end_at, reach);
        let tone = net.tone[0] + (net.tone[1] - net.tone[0]) * tone;
        // Widths spread round `width`; thinned borders keep a quarter of their width and 0.35 of their tone
        let half_width = net.width * thickness * (1.0 - net.width_spread * 0.5 + net.width_spread * shade) * (0.25 + 0.75 * taper);
        let tone = tone * (0.35 + 0.65 * taper);
        // At Breakup 0 only half the `dropped` share is left out
        let alive = shade > net.dropped * (0.5 + 0.5 * breakup) && reach < end_at;
        let line = if alive { groove(distance, half_width).powf(net.profile) * tone } else { 0.0 };

        let mut out = line;
        if net.facets {
            // Each fragment a flat facet with its own level and tilt; fragments past the blob keep only an outline
            let cell_hash = |k: i32| noise::cell_hash(nearest_border.cell[0], nearest_border.cell[1], k, seed);
            let centre =
                [(px + nearest_border.to_site[0] - LATTICE_SHIFT[0]) / cells_per_unit, (py + nearest_border.to_site[1] - LATTICE_SHIFT[1]) / cells_per_unit];
            // Fragments end at a ragged radius, each fragment's reach jittered by up to 0.175 of it
            let centre_reach = len(centre[0], centre[1]) * (1.0 + 0.35 * (cell_hash(7) - 0.5));
            let within = centre_reach < thin_from;
            let angle = cell_hash(3) * TAU;
            let level = FACET_LEVEL[0] + FACET_LEVEL[1] * cell_hash(4);
            // The facet's own share of the steepest slope
            let tilt = 0.5 + 0.5 * cell_hash(5);
            let slope = -(nearest_border.to_site[0] * angle.cos() + nearest_border.to_site[1] * angle.sin());
            let facet = (level + tilt * FACET_SLOPE * slope).clamp(FACET_RANGE[0], FACET_RANGE[1]);
            // Facets dim by half from 0.2 to 0.6 out, and reach 0.0005 past the groove's middle so no seam shows
            let facet =
                if within { facet * (1.0 - 0.5 * smoothstep(0.2, 0.6, centre_reach)) * fill(-nearest_border.distance / cells_per_unit + 0.0005) } else { 0.0 };
            // Half the loose fragments round the edge keep their outline
            let outlined = within || (centre_reach < end_at && cell_hash(6) < 0.5);
            out = facet.max(if outlined { line } else { 0.0 });
        }
        out * border(x, y)
    })
}

/// A facet's lowest level, and the most a facet rises above it
const FACET_LEVEL: [f32; 2] = [0.25, 0.3];
/// The steepest facet's rise per cell from its site
const FACET_SLOPE: f32 = 0.4;
/// The lowest and highest a facet may sit
const FACET_RANGE: [f32; 2] = [0.04, 0.8];

/// Cells across a stamp unit at Cell size 1
const WEB_FREQUENCY: f32 = 4.2;
/// How far Breakup 1 bends the web's straight cracks, in stamp units
const WEB_WARP: f32 = 0.02;
/// Half width of a crack: a little over the narrowest groove, so cracks stay one hard line at every size
const WEB_WIDTH: f32 = 0.0034;
/// The web has this many hearts: junctions where it cracked first, set round the middle
const WEB_HEARTS: usize = 3;
/// Each next heart is this much weaker than the one before
const HEART_STEP: f32 = 0.15;
/// How far a heart's pull on the crack tone reaches, in stamp units
const HEART_REACH: f32 = 0.3;
/// Crack tone far from every heart, as a share of the tone at one
const QUIET_TONE: f32 = 0.34;
/// Radius where the web starts to dim, and where it is gone
const WEB_FADE: [f32; 2] = [0.42, 1.08];
/// Share of cells split by a later crack
const SPLIT_SHARE: f32 = 0.04;
/// A splitting crack's tone beside the cell's own cracks
const SPLIT_TONE: f32 = 0.8;
/// The glow's level at a heart
const GLOW: f32 = 0.26;
/// How far the glow reaches from a heart, in cells
const GLOW_REACH: f32 = 0.78;
/// How far from a crack the glow holds up, in stamp units
const GLOW_HUG: f32 = 0.07;
/// The level of the knot on the strongest heart
const KNOT: f32 = 0.36;
/// The radius the knot holds before falling away over as much again
const KNOT_RADIUS: f32 = 0.0105;
/// The texel of the 64 px level, the smallest the knot has to survive; the strongest heart sits on a texel centre
const SMALL_TEXEL: f32 = 2.0 / 64.0;
/// At Breakup 1, the share of the faintest cracks left out
const WEB_DROPPED: f32 = 0.32;
/// At Breakup 1, how much of a faint crack breaks into runs
const WEB_GAPS: f32 = 0.5;

/// Added to the user's seed so each look draws its own pattern
const WEB_SEED: u32 = 151;

/// A fine web of straight hairline cracks, strongest at a few hearts and dimming to nothing at the rim, a low glow pooled at each heart
fn hairline_crack_web(params: &LibraryAlphaParams) -> Gen {
    let seed = random_seed(params) + WEB_SEED;
    let thickness = THICKNESS.value(params);
    let breakup = BREAKUP.value(params);
    let cells_per_unit = WEB_FREQUENCY / CELL_SIZE.value(params);
    let lattice = move |x: f32, y: f32| {
        let wx = (fbm(x * 1.6, y * 1.6, 1.0, 2, seed) - 0.5) * 2.0 * WEB_WARP * breakup;
        let wy = (fbm(x * 1.6, y * 1.6, 4.0, 2, seed) - 0.5) * 2.0 * WEB_WARP * breakup;
        ((x + wx) * cells_per_unit + LATTICE_SHIFT[0], (y + wy) * cells_per_unit + LATTICE_SHIFT[1])
    };

    // Each heart: a seeded spot round the middle, moved onto the junction nearest to it, with its strength
    let hearts: [[f32; 3]; WEB_HEARTS] = std::array::from_fn(|i| {
        // Spread evenly round the middle, each turned up to 0.6 radians and set 0.2 to 0.34 out, then sought within 0.7 cells
        let heart_hash = |k: i32| noise::cell_hash(i as i32, k, 50, seed);
        let angle = (noise::cell_hash(0, 0, 50, seed) + i as f32 / WEB_HEARTS as f32) * TAU + (heart_hash(1) - 0.5) * 1.2;
        let radius = 0.2 + 0.14 * heart_hash(2);
        let [x, y] = nearest_junction(radius * angle.cos(), radius * angle.sin(), 0.7 / cells_per_unit, |x, y| {
            let (px, py) = lattice(x, y);
            CrackBorder::nearest(px, py, seed).site_distance
        });
        [x, y, 1.0 - HEART_STEP * i as f32]
    });
    let [first_x, first_y, _] = hearts[0];
    let offset_from_texel_centre = |v: f32| v - ((v / SMALL_TEXEL).floor() + 0.5) * SMALL_TEXEL;
    let (shift_x, shift_y) = (offset_from_texel_centre(first_x), offset_from_texel_centre(first_y));

    Box::new(move |stamp_x, stamp_y| {
        let (x, y) = (stamp_x + shift_x, stamp_y + shift_y);
        let (px, py) = lattice(x, y);
        let nearest_border = CrackBorder::nearest(px, py, seed);
        let cell_hash = |k: i32| noise::cell_hash(nearest_border.cell[0], nearest_border.cell[1], k, seed);

        // Nearness to the hearts: stress sets the crack tone, the pool sets the glow
        let (mut stress, mut pool) = (0.0f32, 0.0f32);
        for [hx, hy, strength] in hearts {
            let distance = len(x - hx, y - hy);
            stress += strength * (-(distance / HEART_REACH).powi(2)).exp();
            pool += strength * (-(distance * cells_per_unit / GLOW_REACH).powi(2)).exp();
        }
        // The rim wavers by 0.15 of the radius either way
        let reach = len(x, y) * (1.0 + 0.3 * (fbm(x * 1.3, y * 1.3, 9.0, 2, seed) - 0.5));
        let fade = 1.0 - smoothstep(WEB_FADE[0], WEB_FADE[1], reach);
        let level = fade * (QUIET_TONE + (1.0 - QUIET_TONE) * stress.min(1.0));

        // A later crack splits some cells in two, passing up to 0.06 cells off the site and stopping at the cell's own cracks
        let angle = cell_hash(3) * PI;
        let across = nearest_border.to_site[0] * angle.cos() + nearest_border.to_site[1] * angle.sin() + (cell_hash(4) - 0.5) * 0.12;
        let split = cell_hash(2) < SPLIT_SHARE;
        let on_split = split && across.abs() < nearest_border.distance;
        let (crack_distance, own, tone) = if on_split {
            (across.abs() / cells_per_unit, cell_hash(5), SPLIT_TONE)
        } else {
            (nearest_border.distance / cells_per_unit, nearest_border.shared_hash(0, seed), 1.0)
        };

        // Breakup leaves out the faintest cracks and breaks faint ones into runs; each border's tone varies from 0.86 to 1
        let faint = 1.0 - level;
        let runs = smoothstep(0.5, 0.62, fbm(x * 9.0, y * 9.0, 21.0, 2, seed)) * smoothstep(0.3, 0.8, faint);
        let tone = level * tone * (0.86 + 0.14 * nearest_border.shared_hash(1, seed)) * (1.0 - WEB_GAPS * breakup * runs).clamp(0.0, 1.0);
        let line = if own > WEB_DROPPED * breakup * faint { groove(crack_distance, WEB_WIDTH * thickness) * tone } else { 0.0 };

        // The glow: each plate holds its own share of the pool (0.12 to 1, the far side of a split 0.55 of that), so it steps at the cracks
        let share = (0.12 + 0.88 * cell_hash(6).powf(1.5)) * if split && across > 0.0 { 0.55 } else { 1.0 };
        let to_crack = if split { nearest_border.distance.min(across.abs()) } else { nearest_border.distance } / cells_per_unit;
        // Strongest beside the cracks, holding 0.45 far from them
        let hug = 0.45 + 0.55 * (-to_crack / GLOW_HUG).exp();
        let knot = 1.0 - smoothstep(KNOT_RADIUS, KNOT_RADIUS * 2.0, len(x - first_x, y - first_y));
        let glow = (fade * (GLOW * pool * share * hug + KNOT * knot)).min(1.0);
        (1.0 - (1.0 - line) * (1.0 - glow)) * border(stamp_x, stamp_y)
    })
}

/// The junction of three cells nearest to (x, y): where `site_distance`, the distance to the nearest site, peaks within `span`
fn nearest_junction(x: f32, y: f32, span: f32, site_distance: impl Fn(f32, f32) -> f32) -> [f32; 2] {
    // Each round looks over a grid of this many points a side, then a quarter of the span round the best
    const SIDE: usize = 9;
    const ROUNDS: usize = 3;
    let (mut at, mut span) = ([x, y], span);
    for _ in 0..ROUNDS {
        let point = |k: usize| {
            let offset = |i: usize| (i as f32 / (SIDE - 1) as f32 * 2.0 - 1.0) * span;
            [at[0] + offset(k % SIDE), at[1] + offset(k / SIDE)]
        };
        let best = (0..SIDE * SIDE).map(point).fold((f32::MIN, at), |best, p| {
            let far = site_distance(p[0], p[1]);
            if far > best.0 { (far, p) } else { best }
        });
        (at, span) = (best.1, span / 4.0);
    }
    at
}

/// Added to the user's seed so each look draws its own pattern
const GRAIN_SEED: u32 = 191;
/// Frequencies of the grain's two speckle layers
const GRAIN_FREQUENCY: [f32; 2] = [230.0, 150.0];
/// Exponent on the speckle: under 1 lifts the faint points
const GRAIN_CONTRAST: f32 = 0.65;
/// The grain's base level, and how much the pits and the creases add to it
const GRAIN_MIX: [f32; 3] = [0.075, 0.375, 0.1];

/// A fine leather grain: soft dark pebble pits under a sparkly speckle with faint creases between, in a soft round patch
fn pebbled_grain(params: &LibraryAlphaParams) -> Gen {
    let seed = random_seed(params) + GRAIN_SEED;
    // Pebbles per stamp unit at Pebble size 1
    let pebbles_per_unit = 5.6 / PEBBLE_SIZE.value(params);
    let breakup = BREAKUP.value(params);

    Box::new(move |x, y| {
        // The pebble lattice wobbles by up to 0.04 either way
        let wx = (fbm(x * 3.0, y * 3.0, 1.0, 2, seed) - 0.5) * 0.08;
        let wy = (fbm(x * 3.0, y * 3.0, 2.0, 2, seed) - 0.5) * 0.08;
        let nearest_border =
            CrackBorder::nearest((x + wx) * pebbles_per_unit + PEBBLE_LATTICE_SHIFT[0], (y + wy) * pebbles_per_unit + PEBBLE_LATTICE_SHIFT[1], seed);
        // Each pit 0.55 to 1 deep, dark within 0.05 of its site and gone by 0.5; creases 0.1 cells wide
        let depth = 0.55 + 0.45 * noise::cell_hash(nearest_border.cell[0], nearest_border.cell[1], 2, seed);
        let pit = 1.0 - depth * (1.0 - smoothstep(0.05, 0.5, nearest_border.site_distance));
        let crease = 1.0 - smoothstep(0.0, 0.1, nearest_border.distance);
        // Two fine noises multiplied into a sparkly speckle, the second layer shifted off the first
        let speckle = value(x * GRAIN_FREQUENCY[0], y * GRAIN_FREQUENCY[0], 1.0, seed);
        let shifted_speckle = value(x * GRAIN_FREQUENCY[1] + 3.3, y * GRAIN_FREQUENCY[1], 2.0, seed);
        let grain = ((speckle * shifted_speckle).powf(GRAIN_CONTRAST) * 2.0).clamp(0.0, 1.5);

        // A soft round patch, full to 0.35 and gone by 0.9, its edge wavering with Breakup
        let reach = len(x, y) * (1.0 + 0.3 * (fbm(x * 2.0, y * 2.0, 6.0, 2, seed) - 0.5) * breakup);
        let envelope = 1.0 - smoothstep(0.35, 0.9, reach);
        (grain * (GRAIN_MIX[0] + GRAIN_MIX[1] * pit + GRAIN_MIX[2] * crease) * envelope).clamp(0.0, 1.0) * border(x, y)
    })
}
