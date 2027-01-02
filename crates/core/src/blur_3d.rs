//! The 3D Blur filter's settings: Gaussian blur over 3D world-space surface neighbours

use serde::{Deserialize, Serialize};

/// Blurs texels over neighbours on the 3D surface so the result continues across UV seams
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Blur3d {
    /// Blur radius as a fraction of the mesh bounds' longest side (0..=[`Self::MAX_RADIUS`])
    pub radius: f32,
    /// Grid subdivision quality (0..=1): higher uses finer 3D cells and more neighbour checks
    pub quality: f32,
}

impl Blur3d {
    /// The 3D Blur filter as the library adds it
    pub const LIBRARY: Blur3d = Blur3d { radius: 0.02, quality: 0.5 };

    /// The slider's end for Radius, as a fraction of the mesh bounds' longest side
    pub const SLIDER_MAX_RADIUS: f32 = 0.25;

    /// The widest Radius accepted, as a fraction of the mesh bounds' longest side
    pub const MAX_RADIUS: f32 = 0.5;

    /// Coarsest and finest number of 3D grid cells per radius along each axis
    pub const MIN_SUBDIVISIONS: i32 = 2;
    pub const MAX_SUBDIVISIONS: i32 = 5;

    /// Radius brought into range (non-finite values fall back to the library default)
    pub fn clamped_radius(&self) -> f32 {
        if self.radius.is_finite() { self.radius.clamp(0.0, Self::MAX_RADIUS) } else { Self::LIBRARY.radius }
    }

    /// Quality brought into 0..=1 (non-finite values fall back to the library default)
    pub fn clamped_quality(&self) -> f32 {
        if self.quality.is_finite() { self.quality.clamp(0.0, 1.0) } else { Self::LIBRARY.quality }
    }

    /// Grid cells per radius along each axis, from [`Self::MIN_SUBDIVISIONS`] to [`Self::MAX_SUBDIVISIONS`]
    pub fn subdivisions(&self) -> i32 {
        let quality = self.clamped_quality();
        let span = (Self::MAX_SUBDIVISIONS - Self::MIN_SUBDIVISIONS) as f32;
        (Self::MIN_SUBDIVISIONS + (quality * span).floor() as i32).clamp(Self::MIN_SUBDIVISIONS, Self::MAX_SUBDIVISIONS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamping_and_subdivisions_handle_bounds_and_non_finite_inputs() {
        let default = Blur3d::LIBRARY;

        assert_eq!(default.clamped_radius(), Blur3d::LIBRARY.radius);
        assert_eq!(default.clamped_quality(), Blur3d::LIBRARY.quality);
        assert!((Blur3d::MIN_SUBDIVISIONS..=Blur3d::MAX_SUBDIVISIONS).contains(&default.subdivisions()));

        assert_eq!(Blur3d { radius: 0.0, ..default }.clamped_radius(), 0.0);
        assert_eq!(Blur3d { radius: -1.0, ..default }.clamped_radius(), 0.0);
        assert_eq!(Blur3d { radius: 10.0, ..default }.clamped_radius(), Blur3d::MAX_RADIUS);
        assert_eq!(Blur3d { radius: f32::NAN, ..default }.clamped_radius(), Blur3d::LIBRARY.radius);
        assert_eq!(Blur3d { radius: f32::INFINITY, ..default }.clamped_radius(), Blur3d::LIBRARY.radius);
        assert_eq!(Blur3d { radius: f32::NEG_INFINITY, ..default }.clamped_radius(), Blur3d::LIBRARY.radius);

        assert_eq!(Blur3d { quality: -0.5, ..default }.subdivisions(), Blur3d::MIN_SUBDIVISIONS);
        assert_eq!(Blur3d { quality: 2.0, ..default }.subdivisions(), Blur3d::MAX_SUBDIVISIONS);
        assert_eq!(Blur3d { quality: f32::NAN, ..default }.clamped_quality(), Blur3d::LIBRARY.quality);
        assert_eq!(Blur3d { quality: f32::INFINITY, ..default }.clamped_quality(), Blur3d::LIBRARY.quality);
        assert!(Blur3d { quality: 1.0, ..default }.subdivisions() > Blur3d { quality: 0.0, ..default }.subdivisions());

        let json = serde_json::to_value(default).unwrap();
        assert_eq!(serde_json::from_value::<Blur3d>(json).unwrap(), default);
    }
}
