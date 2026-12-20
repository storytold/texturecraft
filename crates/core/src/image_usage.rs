use serde::{Deserialize, Serialize};

/// The project shelf category chosen when importing a file, independent of where it is currently used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageUsage {
    Alpha,
    Environment,
}
