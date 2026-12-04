//! One tapered scratch

use super::super::AA;

/// One tapered scratch, widest at `skew` (-1..1) along its length
pub(super) struct ScratchLens {
    pub(super) centre: [f32; 2],
    /// Unit direction along the scratch
    pub(super) direction: [f32; 2],
    pub(super) half_length: f32,
    /// Half width at the widest point
    pub(super) half_width: f32,
    pub(super) depth: f32,
    pub(super) skew: f32,
}

impl ScratchLens {
    /// The scratch's value at (x, y): `profile` shapes its cross section, `end_exponent` its taper and `value_fade` how it dims to the ends
    pub(super) fn value(&self, x: f32, y: f32, profile: f32, end_exponent: f32, value_fade: f32) -> f32 {
        let (dx, dy) = (x - self.centre[0], y - self.centre[1]);
        let along = (dx * self.direction[0] + dy * self.direction[1]) / self.half_length;
        let across = (-dx * self.direction[1] + dy * self.direction[0]).abs();

        // Under a pixel wide it keeps half a pixel and fades instead of breaking up
        let narrowest = AA * 0.5;
        // Never wider than its widest point, so a pixel past that is untouched: most pixels a scratch is tested at
        if across >= self.half_width.max(narrowest) {
            return 0.0;
        }

        // Where along the scratch -1..1, measured from its widest point
        let from_widest = if along < self.skew { (along - self.skew) / (1.0 + self.skew) } else { (along - self.skew) / (1.0 - self.skew) };
        let body = (1.0 - from_widest * from_widest).clamp(0.0, 1.0);
        let half_width_here = self.half_width * body.powf(end_exponent);

        let across_share = across / half_width_here.max(narrowest);
        let cross = if profile < 0.75 { 1.0 - across_share * across_share } else { 1.0 - across_share };
        let mut strength = cross.clamp(0.0, 1.0).powf(profile) * (half_width_here / narrowest).min(1.0);
        if value_fade > 0.0 {
            strength *= body.powf(value_fade);
        }
        self.depth * strength
    }
}
