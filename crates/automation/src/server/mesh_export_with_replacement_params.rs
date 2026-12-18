use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::MeshExportParams;

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
pub(super) struct MeshExportWithReplacementParams {
    #[serde(flatten)]
    pub mesh: MeshExportParams,
    /// Exports may replace files. Use mesh_export_no_overwrite to preserve existing destinations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overwrite: Option<bool>,
}
