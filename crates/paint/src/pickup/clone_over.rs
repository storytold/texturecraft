use std::collections::BTreeMap;

use texturecraft_core::{BlendMode, Channel, LayerId};

/// The blending a GPU clone takes out of its source: the painted row is the only draw over the
/// stack below it, unmasked and at full opacity, so each value depends only on the source texel
/// and on that stack at the destination texel.
#[derive(Clone, Debug)]
pub struct CloneOver {
    /// The root row drawing the paint, whose lower rows are the background
    pub row: LayerId,
    /// The channels to compensate; every other channel carries the source as it is
    pub modes: BTreeMap<Channel, BlendMode>,
}
