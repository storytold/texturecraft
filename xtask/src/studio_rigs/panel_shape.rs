//! The outline of a flat light

/// The outline of a flat light; `a` and `b` are its half extents (a ring: outer and inner radius)
#[derive(Clone, Copy, PartialEq)]
pub enum PanelShape {
    Rect,
    Disc,
    Ring,
    Octagon,
}

/// Octagon: the diagonal faces sit at the same distance as the straight ones (1 / cos 22.5°)
const OCTAGON_DIAGONAL: f64 = 1.0824;

impl PanelShape {
    /// Signed distance (m) from face point (`x`, `y`) to the outline, positive inside
    pub fn distance(self, a: f64, b: f64, x: f64, y: f64) -> f64 {
        match self {
            PanelShape::Disc => a - x.hypot(y),
            PanelShape::Ring => {
                let r = x.hypot(y);
                (a - r).min(r - b)
            }
            PanelShape::Octagon => a - octagon_radius(x, y),
            PanelShape::Rect => (a - x.abs()).min(b - y.abs()),
        }
    }
}

/// The octagon "radius" of a face point: an octagon of half width `a` is where this equals `a`
pub fn octagon_radius(x: f64, y: f64) -> f64 {
    let square = x.abs().max(y.abs());
    let diagonal = (x.abs() + y.abs()) / std::f64::consts::SQRT_2;
    square.max(diagonal * OCTAGON_DIAGONAL)
}
