use std::collections::BTreeMap;

use texturecraft_compose::MaskGray;
use texturecraft_core::{BlendMode, Channel};

/// The paint sampled at the start of one fill.
pub(crate) struct FillPaint {
    pub opacity: f32,
    pub blend: BlendMode,
    pub values: BTreeMap<Channel, [f32; 3]>,
    pub gray: MaskGray,
}
