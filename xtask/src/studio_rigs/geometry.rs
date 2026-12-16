//! Directions around the ball, the default camera, rotations and the face fall-off curves

use super::vec3::{Vec3, add, cross, dot, normalize, scale};

/// The default viewport camera's azimuth around the ball (degrees), measured from a direction grid rendered behind the ball in the default viewport camera
pub const CAMERA_AZIMUTH_DEG: f64 = -125.0;
/// The default viewport camera looks down on the ball from this elevation (degrees), measured the same way
pub const CAMERA_ELEVATION_DEG: f64 = 13.7;

/// Unit direction at azimuth `az` and elevation `el` (degrees) in the map's frame
pub fn direction(az: f64, el: f64) -> Vec3 {
    let (a, e) = (az.to_radians(), el.to_radians());
    [e.cos() * a.sin(), e.sin(), -e.cos() * a.cos()]
}

/// Unit direction `rel` degrees around from the default camera (+90 = the camera's right, 180 = behind the ball), `el` up
pub fn around_camera(rel: f64, el: f64) -> Vec3 {
    direction(CAMERA_AZIMUTH_DEG - rel, el)
}

/// Toward the camera, on the horizon
pub fn forward() -> Vec3 {
    around_camera(0.0, 0.0)
}

/// Toward the camera's right, on the horizon
pub fn side() -> Vec3 {
    around_camera(90.0, 0.0)
}

/// `v` turned `deg` degrees about `axis` (Rodrigues)
pub fn rotate(v: Vec3, axis: Vec3, deg: f64) -> Vec3 {
    let k = normalize(axis);
    let (s, c) = deg.to_radians().sin_cos();
    add(add(scale(v, c), scale(cross(k, v), s)), scale(k, dot(k, v) * (1.0 - c)))
}

/// Smoothstep over 0..1
pub fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Face fall-off relative to the centre (1): one ramp over the outer `zone` (m) from `low` at the outline up to the core
pub fn zone_profile(edge_distance: f64, zone: f64, low: f64, power: f64) -> f64 {
    let low = low.min(1.0);
    low + (1.0 - low) * smooth(edge_distance / zone.max(1e-9)).powf(power)
}

/// `x` clamped to 0..1
pub fn unit(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}
