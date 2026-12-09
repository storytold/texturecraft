use std::sync::Arc;

use texturecraft_texel::TileImage;

#[cfg(not(target_arch = "wasm32"))]
use super::entry_identity::EntryIdentity;

/// Shared data an archive entry encodes.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(in crate::project_file) enum EntrySource<'a> {
    Floats(&'a Arc<Vec<f32>>, (u32, u32, usize)),
    Tiles(&'a TileImage),
    Bytes(&'a Arc<Vec<u8>>),
}

#[cfg(not(target_arch = "wasm32"))]
impl EntrySource<'_> {
    pub(super) fn identity(&self) -> EntryIdentity {
        match self {
            Self::Floats(data, layout) => EntryIdentity::Floats(Arc::downgrade(data), *layout),
            Self::Tiles(image) => EntryIdentity::Tiles(image.identity(), (image.width(), image.height(), image.comps())),
            Self::Bytes(bytes) => EntryIdentity::Bytes(Arc::downgrade(bytes)),
        }
    }

    pub(super) fn matches(&self, identity: &EntryIdentity) -> bool {
        match (self, identity) {
            (Self::Floats(data, layout), EntryIdentity::Floats(weak, remembered_layout)) => {
                layout == remembered_layout && std::ptr::eq(Arc::as_ptr(data), weak.as_ptr())
            }
            (Self::Tiles(image), EntryIdentity::Tiles(identity, layout)) => {
                (image.width(), image.height(), image.comps()) == *layout && image.matches_identity(identity)
            }
            (Self::Bytes(bytes), EntryIdentity::Bytes(weak)) => std::ptr::eq(Arc::as_ptr(bytes), weak.as_ptr()),
            _ => false,
        }
    }
}
