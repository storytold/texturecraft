use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The workspace loader cannot silently drop a requested part scope
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct MaterialLoadParams {
    /// Forward-slash path relative to the read root.
    pub path: String,
}
