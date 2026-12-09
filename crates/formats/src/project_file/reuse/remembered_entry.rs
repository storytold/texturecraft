use zip::read::ZipFileEntry;

use super::entry_identity::EntryIdentity;

/// Index metadata associated with a previously encoded or decoded entry.
pub(super) struct RememberedEntry {
    pub(super) identity: EntryIdentity,
    checksum: u32,
    compressed_bytes: u64,
    decoded_bytes: u64,
}

impl RememberedEntry {
    pub(super) fn new(identity: EntryIdentity, entry: ZipFileEntry<'_>) -> Self {
        Self { identity, checksum: entry.crc32(), compressed_bytes: entry.compressed_size(), decoded_bytes: entry.size() }
    }

    pub(super) fn matches(&self, entry: ZipFileEntry<'_>) -> bool {
        entry.crc32() == self.checksum && entry.compressed_size() == self.compressed_bytes && entry.size() == self.decoded_bytes
    }
}
