use texturecraft_core::Channel;

/// One layer of a clone's source maps with a channel to compensate
pub(super) struct MapLayer<'a> {
    pub map: &'a wgpu::Texture,
    pub layer: u32,
    /// Whether the layer holds one channel of three components
    pub color: bool,
    /// The channel in each component the destination blends (a color channel only in the first)
    pub channels: [Option<Channel>; 4],
}
