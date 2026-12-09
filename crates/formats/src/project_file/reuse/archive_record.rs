use std::path::PathBuf;

use super::archive_snapshot::ArchiveSnapshot;

pub(super) struct ArchiveRecord {
    pub(super) path: PathBuf,
    pub(super) snapshot: ArchiveSnapshot,
}
