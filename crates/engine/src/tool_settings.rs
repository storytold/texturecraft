//! The tool settings that outlive a project: they are kept when another project opens and are
//! saved with the UI state, so the next session starts with the same brush.

use serde::{Deserialize, Serialize};

use crate::PolygonFillSettings;
use crate::brush_dynamics::BrushDynamics;
use crate::session::{CloneFrom, StencilLook, Tool, ToolState};
use texturecraft_paint::BrushSettings;

/// Brush, symmetry, stencil placement, smudge strength, clone mode and alignment and path switches. Left out
/// because they belong to one project: the clone source point, the stencil image, the points of
/// the path being drawn and the brush's image alpha (an image resource of that project).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolSettings {
    pub brush: BrushSettings,
    /// When set, the main brush stores general values even if Smudge was active on save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    smudge_dynamics: Option<BrushDynamics>,
    pub stencil: StencilLook,
    pub smudge_strength: f32,
    pub clone_from: CloneFrom,
    /// Settings saved before the Aligned switch existed keep its default (on)
    #[serde(default = "aligned_by_default")]
    pub clone_aligned: bool,
    pub path_closed: bool,
    pub path_fill: bool,
    #[serde(default)]
    pub polygon_fill: PolygonFillSettings,
}

fn aligned_by_default() -> bool {
    true
}

impl Default for ToolSettings {
    fn default() -> Self {
        ToolSettings::of(&ToolState::default())
    }
}

impl ToolSettings {
    /// Seed first-launch brush values without changing defaults used by saved data or headless sessions.
    pub fn initialize_first_launch(tool: &mut ToolState) {
        let general =
            if tool.path.editing.is_some() || !tool.path.points.is_empty() { tool.general_brush_dynamics() } else { BrushDynamics::FIRST_LAUNCH_GENERAL };
        let (active, inactive) =
            if tool.tool == Tool::Smudge { (BrushDynamics::FIRST_LAUNCH_SMUDGE, general) } else { (general, BrushDynamics::FIRST_LAUNCH_SMUDGE) };
        active.apply(&mut tool.brush);
        tool.inactive_brush_dynamics = Some(inactive);
    }

    /// The settings `tool` has now.
    pub fn of(tool: &ToolState) -> ToolSettings {
        let mut brush = tool.brush.clone();
        brush.alpha_image = None;
        let mut smudge_dynamics = tool.inactive_brush_dynamics;
        if tool.tool == Tool::Smudge
            && let Some(inactive) = &mut smudge_dynamics
        {
            inactive.swap_with(&mut brush);
        }
        ToolSettings {
            brush,
            smudge_dynamics,
            stencil: tool.stencil.as_ref().map_or(tool.stencil_look, |stencil| stencil.look()),
            smudge_strength: tool.smudge_strength,
            clone_from: tool.clone_from,
            clone_aligned: tool.clone_aligned,
            path_closed: tool.path.closed,
            path_fill: tool.path.fill,
            polygon_fill: tool.polygon_fill.clone(),
        }
    }

    /// Make `tool` use these settings, leaving what belongs to its project alone.
    pub fn apply(&self, tool: &mut ToolState) {
        let alpha_image = tool.brush.alpha_image.take();
        tool.brush = self.brush.clone().sanitized();
        tool.inactive_brush_dynamics = self.smudge_dynamics.map(|dynamics| {
            let mut brush = tool.brush.clone();
            dynamics.apply(&mut brush);
            BrushDynamics::of(&brush.sanitized())
        });
        if tool.tool == Tool::Smudge
            && let Some(inactive) = &mut tool.inactive_brush_dynamics
        {
            inactive.swap_with(&mut tool.brush);
        }

        // An image alpha names a resource of the project that was open; the library alpha is global
        tool.brush.alpha_image = alpha_image;
        tool.stencil_look = self.stencil.sanitized();
        tool.smudge_strength = if self.smudge_strength.is_finite() { self.smudge_strength.clamp(0.0, 1.0) } else { crate::session::default_smudge_strength() };
        tool.clone_from = self.clone_from;
        tool.clone_aligned = self.clone_aligned;
        tool.path.closed = self.path_closed;
        tool.path.fill = self.path_fill;
        tool.polygon_fill = self.polygon_fill.clone().sanitized();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FillMode, FillSelection};
    use texturecraft_core::{BlendMode, Channel};

    #[test]
    fn legacy_preferences_get_safe_fill_defaults_and_new_choices_round_trip() {
        let mut saved = serde_json::to_value(ToolSettings::default()).unwrap();
        saved.as_object_mut().unwrap().remove("polygon_fill");
        let legacy: ToolSettings = serde_json::from_value(saved).unwrap();
        assert_eq!(legacy.polygon_fill.mode, FillMode::Polygon);
        assert_eq!(legacy.polygon_fill.enabled, [Channel::BaseColor].into_iter().collect());

        let mut tool = ToolState::default();
        let brush_channels = tool.enabled.clone();
        tool.polygon_fill.selection = FillSelection::PartialLoop;
        tool.polygon_fill.blend = BlendMode::Multiply;
        tool.polygon_fill.enabled.insert(Channel::Roughness);
        let saved = serde_json::to_value(ToolSettings::of(&tool)).unwrap();
        let settings: ToolSettings = serde_json::from_value(saved).unwrap();
        let mut reopened = ToolState::default();
        settings.apply(&mut reopened);
        assert_eq!(reopened.polygon_fill, tool.polygon_fill);
        assert_eq!(reopened.enabled, brush_channels);
    }
}
