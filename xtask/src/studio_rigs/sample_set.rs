//! An emitter cut into small patches, to light points with it

use super::vec3::{Vec3, dot, length, scale, sub};

/// Patches of an emitter: centres, radiance, area each, facing; with the emitter's beam
pub struct SampleSet {
    pub points: Vec<Vec3>,
    pub radiance: Vec<f64>,
    pub area: f64,
    pub normals: Vec<Vec3>,
    /// Exponent on the cosine off the face's normal (1 = a plain diffuser)
    pub beam: f64,
    /// Beam edge (half angle, softness), degrees
    pub cone: Option<(f64, f64)>,
    pub tint: Vec3,
}

/// Irradiance (RGB) at `point` facing `normal` from every set
pub fn irradiance(point: Vec3, normal: Vec3, sets: &[SampleSet]) -> Vec3 {
    let mut total = [0.0; 3];
    for set in sets {
        let mut sum = 0.0;
        for k in 0..set.points.len() {
            let to = sub(set.points[k], point);
            let r = length(to);
            let at_point = (dot(normal, to) / r).max(0.0);
            let off_axis = (-dot(to, set.normals[k]) / r).max(0.0);
            let mut beam = off_axis.powf(set.beam);
            if let Some((half_angle, soft)) = set.cone {
                let angle = off_axis.clamp(-1.0, 1.0).acos().to_degrees();
                beam *= ((half_angle - angle) / soft + 0.5).clamp(0.0, 1.0);
            }
            sum += set.radiance[k] * set.area * at_point * beam / (r * r);
        }
        let lit = scale(set.tint, sum);
        total = [total[0] + lit[0], total[1] + lit[1], total[2] + lit[2]];
    }
    total
}
