//! Renders a rig as seen from the ball: lights, bounce cards, the dark void, a studio floor with a faint gloss, halation

use super::emitter::Emitter;
use super::equirect::Equirect;
use super::geometry::{around_camera, direction, rotate, smooth, unit};
use super::lights::make_light;
use super::panel::Panel;
use super::sample_set::{SampleSet, irradiance};
use super::spec::Spec;
use super::tent::tent;
use super::vec3::{UP, Vec3, add, dot, length, mean, mul, scale};
use std::f64::consts::PI;

/// Patches per side when the lights light a bounce card, and the floor
const CARD_SAMPLES: usize = 10;
const FLOOR_SAMPLES: usize = 8;
/// Floor y (m) when the spec gives none, and "no floor" for scrims
const DEFAULT_FLOOR_Y: f64 = -0.9;
/// The floor's gloss fades in over this much of the ray's downward slope, right below the horizon
const GLOSS_HORIZON_SLOPE: f64 = 0.06;
/// Over this distance (m) past `gloss_radius` the gloss fades out
const GLOSS_FADE_M: f64 = 4.0;
/// Rays steeper than this toward the floor plane meet it
const FLOOR_MIN_SLOPE: f64 = 1e-4;

/// `f` for every index below `n`, spread over the machine's threads
pub fn parallel_map<T: Send + Default + Clone>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from).max(1);
    let mut out = vec![T::default(); n];
    let chunk = n.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (c, part) in out.chunks_mut(chunk).enumerate() {
            let f = &f;
            scope.spawn(move || {
                for (i, slot) in part.iter_mut().enumerate() {
                    *slot = f(c * chunk + i);
                }
            });
        }
    });
    out
}

/// A near-black void with a very faint gradient: darkest overhead, lifted toward the horizon, a little brighter toward one side
fn background(spec: &Spec, grid: &Equirect, k: f64) -> Option<Vec<Vec3>> {
    let bg = spec.child("bg")?;
    let toward = around_camera(bg.number("side_rel", -60.0), 0.0);
    let level = bg.opt("level_abs").map_or(bg.number("level", 0.002), |abs| abs / k);
    let tint = bg.tint("tint", [0.97, 0.985, 1.0]);
    let (horizon, width, side) = (bg.number("horizon", 0.9), bg.number("hwidth", 28.0), bg.number("side", 0.35));
    Some(
        (0..grid.dirs.len())
            .map(|i| {
                let el = grid.elevation(i);
                let lift = (0.45 + horizon * (-(el / width).powi(2)).exp() + 0.2 * unit(-el / 90.0)) * (1.0 - 0.5 * unit(el / 90.0));
                scale(tint, level * lift * (1.0 + side * dot(grid.dirs[i], toward)))
            })
            .collect(),
    )
}

/// The rig's own light (no halation), texel by texel; `k` = the exposure scale the render levels are set for
pub fn render(spec: &Spec, grid: &Equirect, k: f64) -> Vec<Vec3> {
    let texel = grid.texel();
    if let Some(tent_spec) = spec.child("tent") {
        let faces = tent(&tent_spec);
        return parallel_map(grid.dirs.len(), |i| {
            let (mut colour, mut nearest) = ([0.0; 3], f64::INFINITY);
            for face in &faces {
                let hit = face.hit([0.0; 3], grid.dirs[i], texel);
                if hit.t >= nearest || hit.cover <= 0.0 {
                    continue;
                }
                let lit = face.colour(hit.x, hit.y, face.radiance(hit.x, hit.y, hit.point) * hit.cover);
                colour = add(lit, scale(colour, 1.0 - hit.cover));
                if hit.cover > 0.5 {
                    nearest = hit.t;
                }
            }
            colour
        });
    }

    let floor = spec.child("floor");
    let floor_y = floor.map_or(f64::NEG_INFINITY, |f| f.number("y", DEFAULT_FLOOR_Y));
    let light_specs = spec.children("lights");
    let non_spot: Vec<f64> = light_specs.iter().filter(|l| l.text("type", "softbox") != "spot").map(|l| l.number("power", 1.0)).collect();
    let reference_power = non_spot.iter().copied().fold(None, |m: Option<f64>, p| Some(m.map_or(p, |m| m.max(p)))).unwrap_or(1.0);
    let lights: Vec<Box<dyn Emitter>> =
        light_specs.iter().map(|l| make_light(&Spec::new(&l.with(&[("_k", k), ("_pref", l.number("pref", reference_power))])), floor_y)).collect();
    let card_light: Vec<SampleSet> = lights.iter().map(|l| l.samples(CARD_SAMPLES)).collect();
    let floor_light: Vec<SampleSet> = lights.iter().map(|l| l.samples(FLOOR_SAMPLES)).collect();
    let cards: Vec<(Panel, Vec3, Spec)> = spec
        .children("cards")
        .into_iter()
        .map(|c| {
            let centre = scale(around_camera(c.number("rel", 0.0), c.number("el", 0.0)), c.number("dist", 1.5));
            let mut normal = scale(centre, -1.0 / length(centre));
            if c.on("yaw") {
                normal = rotate(normal, UP, c.number("yaw", 0.0));
            }
            (Panel::new(centre, normal, c.number("a", 0.5), c.number("b", 0.5), 0.0, Box::new(|_, _, _| 0.0)), normal, c)
        })
        .collect();
    let background = background(spec, grid, k);

    // direct view of lights, cards, void and floor; the floor's gloss is kept apart to be blurred
    let direct: Vec<(Vec3, Vec3, bool)> = parallel_map(grid.dirs.len(), |i| {
        let dir = grid.dirs[i];
        let (mut colour, mut nearest) = ([0.0; 3], f64::INFINITY);
        for light in &lights {
            let hit = light.hit([0.0; 3], dir, texel);
            if hit.t >= nearest || hit.body <= 0.0 {
                continue;
            }
            let face = if hit.cover > 0.0 { light.radiance(hit.x, hit.y, hit.point) * hit.cover } else { 0.0 };
            let value = face + light.housing(hit.x, hit.y) * (hit.body - hit.cover).clamp(0.0, 1.0);
            colour = add(light.colour(hit.x, hit.y, value), scale(colour, 1.0 - hit.body));
            if hit.body > 0.5 {
                nearest = hit.t;
            }
        }
        for (card, normal, c) in &cards {
            let hit = card.hit([0.0; 3], dir, texel);
            if hit.t >= nearest || hit.cover <= 0.0 {
                continue;
            }
            let (a, b) = (c.number("a", 0.5), c.number("b", 0.5));
            let edge = (a - hit.x.abs()).min(b - hit.y.abs());
            // soft bent-foam edges; brighter on the side facing the source
            let soft = if c.on("ew") { smooth(edge / (c.number("ew", 0.0) * a.min(b) + 1e-9)) } else { 1.0 };
            let toward_source = (1.0 + c.number("grad", 0.0) * hit.x / a).max(0.05);
            let lit = scale(irradiance(hit.point, *normal, &card_light), soft * toward_source * c.number("gain", 1.0));
            colour = add(scale(lit, c.number("albedo", 0.85) / PI * hit.cover), scale(colour, 1.0 - hit.cover));
            if hit.cover > 0.5 {
                nearest = hit.t;
            }
        }
        let open = nearest.is_infinite();
        if let (Some(bg), true) = (&background, open) {
            colour = add(colour, bg[i]);
        }
        let mut gloss = [0.0; 3];
        if let (Some(f), true) = (floor, open && dir[1] < -FLOOR_MIN_SLOPE) {
            let (lit, shine) = floor_at(&f, dir, &lights, &floor_light, texel);
            colour = add(colour, lit);
            gloss = shine;
        }
        (colour, gloss, open)
    });

    let mut colour: Vec<Vec3> = direct.iter().map(|d| d.0).collect();
    if let Some(f) = floor.filter(|f| f.number("gloss", 0.0) > 0.0) {
        let gloss: Vec<Vec3> = direct.iter().map(|d| d.1).collect();
        let blurred = grid.blur(&gloss, f.number("gloss_blur", 1.5), f.number("gloss_stretch", 3.0));
        let fade_deg = f.number("gloss_fade_deg", 30.0);
        for i in 0..colour.len() {
            // fades out within `fade_deg` below the horizon; never drawn over a light
            let depth = unit(-grid.elevation(i) / fade_deg);
            let weight = unit(-grid.dirs[i][1] / GLOSS_HORIZON_SLOPE) * (1.0 - smooth(depth)) * f64::from(u8::from(direct[i].2));
            colour[i] = add(colour[i], scale(blurred[i], weight));
        }
    }
    let ambient = spec.number("ambient", 0.0);
    colour.into_iter().map(|c| c.map(|v| v + ambient)).collect()
}

/// A floor texel along `dir`: the dark vinyl lit by the lights (a pool toward each light, darker elsewhere), and its unblurred gloss
fn floor_at(f: &Spec, dir: Vec3, lights: &[Box<dyn Emitter>], floor_light: &[SampleSet], texel: f64) -> (Vec3, Vec3) {
    let y = f.number("y", DEFAULT_FLOOR_Y);
    let point = scale(dir, y / dir[1]);
    let radius = point[0].hypot(point[2]);
    let fade = unit((f.number("radius", 15.0) - radius) / f.number("fade", 7.0)).powf(1.5);
    let lit = irradiance(point, UP, floor_light);
    let tint = match f.list("tint").as_deref() {
        Some(&[r, g, b]) => [r, g, b],
        _ => [1.0; 3],
    };
    let (x, z) = (point[0], point[2]);
    let mottle = 1.0 + f.number("mottle", 0.03) * ((x * 2.7 + 1.3).sin() * (z * 3.1 + 0.4).sin() + 0.6 * (x * 5.3 - z * 4.1 + 2.2).sin()) / 1.6;
    let pools = f.children("pool");
    let pool = match pools.first() {
        None => 1.0,
        Some(first) => {
            let dim = first.number("dim", 0.25);
            let strongest = pools.iter().fold(0.0_f64, |acc, p| {
                let angle = dot(dir, around_camera(p.number("rel", 0.0), p.number("el", 0.0))).clamp(-1.0, 1.0).acos().to_degrees();
                let size = p.number("deg", 18.0);
                // a hard pool has the beam's edge, `hard` degrees soft
                let g = match p.opt("hard").filter(|h| *h != 0.0) {
                    Some(hard) => unit((size - angle) / hard + 0.5) * (1.0 - 0.3 * (angle / size).powi(2)),
                    None => (-(angle / size).powi(2)).exp(),
                };
                acc.max(p.number("w", 1.0) * g)
            });
            dim + (1.0 - dim) * strongest
        }
    };
    let colour = scale(mul(lit, tint), f.number("albedo", 0.1) / PI * fade * mottle * pool);

    let gloss = f.number("gloss", 0.0);
    if gloss <= 0.0 {
        return (colour, [0.0; 3]);
    }
    let mirrored = [dir[0], -dir[1], dir[2]];
    let (mut reflected, mut nearest) = ([0.0; 3], f64::INFINITY);
    for light in lights {
        let hit = light.hit(point, mirrored, texel);
        if hit.t < nearest && hit.cover > 0.0 {
            reflected = light.colour(hit.x, hit.y, light.radiance(hit.x, hit.y, hit.point) * hit.cover);
            nearest = hit.t;
        }
    }
    let cos_i = (-dir[1]).clamp(0.0, 1.0);
    let fresnel = 0.04 + 0.96 * (1.0 - cos_i).powi(5);
    let near = unit((f.number("gloss_radius", 9.0) - radius) / GLOSS_FADE_M);
    (colour, scale(reflected, fresnel * gloss * near))
}

/// Faint photographic halation: a tight glow and a wider, fainter halo around the brightest sources
pub fn halation(spec: &Spec, grid: &Equirect, img: &[Vec3], k: f64) -> Vec<Vec3> {
    let terms = spec.pairs("halo").unwrap_or_else(|| vec![(0.012, 0.6), (0.02, 2.5)]);
    let clip = spec.number("halo_clip", 12.0) / k;
    let source: Vec<Vec3> = img.iter().map(|p| p.map(|v| v.min(clip))).collect();
    let mut out = img.to_vec();
    for (amount, sigma) in terms {
        let glow = grid.blur(&source, sigma, 1.0);
        for (o, g) in out.iter_mut().zip(glow) {
            *o = add(*o, scale(g, amount));
        }
    }
    out
}

/// The most light a white Lambert ball gets on any side: the largest irradiance over 26 directions
pub fn irradiance_peak(grid: &Equirect, img: &[Vec3]) -> f64 {
    let mut normals: Vec<Vec3> = [-45.0, 0.0, 45.0].iter().flat_map(|&el| (0..8).map(move |a| direction(f64::from(a) * 45.0, el))).collect();
    normals.extend([direction(0.0, 90.0), direction(0.0, -90.0)]);
    normals
        .iter()
        .map(|&n| img.iter().zip(&grid.dirs).zip(&grid.solid_angle).map(|((p, d), sa)| mean(*p) * sa * dot(*d, n).max(0.0)).sum::<f64>() / PI)
        .fold(0.0, f64::max)
}
