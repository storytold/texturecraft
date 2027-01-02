use bytemuck::{Pod, Zeroable};

/// `CloneOverParams` in clone_over.wgsl
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Parameters {
    pub source: [u32; 2],
    pub under: [u32; 2],
    pub size: [u32; 2],
    pub pitch: u32,
    pub layer: u32,
    pub blends: [u32; 4],
    pub signs: [u32; 4],
    pub color: u32,
    pub padding: [u32; 3],
}
