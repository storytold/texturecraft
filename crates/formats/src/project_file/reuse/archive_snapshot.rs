use std::collections::HashMap;
use std::fs::Metadata;
use std::io::{Read, Seek};
use std::time::SystemTime;

use zip::ZipArchive;

use super::entry_identity::EntryIdentity;
use super::remembered_entry::RememberedEntry;

/// The index entries of a file that still have corresponding in-memory data.
pub(in crate::project_file) struct ArchiveSnapshot {
    pub(super) bytes: u64,
    pub(super) modified: SystemTime,
    pub(super) entries: HashMap<String, RememberedEntry>,
}

impl ArchiveSnapshot {
    pub(super) fn new(
        archive: &ZipArchive<impl Read + Seek>,
        metadata: &Metadata,
        identities: impl IntoIterator<Item = (String, EntryIdentity)>,
    ) -> Option<Self> {
        let modified = metadata.modified().ok()?;
        let entries = identities
            .into_iter()
            .filter_map(|(name, identity)| {
                let entry = archive.by_index_data(archive.index_for_name(&name)?).ok()?;
                Some((name, RememberedEntry::new(identity, entry)))
            })
            .collect();

        Some(Self { bytes: metadata.len(), modified, entries })
    }
}
