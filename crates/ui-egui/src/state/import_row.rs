use std::path::PathBuf;

use super::ResourceUsage;

/// One file waiting in the window
#[derive(Clone, Debug, PartialEq)]
pub struct ImportRow {
    pub id: u64,
    pub path: PathBuf,
    pub prefix: String,
    pub usage: ResourceUsage,
    /// Whether the file was looked at for `problem` yet
    pub checked: bool,
    /// Why the file can't be imported (not a picture, or damaged); None while it reads
    pub problem: Option<String>,
}
