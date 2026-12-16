//! The outline of a curved scrim

/// The scrim's outline in (rho, phi) degrees; a capsule has round ends
#[derive(Clone, Copy)]
pub struct ScrimBand {
    pub rho: (f64, f64),
    pub phi: (f64, f64),
    pub capsule: bool,
}

impl ScrimBand {
    /// Signed distance (degrees) to the outline, positive inside
    pub fn distance(&self, rho: f64, phi: f64) -> f64 {
        let ((r0, r1), (p0, p1)) = (self.rho, self.phi);
        if !self.capsule {
            let across_phi = rho.to_radians().sin() * (phi - p0).min(p1 - phi);
            return (rho - r0).min(r1 - rho).min(across_phi);
        }
        let (rc, hw) = ((r0 + r1) / 2.0, (r1 - r0) / 2.0);
        let src = rc.to_radians().sin();
        let s = phi * src;
        let (s0, s1) = (p0 * src + hw, p1 * src - hw);
        hw - (rho - rc).hypot(s - s.max(s0).min(s1))
    }
}
