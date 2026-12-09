use std::sync::Weak;

use texturecraft_texel::TileIdentity;

/// Weak identity preserves the address for comparison without retaining the pixels or mesh.
pub(super) enum EntryIdentity {
    Floats(Weak<Vec<f32>>, (u32, u32, usize)),
    Tiles(TileIdentity, (u32, u32, usize)),
    Bytes(Weak<Vec<u8>>),
}
