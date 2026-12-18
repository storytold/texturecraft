use serde::{Deserialize, Serialize};
use texturecraft_paint::BrushSettings;

/// Flow and spacing are the only brush settings that differ between the general brush and Smudge.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct BrushDynamics {
    flow: f32,
    spacing: f32,
}

impl BrushDynamics {
    pub(crate) const FIRST_LAUNCH_GENERAL: Self = Self { flow: 1.0, spacing: 0.20 };
    pub(crate) const FIRST_LAUNCH_SMUDGE: Self = Self { flow: 0.50, spacing: 0.03 };

    pub(crate) fn of(brush: &BrushSettings) -> Self {
        Self { flow: brush.flow, spacing: brush.spacing }
    }

    pub(crate) fn apply(self, brush: &mut BrushSettings) {
        brush.flow = self.flow;
        brush.spacing = self.spacing;
    }

    pub(crate) fn swap_with(&mut self, brush: &mut BrushSettings) {
        let previous = Self::of(brush);
        self.apply(brush);
        *self = previous;
    }
}
