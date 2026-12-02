use super::gpu_curvature;
use super::{CurvatureLevels, Texels, UvGBuffer, Weak};

pub(super) struct CurvatureCache {
    pub(super) gbuf: Weak<UvGBuffer>,
    pub(super) map: Weak<Texels>,
    pub(super) size: [u32; 2],
    pub(super) needed: [bool; gpu_curvature::SIZES],
    pub(super) levels: CurvatureLevels,
}
