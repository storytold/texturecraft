//! Per-tile imported images replacing a UV-tiled baked mesh map

use std::collections::BTreeMap;

use texturecraft_core::BakedMap;

/// Imported UDIM tile resources that replaced a baked mesh map on `texture_set`
pub(crate) struct TiledReplacement {
    pub texture_set: usize,
    pub map: BakedMap,
    pub tiles: BTreeMap<u32, String>,
}
