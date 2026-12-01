use super::{Texels, Weak};

pub(super) struct IdBakeCache {
    pub(super) size: [u32; 2],
    pub(super) data: Weak<Texels>,
    pub(super) view: wgpu::TextureView,
}
