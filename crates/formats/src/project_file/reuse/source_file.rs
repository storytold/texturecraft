use std::fs::File;
use std::path::PathBuf;
use std::time::SystemTime;

use super::archive_record::ArchiveRecord;

/// A handle to the copied file, independent of replacement of its directory entry.
pub(super) struct SourceFile {
    pub(super) path: PathBuf,
    file: File,
    bytes: u64,
    modified: SystemTime,
}

impl SourceFile {
    pub(super) fn new(record: &ArchiveRecord, file: File) -> Self {
        Self { path: record.path.clone(), file, bytes: record.snapshot.bytes, modified: record.snapshot.modified }
    }

    pub(super) fn is_unchanged(&self) -> bool {
        self.file.metadata().is_ok_and(|metadata| metadata.len() == self.bytes && metadata.modified().is_ok_and(|modified| modified == self.modified))
    }
}
