//! Anything in a rig that gives off light: a flat panel or a curved scrim

use super::hit::Hit;
use super::sample_set::SampleSet;
use super::vec3::Vec3;

/// Radiance at face point (`x`, `y`) (m, or degrees on a scrim), world point given too
pub type Radiance = Box<dyn Fn(f64, f64, Vec3) -> f64 + Send + Sync>;

/// A light source of a rig
pub trait Emitter: Send + Sync {
    /// Where the ray from `origin` along unit `dir` meets the emitter; `texel` = the map's texel angle (radians), for anti-aliasing
    fn hit(&self, origin: Vec3, dir: Vec3, texel: f64) -> Hit;
    /// The emitter cut into about `n` x `n` patches
    fn samples(&self, n: usize) -> SampleSet;
    fn radiance(&self, x: f64, y: f64, point: Vec3) -> f64;
    /// Radiance of the dim housing just outside the lit face
    fn housing(&self, x: f64, y: f64) -> f64;
    /// `value` as RGB at face point (`x`, `y`)
    fn colour(&self, x: f64, y: f64, value: f64) -> Vec3;
}
