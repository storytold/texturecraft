use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::MeshExportParams;

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub(super) struct MeshExportWithReplacementParams {
    #[serde(flatten)]
    pub mesh: MeshExportParams,
    /// Set true to allow replacing files for gltf, fbx, dae and ply; for protected exports use mesh_export_no_overwrite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overwrite: Option<bool>,
}
