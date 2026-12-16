//! How one prefiltered level samples its source

/// How one prefiltered level samples its source: the GGX lobe's alpha, the samples per texel, whether they read the pyramid trilinearly, and the finest pyramid level they read
#[derive(Clone, Copy, Debug)]
pub(super) struct Lobe {
    pub(super) alpha: f32,
    pub(super) samples: u32,
    pub(super) trilinear: bool,
    pub(super) min_lod: f32,
}
