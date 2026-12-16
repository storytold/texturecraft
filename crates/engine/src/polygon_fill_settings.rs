use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use texturecraft_core::{BlendMode, Channel};

use crate::{FillHitTest, FillMode, FillSelection};

/// The options of Polygon Fill, kept when another project opens and between runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PolygonFillSettings {
    pub mode: FillMode,
    pub selection: FillSelection,
    pub hit_test: FillHitTest,
    pub visible_only: bool,
    pub opacity: f32,
    pub blend: BlendMode,
    pub enabled: BTreeSet<Channel>,
    pub mask_value: f32,
}

impl Default for PolygonFillSettings {
    fn default() -> Self {
        Self {
            mode: FillMode::Polygon,
            selection: FillSelection::Rectangle,
            hit_test: FillHitTest::Intersection,
            visible_only: true,
            opacity: 1.0,
            blend: BlendMode::Normal,
            enabled: [Channel::BaseColor].into_iter().collect(),
            mask_value: 1.0,
        }
    }
}

impl PolygonFillSettings {
    /// A fill can use paint blend modes. Layer pass-through and disabling are layer operations.
    pub fn supports_blend(mode: BlendMode) -> bool {
        !matches!(mode, BlendMode::Passthrough | BlendMode::Disable)
    }

    pub(crate) fn sanitized(mut self) -> Self {
        self.opacity = if self.opacity.is_finite() { self.opacity.clamp(0.0, 1.0) } else { 1.0 };
        self.mask_value = if self.mask_value.is_finite() { self.mask_value.clamp(0.0, 1.0) } else { 1.0 };
        if !Self::supports_blend(self.blend) {
            self.blend = BlendMode::Normal;
        }

        self
    }
}
