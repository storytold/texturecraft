//! A big curved scrim on a sphere around the ball, wrapping one side

use super::emitter::{Emitter, Radiance};
use super::hit::Hit;
use super::sample_set::SampleSet;
use super::scrim_band::ScrimBand;
use super::vec3::{UP, Vec3, add, dot, normalize, scale, sub};

/// RGB along the scrim at (rho, phi) degrees
pub type ScrimTint = Box<dyn Fn(f64, f64) -> Vec3 + Send + Sync>;

/// A band `rho` degrees off an axis between angles `phi` around it (0 = toward `toward`, 90 = up) on a sphere, cut at the floor; face coordinates are (rho, phi)
pub struct ArcScrim {
    radius: f64,
    axis: Vec3,
    e1: Vec3,
    e2: Vec3,
    pub band: ScrimBand,
    floor_y: f64,
    emit: Radiance,
    pub tint: Vec3,
    /// Colour along the scrim, instead of the flat `tint`
    pub tint_fn: Option<ScrimTint>,
}

impl ArcScrim {
    /// A white scrim; `toward` sets where phi 0 points
    pub fn new(radius: f64, axis: Vec3, toward: Vec3, band: ScrimBand, floor_y: f64, emit: Radiance) -> ArcScrim {
        let axis = normalize(axis);
        let e1 = normalize(sub(UP, scale(axis, dot(UP, axis))));
        let e2 = normalize(sub(sub(toward, scale(axis, dot(toward, axis))), scale(e1, dot(toward, e1))));
        ArcScrim { radius, axis, e1, e2, band, floor_y, emit, tint: [1.0; 3], tint_fn: None }
    }

    fn coords(&self, unit_dir: Vec3) -> (f64, f64) {
        let rho = dot(unit_dir, self.axis).clamp(-1.0, 1.0).acos().to_degrees();
        let phi = dot(unit_dir, self.e1).atan2(dot(unit_dir, self.e2)).to_degrees();
        (rho, phi)
    }
}

impl Emitter for ArcScrim {
    fn hit(&self, origin: Vec3, dir: Vec3, texel: f64) -> Hit {
        let b = dot(origin, dir);
        let c = dot(origin, origin) - self.radius * self.radius;
        let disc = b * b - c;
        if disc <= 0.0 || c >= 0.0 {
            return Hit::MISS;
        }

        let t = -b + disc.sqrt();
        let point = add(origin, scale(dir, t));
        let (rho, phi) = self.coords(scale(point, 1.0 / self.radius));
        let cover = if point[1] > self.floor_y {
            let footprint = texel.to_degrees() * t / self.radius;
            (self.band.distance(rho, phi) / footprint + 0.5).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Hit { t, cover, body: cover, x: rho, y: phi, point }
    }

    fn samples(&self, n: usize) -> SampleSet {
        let ((r0, r1), (p0, p1)) = (self.band.rho, self.band.phi);
        let step = |k: usize| (k as f64 + 0.5) / n as f64;
        let cell = (r1 - r0).to_radians() / n as f64 * (p1 - p0).to_radians() / n as f64;
        let mut cells = Vec::new();
        for i in 0..n {
            for j in 0..n {
                let (rho, phi) = (r0 + step(j) * (r1 - r0), p0 + step(i) * (p1 - p0));
                let (sr, cr) = rho.to_radians().sin_cos();
                let (sp, cp) = phi.to_radians().sin_cos();
                let dir = add(scale(self.axis, cr), scale(add(scale(self.e2, cp), scale(self.e1, sp)), sr));
                cells.push((rho, phi, dir, self.radius * self.radius * sr * cell));
            }
        }
        let mean_area = cells.iter().map(|c| c.3).sum::<f64>() / cells.len().max(1) as f64;
        let mut set = SampleSet { points: Vec::new(), radiance: Vec::new(), area: mean_area, normals: Vec::new(), beam: 1.0, cone: None, tint: self.tint };
        for (rho, phi, dir, area) in cells {
            let point = scale(dir, self.radius);
            if point[1] <= self.floor_y {
                continue;
            }
            // patches shrink toward the axis: weight each by its own area against the mean
            set.radiance.push((self.emit)(rho, phi, point) * area / mean_area);
            set.points.push(point);
            set.normals.push(scale(dir, -1.0));
        }
        set
    }

    fn radiance(&self, x: f64, y: f64, point: Vec3) -> f64 {
        (self.emit)(x, y, point)
    }

    fn housing(&self, _x: f64, _y: f64) -> f64 {
        0.0
    }

    fn colour(&self, x: f64, y: f64, value: f64) -> Vec3 {
        scale(self.tint_fn.as_ref().map_or(self.tint, |f| f(x, y)), value)
    }
}
