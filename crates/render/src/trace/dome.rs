use texturecraft_core::project::{DisplaySettings, DomeType};
use texturecraft_geom::Mesh;
use texturecraft_geom::glam::Vec3;

/// Geometry for primary misses only. A zero radius keeps the distant environment,
/// a positive scale projects the lower hemisphere onto the disk at the equator
#[derive(Clone, Copy, Default)]
pub(crate) struct Dome {
    pub center: Vec3,
    pub radius: f32,
    pub scale: f32,
}

impl Dome {
    pub fn new(mesh: &Mesh, display: &DisplaySettings, mesh_radius: f32) -> Self {
        if display.dome == DomeType::Infinite {
            return Self::default();
        }
        let (lo, hi) = mesh.bounds();
        let mut center = (lo + hi) * 0.5;
        let radius = mesh_radius * display.dome_radius.clamp(*DomeType::RADIUS.start(), *DomeType::RADIUS.end());
        let mut scale = 0.0;
        if display.dome == DomeType::Flat {
            center.y = lo.y;
            scale = display.dome_scale.clamp(*DomeType::SCALE.start(), *DomeType::SCALE.end());
        }
        Self { center, radius, scale }
    }

    /// The far intersection sees the inside of the dome even from a camera outside.
    /// The floor meets the sphere at the horizon for every magnification
    pub fn direction(self, origin: Vec3, dir: Vec3) -> Vec3 {
        if self.radius == 0.0 {
            return dir;
        }
        let offset = origin - self.center;
        let closest = offset - dir * offset.dot(dir);
        let half_chord_sq = self.radius * self.radius - closest.length_squared();
        if half_chord_sq <= 0.0 || half_chord_sq.sqrt() <= offset.dot(dir) {
            return dir;
        }
        let point = closest + dir * half_chord_sq.sqrt();
        if self.scale > 0.0 && point.y < 0.0 {
            if offset.y < 0.0 || dir.y >= 0.0 {
                return dir;
            }
            let mut floor = offset - dir * (offset.y / dir.y);
            floor.y = 0.0;
            let depth = self.radius - floor.length();
            if depth < 0.0 {
                return dir;
            }
            floor.y = -depth * self.scale;
            return floor.normalize();
        }
        point.normalize()
    }
}
