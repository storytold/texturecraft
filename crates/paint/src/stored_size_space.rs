//! A size space as stored: its name, plus the `screen_space` flag brushes had before there were three.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::size_space::SizeSpace;

/// What is written: the name, and the flag builds from before `SizeSpace` require to read a brush at all.
/// Texture has no flag value of its own, so those builds read it as Object (`screen_space` false).
#[derive(Serialize)]
struct WrittenSizeSpace {
    size_space: SizeSpace,
    screen_space: bool,
}

/// What is read: either or both keys. The name wins when both are there, as an older build that saves the brush again
/// writes the flag alone.
#[derive(Deserialize)]
struct ReadSizeSpace {
    #[serde(default)]
    size_space: Option<SizeSpace>,
    #[serde(default)]
    screen_space: Option<bool>,
}

/// Writes `size_space` and `screen_space` (true only for Viewport) as two keys of the brush.
pub(crate) fn serialize_size_space<S: Serializer>(size_space: &SizeSpace, serializer: S) -> Result<S::Ok, S::Error> {
    WrittenSizeSpace { size_space: *size_space, screen_space: *size_space == SizeSpace::Viewport }.serialize(serializer)
}

/// Reads the keys written by [`serialize_size_space`] or by a build that stored the flag alone (true is Viewport, false
/// Object); neither key reads as Object.
pub(crate) fn deserialize_size_space<'de, D: Deserializer<'de>>(deserializer: D) -> Result<SizeSpace, D::Error> {
    let stored = ReadSizeSpace::deserialize(deserializer)?;
    Ok(stored.size_space.or(stored.screen_space.map(SizeSpace::from_screen_space)).unwrap_or_default())
}
