use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use texturecraft_core::{Channel, NormalFormat};
use texturecraft_formats::pbr_maps::MapKind;

use super::MaterialKind;

/// An image file of a library
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapFile {
    pub path: PathBuf,
    pub bytes: u64,
}

/// One material of a library, at the size that is used
#[derive(Clone, Debug)]
pub struct FoundMaterial {
    /// Unique in its library: `Oak Planks 01`, or `Wall 01 (Plaster)` where two folders hold a `Wall 01`
    pub name: String,
    pub kind: MaterialKind,
    /// The size its files or folders name, in pixels; 0 when they name none
    pub size: u32,
    pub maps: BTreeMap<MapKind, MapFile>,
    /// The convention its normal map's name gives, OpenGL when it gives none
    pub normal_format: NormalFormat,
}

impl FoundMaterial {
    /// The size of its image files, about the size of its smart material file
    pub fn bytes(&self) -> u64 {
        self.maps.values().map(|file| file.bytes).sum()
    }

    /// The channels its maps fill
    pub(super) fn channels(&self) -> BTreeSet<Channel> {
        self.maps.keys().flat_map(|map| super::channels_of(*map)).copied().collect()
    }
}
