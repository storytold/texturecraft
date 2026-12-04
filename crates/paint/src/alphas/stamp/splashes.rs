//! Splash stamps, one per job: a round splash, flicked droplets, a splash that ran and a heavy blob, each filled with dried liquid

use std::f32::consts::{PI, TAU};

use texturecraft_texel::noise;

use super::super::{
    AA, AlphaControl, AlphaOption, BREAKUP, GRUNGE, Gen, LibraryAlphaParams, SEED_OPTION, ShapeDef, THICKNESS, fbm, fill, len, random_seed, rnd, seg,
    smoothstep,
};
use super::crack_border::CrackBorder;
use super::splash_droplet::SplashDroplet;
use super::splash_fan::SplashFan;
use super::splash_look::SplashLook;
use super::splash_spike::SplashSpike;
use super::{FAR, border, bounds, inside, polar, smooth_min, value, value_fbm};

/// Moves the crease lattice's origin off the stamp's centre
const CREASE_LATTICE_SHIFT: [f32; 2] = [3.3, 1.1];
/// How far from the middle legs reach and drops are thrown
const SPLASH_REACH: f32 = 0.86;
/// How far from the middle a drop may end
const DROP_REACH: f32 = 0.9;
/// How far a spike melts into a body, a leg into the others and a bead into its spike
const BODY_JOIN: f32 = 0.025;
const LEG_JOIN: f32 = 0.01;
const BEAD_JOIN: f32 = 0.01;
/// How far flicked drops run into each other, and a streak into its drop
const DROP_JOIN: f32 = 0.012;
const STREAK_JOIN: f32 = 0.006;
/// The full swing of the fine ripple on every edge, and of a flicked splash's lumps, at Breakup 1
const RIPPLE: f32 = 0.006;
const LUMPS: f32 = 0.032;
/// How far the dried film dips in the trough inside the rim
const TROUGH_DEPTH: f32 = 0.12;
/// How far inside the outline the trough is deepest, in stamp units
const TROUGH_AT: f32 = 0.022;
/// The trough's half width, in stamp units
const TROUGH_WIDTH: f32 = 0.011;

const fn drops(default: f32) -> AlphaOption {
    AlphaOption::new(AlphaControl::Count, "Drop count", 0.0, 72.0, default)
}

const ROUND_DROPS: AlphaOption = drops(40.0);
const FLICKED_DROPS: AlphaOption = drops(64.0);
const RUNNING_DROPS: AlphaOption = drops(10.0);
const BLOB_DROPS: AlphaOption = drops(4.0);

pub(super) const SHAPES: &[ShapeDef] = &[
    ("round_splash", "Round splash", GRUNGE, &[SEED_OPTION, ROUND_DROPS, THICKNESS, BREAKUP], round_splash),
    ("flicked_droplets", "Flicked droplets", GRUNGE, &[SEED_OPTION, FLICKED_DROPS, THICKNESS, BREAKUP], flicked_droplets),
    ("running_splash", "Running splash", GRUNGE, &[SEED_OPTION, RUNNING_DROPS, THICKNESS, BREAKUP], running_splash),
    ("heavy_blob", "Heavy blob", GRUNGE, &[SEED_OPTION, BLOB_DROPS, THICKNESS, BREAKUP], heavy_blob),
];

const ROUND: SplashLook = SplashLook {
    seed: 0,
    drops: ROUND_DROPS,
    centre: [0.0, 0.0],
    body: 0.24,
    lobes: 0.22,
    stretch: 1.0,
    warp: 0.0,
    spikes: 22,
    spike_length: [0.1, 0.75],
    spike_width: [0.06, 0.08],
    beads: 0.4,
    fan: None,
    streaks: 0.55,
    streak_length: [3.0, 9.0],
    throw: 0.9,
    band: None,
    mist: 0.0,
};

const FLICKED: SplashLook = SplashLook {
    seed: 223,
    drops: FLICKED_DROPS,
    body: 0.0,
    lobes: 0.0,
    spikes: 0,
    spike_length: [0.0, 0.0],
    spike_width: [0.0, 0.0],
    beads: 0.0,
    streaks: 0.12,
    streak_length: [1.5, 3.0],
    throw: 1.0,
    band: Some(0.16),
    mist: 0.35,
    ..ROUND
};

const RUNNING: SplashLook = SplashLook {
    seed: 227,
    drops: RUNNING_DROPS,
    centre: [0.0, 0.42],
    body: 0.15,
    lobes: 0.25,
    stretch: 1.6,
    warp: 0.07,
    spikes: 0,
    beads: 1.0,
    fan: Some(SplashFan { legs: 6, angle: -PI / 2.0, spread: 1.0, length: [0.45, 1.05], width: 0.012, bead: 0.024 }),
    streaks: 0.3,
    streak_length: [2.0, 5.0],
    throw: 0.5,
    ..ROUND
};

const BLOB: SplashLook = SplashLook {
    seed: 229,
    drops: BLOB_DROPS,
    centre: [-0.05, -0.02],
    body: 0.36,
    lobes: 0.16,
    warp: 0.03,
    spikes: 0,
    beads: 1.0,
    fan: Some(SplashFan { legs: 5, angle: 0.7, spread: 0.6, length: [0.04, 0.13], width: 0.018, bead: 0.026 }),
    streaks: 0.0,
    streak_length: [1.0, 1.0],
    throw: 0.3,
    ..ROUND
};

/// A round splash: a lumpy body with a crown of short spikes, some beaded, drops and thin streaks thrown out round it
fn round_splash(params: &LibraryAlphaParams) -> Gen {
    splash(params, ROUND)
}

/// No body: a band of flicked drops of many sizes, lumpy edged, a few drawn out, with a fine mist
fn flicked_droplets(params: &LibraryAlphaParams) -> Gen {
    splash(params, FLICKED)
}

/// A splash that ran: a body with long thin wobbly legs running down, each ending in a round bead
fn running_splash(params: &LibraryAlphaParams) -> Gen {
    splash(params, RUNNING)
}

/// One heavy lumpy blob with a few stubby beaded fingers on one side and hardly any drops
fn heavy_blob(params: &LibraryAlphaParams) -> Gen {
    splash(params, BLOB)
}

/// One splash look: a signed-distance shape of body, spikes or legs and drops, smooth-joined like liquid, filled with the dried interior
fn splash(params: &LibraryAlphaParams, look: SplashLook) -> Gen {
    let seed = random_seed(params) + look.seed;
    let thickness = THICKNESS.value(params);
    let breakup = BREAKUP.value(params);
    // The body moves up to 0.06 off its place and is never wider than 0.45
    let centre = [look.centre[0] + (rnd(0, 30, seed) - 0.5) * 0.12, look.centre[1] + (rnd(0, 31, seed) - 0.5) * 0.12];
    let body_radius = (look.body * thickness).min(0.45);
    let spike_join = if body_radius > 0.0 { BODY_JOIN } else { LEG_JOIN };
    let drop_join = if look.band.is_some() { DROP_JOIN } else { 0.0 };
    // Box room: each of two chained smooth joins reaches 1.25 of its width; lumps, ripple and the soft rim move the edge further
    let edge_slack = AA * 0.5 + 0.5 * breakup * (RIPPLE + if look.band.is_some() { LUMPS } else { 0.0 });
    let spike_pad = 2.5 * (spike_join + BEAD_JOIN) + edge_slack;
    let drop_pad = 2.5 * (drop_join + STREAK_JOIN) + edge_slack;

    // The crown of spikes round the body
    let mut spikes = Vec::new();
    for k in 0..look.spikes {
        let angle = rnd(k, 0, seed) * TAU;
        let [shortest, longest] = look.spike_length;
        let length = body_radius * (shortest + (longest - shortest) * rnd(k, 1, seed).powi(2)) * (0.4 + 0.6 * breakup);
        let width = body_radius * (look.spike_width[0] + look.spike_width[1] * rnd(k, 2, seed));
        // Beads 0.7 to 1.2 of the spike's width; spikes root 0.8 of the way out in the body so they join it smoothly
        let bead = if rnd(k, 4, seed) < look.beads { width * (0.7 + 0.5 * rnd(k, 3, seed)) } else { 0.0 };
        let (from, to) = (polar(centre, angle, body_radius * 0.8), polar(centre, angle, body_radius + length));
        spikes.push(SplashSpike { angle, from, to, width, bead, bounds: bounds(&[from, to], width + bead * 2.0 + spike_pad) });
    }

    // The fan of legs, kept inside the stamp
    if let Some(fan) = look.fan {
        for k in 0..fan.legs {
            let angle = fan.angle + fan.spread * ((k as f32 + 0.5) / fan.legs as f32 - 0.5) * 2.0 + (rnd(k, 60, seed) - 0.5) * fan.spread / fan.legs as f32;
            let length = fan.length[0] + (fan.length[1] - fan.length[0]) * rnd(k, 61, seed).powf(0.8);
            // Legs and their beads 0.8 to 1.2 of the fan's size; legs root 0.7 of the way out in the body
            let width = fan.width * (0.8 + 0.4 * rnd(k, 62, seed)) * thickness;
            let from = polar(centre, angle, body_radius * 0.7);
            let mut to = polar(centre, angle, body_radius + length);
            let reach = len(to[0], to[1]);
            if reach > SPLASH_REACH {
                to = [to[0] * SPLASH_REACH / reach, to[1] * SPLASH_REACH / reach];
            }
            let bead = fan.bead * (0.8 + 0.4 * rnd(k, 63, seed)) * thickness;
            spikes.push(SplashSpike { angle, from, to, width, bead, bounds: bounds(&[from, to], width + bead * 2.0 + spike_pad) });
        }
    }

    // Drops along the flicked band, or thrown out round the body, along a spike or the fan
    let mut drops = Vec::new();
    for i in 0..look.drops.value(params) as u32 {
        let (head, mut radius, angle) = if let Some(band) = look.band {
            // Across the middle 1.6, a few drops flung 2.5 times wider; drops are 0.006 to 0.061, smaller towards the band's ends
            let wide = if rnd(i, 12, seed) < 0.3 { 2.5 } else { 1.0 };
            let head = [-0.8 + 1.6 * rnd(i, 6, seed), (rnd(i, 8, seed) + rnd(i, 9, seed) - 1.0) * band * wide];
            let radius = (0.006 + 0.055 * rnd(i, 13, seed).powf(2.6)) * thickness * (1.2 - 0.6 * head[0].abs());
            // Each points outward along the band, turned up to 0.3 radians
            (head, radius, (rnd(i, 7, seed) - 0.5) * 0.6 + if head[0] > 0.0 { 0.0 } else { PI })
        } else {
            let along_spike = if look.spikes > 0 && rnd(i, 5, seed) < 0.5 { spikes.get((rnd(i, 6, seed) * look.spikes as f32) as usize) } else { None };
            let angle = match (along_spike, look.fan) {
                (Some(spike), _) => spike.angle + (rnd(i, 7, seed) - 0.5) * 0.25,
                (None, Some(fan)) => fan.angle + (rnd(i, 6, seed) - 0.5) * 2.2 * fan.spread,
                (None, None) => rnd(i, 6, seed) * TAU,
            };
            // Thrown from 0.04 past the body into the room left, drops 0.006 to 0.036 across and smaller further out
            let distance = body_radius + 0.04 + look.throw * (SPLASH_REACH - body_radius) * rnd(i, 8, seed).powf(0.9);
            let radius = (0.006 + 0.03 * rnd(i, 9, seed).powf(2.2)) * thickness * (1.2 - 0.8 * distance);
            (polar(centre, angle, distance.min(DROP_REACH - radius)), radius, angle)
        };
        let streak = rnd(i, 10, seed) < look.streaks;
        let [shortest_streak, longest_streak] = look.streak_length;
        let tail_length = if streak { radius * (shortest_streak + (longest_streak - shortest_streak) * rnd(i, 11, seed)) } else { 0.0 };
        // A streaked drop's head is thinner
        if streak {
            radius *= 0.7;
        }
        let tail = polar(head, angle, -tail_length);
        if head[0].abs().max(head[1].abs()) + radius > DROP_REACH {
            continue;
        }

        drops.push(SplashDroplet { head, tail, radius, bounds: bounds(&[head, tail], radius + drop_pad) });
    }

    Box::new(move |x0, y0| {
        let (mut x, mut y) = (x0, y0);
        if look.warp > 0.0 {
            // The whole splash wobbles a little
            x += (fbm(x0 * 2.5, y0 * 2.5, 21.0, 2, seed) - 0.5) * 2.0 * look.warp * breakup;
            y += (fbm(x0 * 2.5, y0 * 2.5, 22.0, 2, seed) - 0.5) * look.warp * breakup;
        }

        // The lumpy body, then each spike and drop joined onto it
        let (dx, dy) = (x - centre[0], y - centre[1]);
        let mut sd = if body_radius > 0.0 {
            // The outline's lobes read noise round a circle, so the body closes on itself
            let angle = dy.atan2(dx);
            let lobes = look.lobes * (0.3 + 0.7 * breakup);
            let rim = body_radius * (1.0 + lobes * (fbm(angle.cos() * 2.0 + 4.0, angle.sin() * 2.0, 0.0, 3, seed) - 0.5) * 2.0);
            len(dx, if dy > 0.0 { dy / look.stretch } else { dy }) - rim
        } else {
            FAR
        };
        for spike in spikes.iter().filter(|spike| inside(&spike.bounds, x, y)) {
            let (distance, t) = seg(x, y, spike.from, spike.to);
            // A spike tapers to a 0.002 tip, or flares a little into a bead bigger than it; the bead sits 0.6 of its radius past the tip
            let flare = if spike.bead > spike.width { spike.width * 0.5 * t } else { 0.0 };
            let mut spike_sd = distance - (spike.width * (1.0 - t) + 0.002 + flare);
            if spike.bead > 0.0 {
                let bead = polar(spike.to, spike.angle, spike.bead * 0.6);
                spike_sd = smooth_min(spike_sd, len(x - bead[0], y - bead[1]) - spike.bead, BEAD_JOIN);
            }
            // Spikes melt into a body over 0.025, legs without one over 0.01
            sd = smooth_min(sd, spike_sd, spike_join);
        }
        for drop in drops.iter().filter(|drop| inside(&drop.bounds, x, y)) {
            let mut drop_sd = len(x - drop.head[0], y - drop.head[1]) - drop.radius;
            if drop.tail != drop.head {
                // The streak thickens from its tail to 0.85 of the head's radius
                let (distance, t) = seg(x, y, drop.tail, drop.head);
                drop_sd = smooth_min(drop_sd, distance - drop.radius * 0.85 * t.powf(0.7), STREAK_JOIN);
            }
            // Flicked drops run into each other
            sd = if look.band.is_some() { smooth_min(sd, drop_sd, DROP_JOIN) } else { sd.min(drop_sd) };
        }

        if look.band.is_some() {
            // Flicked drops are lumpier
            sd += (fbm(x * 12.0, y * 12.0, 9.0, 3, seed) - 0.5) * LUMPS * breakup;
        }
        if look.mist > 0.0 {
            sd = sd.min(mist(x, y, centre, body_radius, look, thickness, seed));
        }
        // A fine 0.003 ripple on every edge at Breakup 1
        sd += (value_fbm(x * 40.0, y * 40.0, 6.0, 2, seed) - 0.5) * RIPPLE * breakup;
        let cover = fill(sd);
        if cover <= 0.0 {
            return 0.0;
        }

        cover * liquid(x, y, sd, centre, body_radius, seed) * border(x0, y0)
    })
}

/// The nearest fine mist dot (one candidate per lattice cell, kept more often near the body's rim), as a signed distance
fn mist(x: f32, y: f32, centre: [f32; 2], body_radius: f32, look: SplashLook, thickness: f32, seed: u32) -> f32 {
    const CELL: f32 = 0.035;
    // Round a flicked band the mist hugs it, squashed to half its height
    let squash = if look.band.is_some() { 0.5 } else { 1.0 };
    let (ix0, iy0) = ((x / CELL).floor() as i32, (y / CELL).floor() as i32);
    let mut sd = FAR;
    for iy in iy0 - 1..=iy0 + 1 {
        for ix in ix0 - 1..=ix0 + 1 {
            let cell_hash = |k: i32| noise::cell_hash(ix, iy, k, seed);
            let dot = [(ix as f32 + cell_hash(0)) * CELL, (iy as f32 + cell_hash(1)) * CELL];
            let reach = len(dot[0] - centre[0], (dot[1] - centre[1]) / squash);
            // Dots start just inside the rim and thin out over about 0.28 beyond it; each is 0.0025 to 0.008 across
            let chance = if reach > body_radius * 0.9 { look.mist * (-((reach - body_radius) / 0.28).powi(2)).exp() } else { 0.0 };
            if cell_hash(2) < chance {
                sd = sd.min(len(x - dot[0], y - dot[1]) - (0.0025 + 0.0055 * cell_hash(3).powi(2)) * thickness);
            }
        }
    }
    sd
}

/// Value noise round the middle, `cells` lattice cells to a half turn and one to a unit of `along`, the same on both sides of the ray where `half_turns` wraps from 1 to -1
fn turn_value(half_turns: f32, cells: i32, along: f32, slot: i32, seed: u32) -> f32 {
    let across = half_turns * cells as f32;
    let (ix, iy) = (across.floor(), along.floor());
    // The same easing as value noise, so the lattice shows no creases
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (tx, ty) = (ease(across - ix), ease(along - iy));
    // A full turn is twice `cells` cells, counted from -cells
    let hash = |dx: i32, dy: i32| noise::cell_hash((ix as i32 + dx + cells).rem_euclid(2 * cells) - cells, iy as i32 + dy, slot, seed);
    let (near, far) = (hash(0, 0) + (hash(1, 0) - hash(0, 0)) * tx, hash(0, 1) + (hash(1, 1) - hash(0, 1)) * tx);
    near + (far - near) * ty
}

/// The faint streaks' swing at `half_turns` round the middle and `reach` out from it: 38 and 90 lines to a half turn, kept in 12 broken stretches
fn streaks(half_turns: f32, reach: f32, seed: u32) -> f32 {
    let lines = (turn_value(half_turns, 38, reach * 4.0, 30, seed) - 0.5) * 1.2 + (turn_value(half_turns, 90, reach * 7.0, 31, seed) - 0.5) * 0.8;
    let broken = 0.5 + 0.5 * smoothstep(0.45, 0.75, turn_value(half_turns, 12, reach * 6.0, 36, seed));
    lines * broken
}

/// The dried-liquid interior: a bright rim with a thinner trough inside it, soft swells, faint broken streaks from the impact, creases on the thick middle and a few bubbles
fn liquid(x: f32, y: f32, sd: f32, centre: [f32; 2], body_radius: f32, seed: u32) -> f32 {
    let depth_in = (-sd).max(0.0);
    // The bright rim falls away over about 0.009 inside the outline
    let rim = (-depth_in / 0.009).exp();
    // The film's level 0.8, dipping into a trough just inside the rim and lifting 0.08 on the thick middle
    let mut film = 0.8 - TROUGH_DEPTH * (-((depth_in - TROUGH_AT) / TROUGH_WIDTH).powi(2)).exp() + 0.08 * smoothstep(0.03, 0.14, depth_in);
    let (dx, dy) = (x - centre[0], y - centre[1]);
    let (reach, half_turns) = (len(dx, dy), dy.atan2(dx) / PI);

    // Broad thickness swells: the film was never level, so the body shades softly across
    film += 0.05 * (fbm(x * 2.5, y * 2.5, 35.0, 2, seed) - 0.5) * 2.0;

    // Faint streaks from the impact, from a quarter of the body radius out, broken along their length so only some stretches show
    let flow = smoothstep(0.25, 0.8, reach / body_radius.max(0.08));
    film += 0.028 * flow * streaks(half_turns, reach, seed);

    // Creases in patches where the thick middle dried, 0.05 in and deeper: 15 cells per unit, under half their borders kept, 0.05 deep
    if depth_in > 0.05 {
        let cells = seed.wrapping_add(7);
        let wx = (fbm(x * 9.0, y * 9.0, 32.0, 2, seed) - 0.5) * 0.05;
        let wy = (fbm(x * 9.0, y * 9.0, 33.0, 2, seed) - 0.5) * 0.05;
        let nearest_border = CrackBorder::nearest((x + wx) * 15.0 + CREASE_LATTICE_SHIFT[0], (y + wy) * 15.0 + CREASE_LATTICE_SHIFT[1], cells);
        if nearest_border.shared_hash(0, cells) > 0.55 {
            let patch = smoothstep(0.45, 0.65, fbm(x * 3.0, y * 3.0, 34.0, 2, seed));
            film -= 0.05 * (1.0 - smoothstep(0.0, 0.05, nearest_border.distance)) * patch * smoothstep(0.05, 0.12, depth_in);
        }
    }
    // A fine grain over the whole film
    film += (value(x * 260.0, y * 260.0, 12.0, seed) - 0.5) * 0.03;

    if depth_in > 0.025 {
        // One bubble candidate per lattice cell, one in twenty kept: a bright 0.1 ring round a 0.08 dip, 0.004 to 0.012 across
        const CELL: f32 = 0.07;
        let (ix0, iy0) = ((x / CELL).floor() as i32, (y / CELL).floor() as i32);
        for iy in iy0 - 1..=iy0 + 1 {
            for ix in ix0 - 1..=ix0 + 1 {
                let cell_hash = |k: i32| noise::cell_hash(ix, iy, k, seed);
                if cell_hash(23) >= 0.05 {
                    continue;
                }

                let bubble = [(ix as f32 + cell_hash(20)) * CELL, (iy as f32 + cell_hash(21)) * CELL];
                let bubble_radius = 0.004 + 0.008 * cell_hash(22);
                let distance = len(x - bubble[0], y - bubble[1]);
                film += 0.1 * (-((distance - bubble_radius) / 0.002).powi(2)).exp() - if distance < bubble_radius * 0.85 { 0.08 } else { 0.0 };
            }
        }
    }
    (film + (1.0 - film) * rim).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::streaks;

    #[test]
    fn splash_streaks_join_up_where_the_angle_wraps() {
        // Just either side of the ray where the angle jumps from a half turn to minus a half turn the streaks are the same
        const NEAR_THE_WRAP: f32 = 1.0 - 1e-4;
        const REACHES: usize = 200;
        for seed in [1, 7] {
            let widest_step = (0..REACHES)
                .map(|i| {
                    let reach = i as f32 / REACHES as f32;
                    (streaks(NEAR_THE_WRAP, reach, seed) - streaks(-NEAR_THE_WRAP, reach, seed)).abs()
                })
                .fold(0.0f32, f32::max);
            assert!(widest_step < 0.01, "seed {seed}: the streaks step by {widest_step} across the wrap");
        }
    }
}
