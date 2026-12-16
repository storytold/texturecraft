//! A white fabric light tent around the ball, lit by lamps outside it

use super::diffuser_texture::DiffuserTexture;
use super::emitter::{Emitter, Radiance};
use super::geometry::{CAMERA_ELEVATION_DEG, forward, side, smooth, unit};
use super::lights::make_light;
use super::panel::Panel;
use super::sample_set::{SampleSet, irradiance};
use super::spec::Spec;
use super::vec3::{UP, Vec3, add, dot, mean, scale};
use std::f64::consts::{PI, SQRT_2};

/// Patches per side when the lamps light the fabric, and when the walls light the floor
const LAMP_SAMPLES: usize = 6;
const WALL_SAMPLES: usize = 5;
/// Width (m) of the anti-aliased porthole edge
const HOLE_STEP_M: f64 = 0.004;

/// One fabric panel of the tent
struct Face {
    centre: Vec3,
    normal: Vec3,
    half: (f64, f64),
    gain: f64,
    key: &'static str,
    seed: u64,
    /// The roof is sewn from four panels, corner to centre
    sewn_cross: bool,
    /// A wall has no seam where it meets the floor sweep
    wall: bool,
    /// Porthole (x, y, radius) in face metres
    hole: Option<[f64; 3]>,
}

/// The tent's panels and its floor sweep; walls first
pub fn tent(spec: &Spec) -> Vec<Box<dyn Emitter>> {
    let half = spec.number("half", 0.6);
    let (floor_y, top) = (spec.number("floor_y", -0.4), spec.number("top", 0.8));
    let lamps: Vec<SampleSet> = spec
        .children("lamps")
        .iter()
        .map(|lamp| make_light(&Spec::new(&lamp.with(&[("tex", 0.0), ("frame_deg", 0.0)])), f64::NEG_INFINITY).samples(LAMP_SAMPLES))
        .collect();
    let lamps = std::sync::Arc::new(lamps);
    let (centre_y, half_height) = ((top + floor_y) / 2.0, (top - floor_y) / 2.0);
    let hole_y = half * CAMERA_ELEVATION_DEG.to_radians().tan() - centre_y;
    // porthole on the camera axis
    let hole = match spec.list("hole").as_deref() {
        Some(&[x, y, r]) => [x, y, r],
        _ => [0.0, hole_y, spec.number("hole_r", 0.12)],
    };
    let at = |dir: Vec3| add(scale(dir, half), scale(UP, centre_y));
    let wall = |centre, normal, gain, key, seed| Face { centre, normal, half: (half, half_height), gain, key, seed, sewn_cross: false, wall: true, hole: None };
    let faces = [
        wall(at(scale(side(), -1.0)), side(), 1.0, "left", 11),
        wall(at(side()), scale(side(), -1.0), 1.0, "right", 12),
        wall(at(scale(forward(), -1.0)), forward(), 0.95, "back", 13),
        Face {
            centre: scale(UP, top),
            normal: scale(UP, -1.0),
            half: (half, half),
            gain: 1.0,
            key: "roof",
            seed: 14,
            sewn_cross: true,
            wall: false,
            hole: None,
        },
        Face { hole: Some(hole), ..wall(at(forward()), scale(forward(), -1.0), spec.number("front_gain", 0.55), "front", 15) },
    ];
    let tints = spec.child("face_tints");
    let mut panels: Vec<Panel> = faces
        .into_iter()
        .map(|face| {
            let emit = fabric(spec, &face, std::sync::Arc::clone(&lamps));
            let mut panel = Panel::new(face.centre, face.normal, face.half.0, face.half.1, 0.0, emit);
            panel.tint = tints.map_or([1.0; 3], |t| t.tint(face.key, [1.0; 3]));
            panel
        })
        .collect();

    let walls: Vec<SampleSet> = panels.iter().take(4).map(|p| p.samples(WALL_SAMPLES)).collect();
    let albedo = spec.number("floor_albedo", 0.85);
    let (grad, dip, dip_radius) = (spec.number("fl_grad", 0.0), spec.number("fl_dip", 0.0), spec.number("fl_dip_r", 0.3));
    let back_dir = scale(forward(), -1.0);
    // sweep floor: brighter toward the back, a little darker right under the ball
    let floor_emit: Radiance = Box::new(move |_, _, p| {
        let back = dot(p, back_dir) / half;
        let g = (1.0 + grad * back) * (1.0 - dip * (-(p[0].hypot(p[2]) / dip_radius).powi(2)).exp());
        albedo / PI * mean(irradiance(p, UP, &walls)) * g
    });
    panels.push(Panel::new(scale(UP, floor_y), UP, half, half, 0.0, floor_emit));
    panels.into_iter().map(|p| Box::new(p) as Box<dyn Emitter>).collect()
}

/// The fabric's glow: lamp light let through, a base level, sewn seams with a roll-off, a faint weave, a porthole with a grey rim
fn fabric(spec: &Spec, face: &Face, lamps: std::sync::Arc<Vec<SampleSet>>) -> Radiance {
    let (a, b) = face.half;
    let texture = DiffuserTexture::new(face.seed, spec.number("tex", 0.015), spec.number("tex_scale", 0.6));
    let (trans, base, gain) = (spec.number("trans", 0.35), spec.number("base", 0.08), face.gain);
    let (seam_width, seam_depth, roll) = (spec.number("seam", 0.006), spec.number("seam_depth", 0.45), spec.number("roll", 0.1));
    let cap = spec.number("tex_cap", 1.0);
    let (rim_width, rim_level, hole_level) = (spec.number("hole_rim", 0.016), spec.number("hole_rim_level", 0.5), spec.number("hole_level", 0.002));
    let (outward, cross, wall, hole) = (scale(face.normal, -1.0), face.sewn_cross, face.wall, face.hole);
    Box::new(move |x, y, p| {
        let lit = mean(irradiance(p, outward, &lamps));
        let mut ed = (a - x.abs()).min(b - if wall { y } else { y.abs() });
        if cross {
            ed = ed.min((x.abs() - y.abs()).abs() / SQRT_2);
        }
        let ed = ed.max(0.0);
        let seam = (1.0 - seam_depth * (-(ed / seam_width).powi(2)).exp()) * (1.0 - roll + roll * smooth(ed / (2.5 * seam_width)));
        let mut val = (base + trans * lit / PI) * gain * seam * (1.0 + texture.at(x, y).clamp(-cap, cap));
        if let Some([hx, hy, hr]) = hole {
            let into_hole = hr - (x - hx).hypot(y - hy);
            let k = unit(into_hole / HOLE_STEP_M + 0.5);
            let band = unit((into_hole + rim_width) / HOLE_STEP_M + 0.5) * (1.0 - k);
            val = val * (1.0 - k) * (1.0 - band * (1.0 - rim_level)) + hole_level * k;
        }
        val
    })
}
