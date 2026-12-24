use serde::{Deserialize, Serialize};

use crate::{GridAxis, ViewComponent};

/// Display-only settings. Colors are sRGB bytes
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ViewInspection {
    pub component: ViewComponent,
    pub divisor: f32,
    pub signed_colors: bool,
    pub positive: [u8; 3],
    pub negative: [u8; 3],
    pub grid: bool,
    pub grid_axis: GridAxis,
    pub grid_color: [u8; 3],
    pub grid_opacity: f32,
    pub wire_color: [u8; 3],
}

impl Default for ViewInspection {
    fn default() -> Self {
        Self {
            component: ViewComponent::All,
            divisor: 1.0,
            signed_colors: false,
            positive: [255, 145, 30],
            negative: [40, 155, 255],
            grid: false,
            grid_axis: GridAxis::Y,
            grid_color: [190; 3],
            grid_opacity: 0.6,
            wire_color: [160; 3],
        }
    }
}

impl ViewInspection {
    pub const MAX_DIVISOR: f32 = 65536.0;

    /// These channels can exceed the range of the packed viewport textures
    pub fn needs_float_view(self, channel: crate::Channel) -> bool {
        self.component != ViewComponent::Alpha && self.divisor > 1.0 && matches!(channel, crate::Channel::Height | crate::Channel::Emissive)
    }

    pub fn bounded(mut self) -> Self {
        self.divisor = self.divisor.clamp(1.0, Self::MAX_DIVISOR);
        self.grid_opacity = self.grid_opacity.clamp(0.0, 1.0);
        self
    }
}
