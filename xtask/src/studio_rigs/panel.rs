//! A flat light (rectangle, disc, octagon or ring) facing the ball

use super::emitter::{Emitter, Radiance};
use super::geometry::{forward, unit};
use super::hit::Hit;
use super::panel_shape::PanelShape;
use super::sample_set::SampleSet;
use super::vec3::{UP, Vec3, add, cross, dot, normalize, scale, sub};

/// Below this the ray runs along the face or away from it
const GRAZING: f64 = 1e-6;
/// Hits nearer than this (m) are the ray's own start point
const NEAREST_HIT_M: f64 = 1e-4;
/// Smallest texel footprint (m) for anti-aliasing
const MIN_FOOTPRINT_M: f64 = 1e-5;

/// Radiance over the housing zone, instead of the constant `housing`
pub type HousingRadiance = Box<dyn Fn(f64, f64) -> f64 + Send + Sync>;

/// A flat light at `centre` facing `normal`, half extents `a` x `b` (m) on its right/up axes
pub struct Panel {
    centre: Vec3,
    normal: Vec3,
    right: Vec3,
    up: Vec3,
    a: f64,
    b: f64,
    emit: Radiance,
    pub tint: Vec3,
    pub shape: PanelShape,
    /// Exponent on the cosine off the face's normal
    pub beam: f64,
    /// Width (m) of the dim housing around the lit face
    pub rim: f64,
    pub housing: f64,
    pub housing_fn: Option<HousingRadiance>,
    /// Beam edge (half angle, softness), degrees
    pub cone: Option<(f64, f64)>,
}

impl Panel {
    /// A white rectangle without a housing; `roll` turns it in its own plane (degrees)
    pub fn new(centre: Vec3, normal: Vec3, a: f64, b: f64, roll: f64, emit: Radiance) -> Panel {
        let normal = normalize(normal);
        let up0 = if normal[1].abs() < 0.95 { UP } else { scale(forward(), -1.0) };
        let right = normalize(cross(up0, normal));
        let face_up = cross(normal, right);
        let (s, c) = roll.to_radians().sin_cos();
        Panel {
            centre,
            normal,
            right: add(scale(right, c), scale(face_up, s)),
            up: add(scale(right, -s), scale(face_up, c)),
            a,
            b,
            emit,
            tint: [1.0; 3],
            shape: PanelShape::Rect,
            beam: 1.0,
            rim: 0.0,
            housing: 0.0,
            housing_fn: None,
            cone: None,
        }
    }

    fn distance(&self, x: f64, y: f64) -> f64 {
        self.shape.distance(self.a, self.b, x, y)
    }
}

impl Emitter for Panel {
    fn hit(&self, origin: Vec3, dir: Vec3, texel: f64) -> Hit {
        let facing = dot(dir, self.normal);
        let t = dot(sub(self.centre, origin), self.normal) / facing.min(-GRAZING);
        if facing >= -GRAZING || t <= NEAREST_HIT_M {
            return Hit::MISS;
        }

        let point = add(origin, scale(dir, t));
        let local = sub(point, self.centre);
        let (x, y) = (dot(local, self.right), dot(local, self.up));
        let inside = self.distance(x, y);
        let footprint = (t * texel).max(MIN_FOOTPRINT_M);
        let cover = unit(inside / footprint + 0.5);
        let body = if self.shape == PanelShape::Ring {
            // the housing runs on both sides of a ring
            let r = x.hypot(y);
            let housed = (self.a + self.rim - r).min(r - (self.b - self.rim).max(0.0));
            unit(housed / footprint + 0.5)
        } else {
            unit((inside + self.rim) / footprint + 0.5)
        };
        Hit { t, cover, body, x, y, point }
    }

    fn samples(&self, n: usize) -> SampleSet {
        let half_y = if self.shape == PanelShape::Rect { self.b } else { self.a };
        let grid: Vec<f64> = (0..n).map(|k| (k as f64 + 0.5) / n as f64 * 2.0 - 1.0).collect();
        let mut set = SampleSet {
            points: Vec::new(),
            radiance: Vec::new(),
            area: (2.0 * self.a / n as f64) * (2.0 * half_y / n as f64),
            normals: Vec::new(),
            beam: self.beam,
            cone: self.cone,
            tint: self.tint,
        };
        for gy in &grid {
            for gx in &grid {
                let (x, y) = (gx * self.a, gy * half_y);
                if self.distance(x, y) <= 0.0 {
                    continue;
                }
                let point = add(self.centre, add(scale(self.right, x), scale(self.up, y)));
                set.radiance.push((self.emit)(x, y, point));
                set.points.push(point);
                set.normals.push(self.normal);
            }
        }
        set
    }

    fn radiance(&self, x: f64, y: f64, point: Vec3) -> f64 {
        (self.emit)(x, y, point)
    }

    fn housing(&self, x: f64, y: f64) -> f64 {
        self.housing_fn.as_ref().map_or(self.housing, |f| f(x, y))
    }

    fn colour(&self, _x: f64, _y: f64, value: f64) -> Vec3 {
        scale(self.tint, value)
    }
}
