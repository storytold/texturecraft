use std::fs::File;
use std::io::BufReader;
use std::sync::{Arc, Mutex, PoisonError};

use super::archive_record::ArchiveRecord;
use super::native::CopyArchive;
use super::remembered_entry::RememberedEntry;
use super::source_file::SourceFile;
use crate::project_file::{MAX_ZIP_METADATA_BYTES, open_archive};

/// The live ZIP index and a handle for checking the source after copying.
pub(super) struct OpenedArchive {
    pub(super) archive: CopyArchive,
    pub(super) source: SourceFile,
}

impl OpenedArchive {
    pub(super) fn open(record: &ArchiveRecord) -> Option<Self> {
        let file = File::open(&record.path).ok()?;
        let source = SourceFile::new(record, file.try_clone().ok()?);
        if !source.is_unchanged() {
            return None;
        }

        let archive = open_archive(BufReader::new(file), MAX_ZIP_METADATA_BYTES).ok()?;
        Some(Self { archive: Arc::new(Mutex::new(archive)), source })
    }

    pub(super) fn matching_index(&self, name: &str, remembered: &RememberedEntry) -> Option<usize> {
        let archive = self.archive.lock().unwrap_or_else(PoisonError::into_inner);
        let index = archive.index_for_name(name)?;
        let entry = archive.by_index_data(index).ok()?;
        remembered.matches(entry).then_some(index)
    }
}
