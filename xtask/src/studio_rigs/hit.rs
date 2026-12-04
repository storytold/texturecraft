//! Where a view ray meets an emitter

use super::vec3::Vec3;

/// A ray's hit on an emitter: distance, anti-aliased coverage of the lit face and of the face plus its housing, face coordinates
#[derive(Clone, Copy)]
pub struct Hit {
    /// Distance along the ray (m); infinite on a miss
    pub t: f64,
    pub cover: f64,
    pub body: f64,
    pub x: f64,
    pub y: f64,
    pub point: Vec3,
}

impl Hit {
    pub const MISS: Hit = Hit { t: f64::INFINITY, cover: 0.0, body: 0.0, x: 0.0, y: 0.0, point: [0.0; 3] };
}
