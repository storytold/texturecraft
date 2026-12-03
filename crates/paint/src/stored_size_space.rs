//! A stored size space, also as the flag projects and presets saved before there were three.

use serde::{Deserialize, Deserializer};

use crate::size_space::SizeSpace;

/// A [`SizeSpace`] as stored: its name, or the earlier `screen_space` flag.
#[derive(Deserialize)]
#[serde(untagged)]
enum StoredSizeSpace {
    Space(SizeSpace),
    ScreenSpace(bool),
}

/// Reads a [`SizeSpace`] or the earlier `screen_space` flag (true is Viewport, false Object).
pub(crate) fn deserialize_size_space<'de, D: Deserializer<'de>>(deserializer: D) -> Result<SizeSpace, D::Error> {
    Ok(match StoredSizeSpace::deserialize(deserializer)? {
        StoredSizeSpace::Space(space) => space,
        StoredSizeSpace::ScreenSpace(screen_space) => SizeSpace::from_screen_space(screen_space),
    })
}
