use std::io::{Seek, Write};

use zip::ZipWriter;

#[cfg(not(target_arch = "wasm32"))]
use super::native::CopyArchive;
use crate::Result;

/// An entry to copy instead of compressing its body again.
#[cfg(not(target_arch = "wasm32"))]
pub(in crate::project_file) struct EarlierEntry {
    archive: CopyArchive,
    index: usize,
}

#[cfg(not(target_arch = "wasm32"))]
impl EarlierEntry {
    pub(super) fn new(archive: CopyArchive, index: usize) -> Self {
        Self { archive, index }
    }

    pub(in crate::project_file) fn write_to<W: Write + Seek>(self, zip: &mut ZipWriter<W>) -> Result<()> {
        use crate::project_file::zip_err;

        let mut archive = self.archive.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = archive.by_index_raw(self.index).map_err(zip_err)?;
        zip.raw_copy_file(entry).map_err(zip_err)
    }
}

/// Browser saves only write entries from the current document.
#[cfg(target_arch = "wasm32")]
pub(in crate::project_file) enum EarlierEntry {}

#[cfg(target_arch = "wasm32")]
impl EarlierEntry {
    pub(in crate::project_file) fn write_to<W: Write + Seek>(self, _zip: &mut ZipWriter<W>) -> Result<()> {
        match self {}
    }
}
