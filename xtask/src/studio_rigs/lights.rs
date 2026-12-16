//! The light models of a rig: softboxes, strips, octas and discs, a fresnel spot, a ring light, a beauty dish, curved scrims
//!
//! A light's spec may carry `_k` (the rig's exposure scale) and `_pref` (its reference power): levels written `*_abs` are
//! render levels after exposure, so they are divided by both

use super::arc_scrim::ArcScrim;
use super::diffuser_texture::DiffuserTexture;
use super::emitter::{Emitter, Radiance};
use super::geometry::{around_camera, rotate, smooth, unit, zone_profile};
use super::panel::Panel;
use super::panel_shape::{PanelShape, octagon_radius};
use super::scrim_band::ScrimBand;
use super::seeded_random::SeededRandom;
use super::spec::Spec;
use super::vec3::{UP, Vec3, add, cross, length, scale};
use std::f64::consts::TAU;

const WHITE: Vec3 = [1.0; 3];
/// The temperature the scrims count as neutral
const NEUTRAL_KELVIN: f64 = 6000.0;
/// Width (m) of the anti-aliased step at a mullion, a dish plate or a lip
const STEP_M: f64 = 0.004;
const FINE_STEP_M: f64 = 0.003;
/// Half width (m) of a sewn seam line on a face
const SEAM_HALF_WIDTH_M: f64 = 0.006;

/// Seeded uniform numbers in -1..1, times `spread`
fn spread(seed: u64, count: usize, spread: f64) -> Vec<f64> {
    let mut rng = SeededRandom::new(seed);
    (0..count).map(|_| rng.uniform(-1.0, 1.0) * spread).collect()
}

fn seed(spec: &Spec, default: u64) -> u64 {
    spec.opt("seed").map_or(default, |s| s.max(0.0) as u64)
}

/// The outline level relative to the face centre, from the absolute render level `lo` (None: no zone ramp)
fn zone_level(spec: &Spec) -> Option<f64> {
    if !spec.has("_k") || spec.number("zone", 0.1) <= 0.0 {
        return None;
    }
    Some(spec.number("lo", 0.7) / (spec.number("_pref", 1.0) * spec.number("_k", 1.0)))
}

/// A diffuser face: hotspot, wrinkles, roll-off at the outline, an inner baffle band, seams, window mullions
fn face_radiance(spec: &Spec, a: f64, b: f64, shape: PanelShape) -> Radiance {
    let dist = spec.number("dist", 2.0);
    let metres = move |deg: f64| dist * deg.to_radians().tan();
    let hot = spec.number("hot", 0.1);
    let hot_y = spec.number("hot_y", hot);
    let (ox, oy) = match spec.list("hot_off").as_deref() {
        Some(&[x, y]) => (x, y),
        _ => (0.0, 0.0),
    };
    let (nx, ny) = ((1.0 + ox.abs()).powi(2), (1.0 + oy.abs()).powi(2));
    let (edge, roll_off) = (spec.number("edge", 0.5), metres(spec.number("ew_deg", 1.5)));
    let (frame, frame_level) = (metres(spec.number("frame_deg", 0.0)), spec.number("frame_level", 0.5));
    let grid = spec.list("grid").map(|g| (g[0].max(1.0) as usize, g.get(1).copied().unwrap_or(1.0).max(1.0) as usize));
    let mullion = spec.number("mullion", 0.03);
    let seams = spec.list("seams").unwrap_or_default();
    let seam_depth = spec.number("seam_depth", 0.04);
    let texture = DiffuserTexture::new(seed(spec, 1), spec.number("tex", 0.015), spec.number("tex_scale", 1.0));
    let pane_spread = spread(seed(spec, 1) + 99, 64, spec.number("pane_var", 0.0));
    let pane_gain = spec.list("pane_gain");
    let zone = zone_level(spec);
    let half_min = if shape == PanelShape::Rect { a.min(b) } else { a };
    let (zone_width, zone_power) = (spec.number("zone", 0.1) * 2.0 * half_min, spec.number("zone_pow", 2.0));
    let mullion_zone = metres(spec.number("mullion_zone_deg", 1.5));
    let mullion_low = spec.number("mullion_lo", 1.0);
    let mullion_level = spec.number("mullion_level", 0.01);
    let frame_abs = match (spec.opt("frame_abs"), spec.has("_k")) {
        (Some(level), true) => Some(level / (spec.number("_pref", 1.0) * spec.number("_k", 1.0))),
        _ => None,
    };
    let frame_edge = spec.number("edge", 0.3);
    let (grad_y, grad_x) = (spec.number("grad_y", 0.0), spec.number("grad_x", 0.0));
    let mullion_spread = spread(seed(spec, 1) + 7, 16, spec.number("mullion_var", 0.0));

    Box::new(move |x, y, _| {
        let hotspot = 1.0 - (hot * (x / a - ox).powi(2) / nx + hot_y * (y / b - oy).powi(2) / ny);
        let c = hotspot * (1.0 + grad_y * y / b + grad_x * x / a);
        let outline = match shape {
            PanelShape::Rect => (a - x.abs()).min(b - y.abs()),
            PanelShape::Octagon => a - octagon_radius(x, y),
            _ => a - x.hypot(y),
        };
        let mut ed = outline;
        let mut gain = 1.0;
        if let Some((cols, rows)) = grid {
            // distance to the nearest pane edge; negative inside a mullion
            let mut first = 0;
            let mut nearest = [f64::INFINITY; 2];
            let mut index = [0usize; 2];
            for (axis, (coord, half, count)) in [(x, a, cols), (y, b, rows)].into_iter().enumerate() {
                let pitch = (2.0 * half + 2.0 * mullion) / count as f64;
                for i in 1..count {
                    let centre = -half + i as f64 * pitch - mullion;
                    let width = mullion * (1.0 + mullion_spread.get(first + i).copied().unwrap_or(0.0));
                    nearest[axis] = nearest[axis].min((coord - centre).abs() - width);
                    index[axis] += usize::from(coord > centre);
                }
                index[axis] = index[axis].min(count - 1);
                first += count;
            }
            ed = ed.min(nearest[0].min(nearest[1]));
            let pane = index[0] + cols * index[1];
            gain = 1.0 + pane_spread.get(pane).copied().unwrap_or(0.0);
            if let Some(levels) = &pane_gain {
                gain *= levels.get(pane).copied().unwrap_or(1.0);
            }
        }
        let q = smooth(ed.max(0.0) / roll_off);
        let mut val = c * gain * (1.0 - edge * (1.0 - q));
        if let Some(low) = zone {
            val *= zone_profile(outline.max(0.0), zone_width, low, zone_power);
            if grid.is_some() {
                // each pane also ramps down toward each mullion
                val *= zone_profile(ed.max(0.0), mullion_zone, low * mullion_low, zone_power);
            }
        }
        if frame > 0.0 {
            // dim band just inside the outline: a recessed baffle or the frame's shadow
            let k = unit((frame - ed) / (0.25 * frame) + 0.5);
            val = match frame_abs {
                Some(level) => val * (1.0 - k) + k * (val * frame_level).min(level * (1.0 - frame_edge * (1.0 - q))),
                None => val * (1.0 - k * (1.0 - frame_level)),
            };
        }
        for sx in &seams {
            val *= 1.0 - seam_depth * (-((x - sx * a) / SEAM_HALF_WIDTH_M).powi(2)).exp();
        }
        val *= 1.0 + texture.at(x, y);
        if grid.is_some() {
            let m = unit(-ed / STEP_M + 0.5);
            val = val * (1.0 - m) + mullion_level * m;
        }
        val
    })
}

/// A curved gradient scrim: bright toward its top and near edge, fading over the rest
fn gradient_scrim(spec: &Spec, power: f64, floor_y: f64) -> ArcScrim {
    let band = band_of(spec, false);
    let ((r0, r1), (p0, p1)) = (band.rho, band.phi);
    let texture = DiffuserTexture::new(seed(spec, 7), spec.number("tex", 0.015), spec.number("tex_scale", 2.0));
    let (low, far_feather, bottom_feather) = (spec.number("floor_level", 0.015), spec.number("far_feather", 20.0), spec.number("bottom_feather", 20.0));
    let (top_feather, near_feather, near_power) = (spec.number("top_feather", 3.0), spec.number("near_feather", 1.5), spec.number("near_pow", 1.0));
    let (diagonal, radius) = (spec.number("diag", 0.35), spec.number("dist", 3.0));
    let (warm, neutral) = (spec.tint("tint_bright", super::blackbody::kelvin(5700.0)), spec.tint("tint", super::blackbody::kelvin(NEUTRAL_KELVIN)));
    let log_ramp = spec.on("log_ramp");
    let knee = match (spec.opt("knee_abs"), spec.has("_k")) {
        (Some(level), true) => Some((spec.number("knee_x", 0.25), (level / (power * spec.number("_k", 1.0))).min(1.0))),
        _ => None,
    };
    let ramp_gamma = spec.number("ramp_gamma", 1.0);
    // position along the ramp: 0 at the dim end, 1 at the bright corner (top, near edge)
    let along = move |rho: f64, phi: f64| (1.0 - diagonal) * (phi - p0) / (p1 - p0) + diagonal * (1.0 - (rho - r0) / (r1 - r0));
    let ramp = move |rho: f64, phi: f64| smooth(smooth((along(rho, phi) - 0.12) / 0.8));

    let emit: Radiance = Box::new(move |rho, phi, _| {
        let sr = rho.to_radians().sin();
        let far = smooth((r1 - rho) / far_feather);
        let bottom = smooth((phi - p0) * sr / bottom_feather);
        let top = smooth((p1 - phi) * sr / top_feather);
        let near = smooth((rho - r0) / near_feather).powf(near_power);
        let g = if log_ramp {
            let from_bright = 1.0 - unit((along(rho, phi) - 0.12) / 0.8);
            match knee {
                // two log-linear legs: peak to the knee (about clip) over the bright part, then down to `low` of it
                Some((knee_x, knee_level)) if from_bright < knee_x => knee_level.powf(from_bright / knee_x),
                Some((knee_x, knee_level)) => knee_level * low.powf((from_bright - knee_x).max(0.0) / (1.0 - knee_x)),
                None => low.powf(from_bright.powf(ramp_gamma)),
            }
        } else {
            low + (1.0 - low) * ramp(rho, phi)
        };
        power * g * far * bottom * top * near * (1.0 + texture.at(rho.to_radians() * radius, phi.to_radians() * radius * sr))
    });
    let mut scrim = ArcScrim::new(
        radius,
        around_camera(spec.number("axis_rel", 0.0), spec.number("axis_el", 0.0)),
        around_camera(spec.number("side_rel", 90.0), 0.0),
        band,
        floor_y,
        emit,
    );
    scrim.tint = scale(add(warm, neutral), 0.5);
    scrim.tint_fn = Some(Box::new(move |rho, phi| {
        let w = ramp(rho, phi);
        add(scale(warm, w), scale(neutral, 1.0 - w))
    }));
    scrim
}

fn band_of(spec: &Spec, capsule: bool) -> ScrimBand {
    let pair = |key: &str| match spec.list(key).as_deref() {
        Some(&[lo, hi]) => (lo, hi),
        _ => (0.0, 0.0),
    };
    ScrimBand { rho: pair("rho"), phi: pair("phi"), capsule }
}

/// A curved strip with round ends (a long rim light following the ball)
fn curved_strip(spec: &Spec, power: f64, floor_y: f64) -> ArcScrim {
    let band = band_of(spec, true);
    let ((r0, r1), (p0, p1)) = (band.rho, band.phi);
    let radius = spec.number("dist", 1.2);
    let texture = DiffuserTexture::new(seed(spec, 11), spec.number("tex", 0.03), spec.number("tex_scale", 0.3));
    let (centre, hot, roll_off, edge) =
        ((p0 + p1) / 2.0 + spec.number("hot_shift", 0.0), spec.number("hot", 0.3), spec.number("ew_deg", 0.4), spec.number("edge", 0.3));
    let emit: Radiance = Box::new(move |rho, phi, _| {
        let sd = band.distance(rho, phi);
        let q = smooth(sd.max(0.0) / roll_off);
        let inside = unit(sd / 0.2 + 0.5);
        let c = 1.0 - hot * ((phi - centre) / ((p1 - p0) / 2.0)).powi(2) - 0.4 * hot * ((rho - (r0 + r1) / 2.0) / ((r1 - r0) / 2.0)).powi(2);
        power * c * (1.0 - edge * (1.0 - q)) * inside * (1.0 + texture.at(rho.to_radians() * radius, phi.to_radians() * radius))
    });
    let mut scrim = ArcScrim::new(
        radius,
        around_camera(spec.number("axis_rel", 0.0), spec.number("axis_el", 0.0)),
        around_camera(spec.number("side_rel", 90.0), 0.0),
        band,
        floor_y,
        emit,
    );
    scrim.tint = spec.tint("tint", WHITE);
    scrim
}

/// A bare fresnel spot: small hot lens, a dimmer reflector ring falling off outward, dark housing, a hard beam edge
fn spot(spec: &Spec, power: f64, centre: Vec3, normal: Vec3) -> Panel {
    let lens = spec.number("a", 0.1);
    let ring = spec.number("ring", lens * 3.0);
    let texture = DiffuserTexture::new(seed(spec, 3), spec.number("tex", 0.0), 0.3);
    let ring_fall = spec.number("ring_fall", 0.85);
    let ring_level = match (spec.opt("ring_abs"), spec.has("_k")) {
        (Some(level), true) => level / (power * spec.number("_k", 1.0)),
        _ => spec.number("ring_level", 0.04),
    };
    let (lens_fall, lens_rings) = (spec.number("lens_fall", 0.3), spec.number("lens_rings", 0.0));
    let emit: Radiance = Box::new(move |x, y, _| {
        let r = x.hypot(y);
        let w = unit((r - lens) / (ring - lens));
        let reflector = ring_level * (1.0 - ring_fall * w.powf(0.8)) * (1.0 - 0.25 * (0.5 - 0.5 * (w * 5.0 * TAU).cos()));
        let u = r / lens;
        // fresnel lens: hot core, stepped concentric rings toward its rim
        let core = (1.0 - lens_fall * u * u) * (1.0 - lens_rings * (0.5 - 0.5 * (u * 4.0 * TAU).cos()));
        let k = unit((lens - r) / (0.08 * lens) + 0.5);
        power * (k * core * (1.0 + texture.at(x, y)) + (1.0 - k) * reflector)
    });
    let mut panel = Panel::new(centre, normal, ring, ring, 0.0, emit);
    panel.shape = PanelShape::Disc;
    panel.rim = spec.number("rim", 0.03);
    panel.beam = spec.number("beam", 6.0);
    panel.housing = power * spec.number("rim_level", 0.0);
    panel.cone = spec.opt("cone").filter(|c| *c != 0.0).map(|c| (c, spec.number("cone_soft", 2.0)));
    panel
}

/// An LED ring light: annulus `a` (outer) to `b` (inner), beads under a diffuser, a slight hotspot
fn ring_light(spec: &Spec, power: f64, centre: Vec3, normal: Vec3, a: f64, b: f64) -> Panel {
    let texture = DiffuserTexture::new(seed(spec, 5), spec.number("tex", 0.01), 0.4);
    let (beads, bead) = (spec.number("beads", 72.0), spec.number("bead_level", 0.03));
    let (hot, hot_angle) = (spec.number("hot", 0.12), spec.number("hot_angle", 60.0).to_radians());
    let zone = zone_level(spec);
    let (outer_zone, inner_zone, zone_power) =
        (spec.number("zone", 0.45) * (a - b), spec.number("zone_in", 0.0) * (a - b) + 1e-9, spec.number("zone_pow", 2.0));
    let (bead_edge, bead_sharp) = (spec.number("bead_edge", bead), spec.number("bead_sharp", 1.0));
    let emit: Radiance = Box::new(move |x, y, _| {
        let (r, angle) = (x.hypot(y), y.atan2(x));
        let (mid, half_width) = ((a + b) / 2.0, (a - b) / 2.0);
        // brighter toward the inner edge
        let across = 1.0 - 0.3 * ((r - mid) / half_width + 0.35).powi(2);
        let bead_wave = (0.5 - 0.5 * (angle * beads).cos()).powf(bead_sharp);
        let mut v = power * across * (1.0 + hot * (angle - hot_angle).cos()) * (1.0 + texture.at(x, y));
        let mut depth = bead;
        if let Some(low) = zone {
            let outer = zone_profile((a - r).max(0.0), outer_zone, low, zone_power);
            let inner = zone_profile((r - b).max(0.0), inner_zone, low, zone_power);
            v *= outer * inner;
            // beads: faint under the diffuser's core, more distinct in the dimmer edge zones
            depth = bead + (bead_edge - bead) * (1.0 - outer.min(inner).sqrt()) / (1.0 - low.min(0.99).sqrt());
        }
        v * (1.0 - unit(depth) * bead_wave)
    });
    let mut panel = Panel::new(centre, normal, a, b, spec.number("roll", 0.0), emit);
    panel.shape = PanelShape::Ring;
    panel.rim = spec.number("rim", 0.02);
    panel.housing = power * spec.number("rim_level", 0.01);
    if let (Some(housing), true) = (spec.opt("housing_abs"), spec.has("_k")) {
        // a dim housing ring a little outside the lit ring, a dark gap between
        let k = spec.number("_k", 1.0);
        let dist = spec.number("dist", 2.0);
        let gap = dist * spec.number("housing_gap_deg", 1.2).to_radians().tan();
        let width = dist * spec.number("housing_w_deg", 1.0).to_radians().tan();
        let (level, dark) = (housing / k, spec.number("rim_abs", 0.002) / k);
        panel.housing_fn = Some(Box::new(move |x, y| {
            let t = x.hypot(y) - a - gap;
            let in_band = unit(t / 0.002 + 0.5) * unit((width - t) / 0.002 + 0.5);
            dark + (level * (0.8 + 0.2 * (y.atan2(x) - 1.0).cos()) - dark) * in_band
        }));
    }
    panel
}

/// A beauty dish: dark deflector plate in the centre, a hot annulus around it, a silver bowl falling off toward a crisp lip
fn beauty_dish(spec: &Spec, power: f64, centre: Vec3, normal: Vec3, a: f64) -> Panel {
    let texture = DiffuserTexture::new(seed(spec, 9), spec.number("tex", 0.01), 0.3);
    // radii as fractions of `a`
    let (plate, peak, lip) = (spec.number("plate", 0.3), spec.number("peak", 0.38), spec.number("lip", 0.94));
    let k = spec.number("_k", 1.0);
    let has_k = spec.has("_k");
    let bowl_low = if has_k { spec.number("bowl_abs", 0.5) / (power * k) } else { 0.1 };
    let plate_level = if has_k { spec.number("plate_abs", 0.03) / (power * k) } else { 0.01 };
    let (hot, hot_angle) = (spec.number("hot", 0.1), spec.number("hot_angle", 90.0).to_radians());
    let (bowl_power, facets, facet_count) = (spec.number("bowl_pow", 0.8), spec.number("facets", 0.04), spec.number("nfacets", 16.0));
    let (plate_edge, plate_edge_width) = (spec.number("plate_edge", 0.0), spec.number("plate_edge_w", 0.006));
    let lip_abs = spec.opt("lip_abs").filter(|_| has_k).map(|level| level / (power * k));
    let lip_level = spec.number("lip_level", 0.6);
    let emit: Radiance = Box::new(move |x, y, _| {
        let (r, angle) = (x.hypot(y) / a, y.atan2(x));
        let rise = 0.55 + 0.45 * smooth(unit((r - plate) / (peak - plate)));
        let fall = bowl_low.powf(unit((r - peak) / (lip - peak)).powf(bowl_power));
        let bowl = rise * fall * (1.0 + hot * (angle - hot_angle).cos() * unit((r - plate) / (1.0 - plate)));
        let faceting = 1.0 - facets * (0.5 - 0.5 * (angle * facet_count).cos()) * unit((r - peak) / (1.0 - peak));
        let on_plate = unit((plate - r) * a / FINE_STEP_M + 0.5);
        let plate_glow = plate_level * (0.6 + 0.4 * r / plate) * (1.0 + plate_edge * (-(((plate - r) * a) / plate_edge_width).powi(2)).exp());
        let on_lip = unit((r - lip) * a / FINE_STEP_M + 0.5);
        let v = match lip_abs {
            // a bright crisp rolled rim at a set render level
            Some(level) => bowl * faceting * (1.0 - on_lip) + on_lip * level * (1.0 - 0.35 * ((r - lip) / (1.0 - lip)).powi(2)),
            None => bowl * faceting * (1.0 - on_lip * (1.0 - lip_level)),
        };
        power * (on_plate * plate_glow + (1.0 - on_plate) * v) * (1.0 + texture.at(x, y))
    });
    let mut panel = Panel::new(centre, normal, a, a, spec.number("roll", 0.0), emit);
    panel.shape = PanelShape::Disc;
    panel.rim = spec.number("rim", 0.01);
    panel.beam = spec.number("beam", 1.5);
    panel.housing = match (spec.opt("rim_abs"), has_k) {
        (Some(level), true) => level / k,
        _ => power * spec.number("rim_level", 0.0),
    };
    panel
}

/// The light `spec` describes; scrims are cut off below `floor_y`
pub fn make_light(spec: &Spec, floor_y: f64) -> Box<dyn Emitter> {
    let kind = spec.text("type", "softbox");
    let power = spec.number("power", 1.0);
    let tint = spec.tint("tint", WHITE);
    match kind {
        "arc" => return Box::new(gradient_scrim(spec, power, floor_y)),
        "arcstrip" => return Box::new(curved_strip(spec, power, floor_y)),
        _ => {}
    }

    let centre = scale(around_camera(spec.number("rel", 0.0), spec.number("el", 0.0)), spec.number("dist", 2.0));
    let mut normal = scale(centre, -1.0 / length(centre));
    if spec.on("yaw") {
        normal = rotate(normal, UP, spec.number("yaw", 0.0));
    }
    if spec.on("pitch") {
        normal = rotate(normal, cross(UP, normal), spec.number("pitch", 0.0));
    }
    let a = spec.number("a", 0.5);
    let b = spec.number("b", a);
    let mut panel = match kind {
        "spot" => spot(spec, power, centre, normal),
        "ring" => ring_light(spec, power, centre, normal, a, b),
        "dish" => beauty_dish(spec, power, centre, normal, a),
        _ => {
            let shape = match kind {
                "octa" => PanelShape::Octagon,
                "disc" => PanelShape::Disc,
                _ => PanelShape::Rect,
            };
            let face = face_radiance(spec, a, b, shape);
            let mut panel = Panel::new(centre, normal, a, b, spec.number("roll", 0.0), Box::new(move |x, y, p| power * face(x, y, p)));
            panel.shape = shape;
            panel.rim = spec.number("rim", 0.045);
            panel.beam = spec.number("beam", 1.0);
            panel.housing = power * spec.number("rim_level", 0.0);
            panel
        }
    };
    panel.tint = tint;
    Box::new(panel)
}
