//! How roughness picks a level of a prefiltered environment

/// How roughness picks a level: `Linear` (`rough * (levels-1)`, drawn environments) or `Perceptual` (`sqrt(rough) * (levels-1)`, images)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LodCurve {
    Linear,
    Perceptual,
}
