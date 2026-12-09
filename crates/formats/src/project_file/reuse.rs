//! Reuse compressed entries whose data still matches a previously opened or saved archive.
//!
//! The cache retains archive metadata and weak references to entry data. Edits move shared
//! data to a new allocation, so a match can skip serialization and compression of that entry.

mod earlier_entry;
mod entry_source;
pub(super) use earlier_entry::EarlierEntry;
pub(super) use entry_source::EntrySource;

#[cfg(not(target_arch = "wasm32"))]
mod archive_record;
#[cfg(not(target_arch = "wasm32"))]
mod archive_snapshot;
#[cfg(not(target_arch = "wasm32"))]
mod entry_identity;
#[cfg(not(target_arch = "wasm32"))]
mod opened_archive;
#[cfg(not(target_arch = "wasm32"))]
mod remembered_entry;
#[cfg(not(target_arch = "wasm32"))]
mod save_reuse;
#[cfg(not(target_arch = "wasm32"))]
mod source_file;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use save_reuse::SaveReuse;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::collections::HashSet;
    use std::fs::{File, Metadata};
    use std::io::{self, BufReader, Read, Seek};
    use std::path::Path;
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

    use zip::ZipArchive;

    use super::archive_record::ArchiveRecord;
    use super::archive_snapshot::ArchiveSnapshot;
    use super::opened_archive::OpenedArchive;
    use super::save_reuse::SaveReuse;
    use super::{EarlierEntry, EntrySource};
    use crate::project_file::{ProjectFile, baked_entry_name, entries::Entry, layer_entry_name, mask_entry_name, zip_err};
    use crate::{FormatError, Result};

    // Keep several recent manual saves and autosaves without retaining the history of every document
    const MAX_REMEMBERED_ARCHIVES: usize = 16;
    static RECORDS: Mutex<Vec<ArchiveRecord>> = Mutex::new(Vec::new());

    fn records() -> MutexGuard<'static, Vec<ArchiveRecord>> {
        RECORDS.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Give matching save entries their compressed source and remember the data written.
    pub(in crate::project_file) fn attach(entries: &mut [Entry<'_>]) -> SaveReuse {
        let mut records = records();
        let mut opened = (0..records.len()).map(|_| None).collect::<Vec<_>>();
        let mut copied = vec![false; records.len()];
        let mut written_entries = Vec::new();

        for entry in entries {
            let Some(source) = &entry.source else { continue };

            for ((record, archive), copied_from_archive) in records.iter().zip(&mut opened).zip(&mut copied).rev() {
                let Some(remembered) = record.snapshot.entries.get(&entry.name).filter(|remembered| source.matches(&remembered.identity)) else { continue };

                let Some(archive) = archive.get_or_insert_with(|| OpenedArchive::open(record)) else { continue };

                if let Some(index) = archive.matching_index(&entry.name, remembered) {
                    entry.copy = Some(EarlierEntry::new(Arc::clone(&archive.archive), index));
                    *copied_from_archive = true;
                    break;
                }
            }

            written_entries.push((entry.name.clone(), source.identity(), entry.copy.is_some()));
        }

        let mut stale = opened.iter().map(|archive| matches!(archive, Some(None)));
        records.retain(|_| !stale.next().unwrap_or(false));

        let sources =
            opened.into_iter().zip(copied).filter_map(|(archive, copied)| archive.flatten().filter(|_| copied).map(|archive| archive.source)).collect();
        SaveReuse { entries: written_entries, sources }
    }

    /// Forget sources whose open file changed while it was being copied.
    pub(in crate::project_file) fn unchanged_sources(reused: &SaveReuse) -> bool {
        let mut unchanged = true;
        for source in &reused.sources {
            if !source.is_unchanged() {
                remember(&source.path, None);
                unchanged = false;
            }
        }

        unchanged
    }

    /// A failed copy must not use the same sources again on retry.
    pub(in crate::project_file) fn forget_sources(reused: &SaveReuse) {
        let mut records = records();
        records.retain(|record| reused.sources.iter().all(|source| record.path != source.path));
    }

    /// Validate copied payloads in the temporary output before it can replace the target.
    pub(in crate::project_file) fn written(path: &Path, reused: SaveReuse) -> Result<Option<ArchiveSnapshot>> {
        if reused.entries.is_empty() {
            return Ok(None);
        }

        let inspected = (|| -> Result<_> {
            let file = File::open(path)?;
            let metadata = file.metadata()?;
            let mut archive = ZipArchive::new(BufReader::new(file)).map_err(zip_err)?;

            // A raw ZIP copy preserves the index checksum without checking the bytes it read
            for (name, _, _) in reused.entries.iter().filter(|(_, _, copied)| *copied) {
                let mut entry = archive.by_name(name).map_err(zip_err)?;
                if io::copy(&mut entry, &mut io::sink())? != entry.size() {
                    return Err(FormatError::Invalid(format!("copied project entry {name} has an incorrect size")));
                }
            }

            Ok((archive, metadata))
        })();

        match inspected {
            Err(error) if !reused.sources.is_empty() => {
                forget_sources(&reused);

                Err(FormatError::Invalid(format!("could not verify copied project entries: {error}. Try saving again")))
            }
            Err(_) => Ok(None),
            Ok((archive, metadata)) => Ok(ArchiveSnapshot::new(&archive, &metadata, reused.entries.into_iter().map(|(name, identity, _)| (name, identity)))),
        }
    }

    /// Pair the retained raster entries with the index that supplied the loaded values.
    pub(in crate::project_file) fn loaded(
        archive: &ZipArchive<impl Read + Seek>,
        before: &Metadata,
        project_file: &ProjectFile,
        aliased: &HashSet<String>,
    ) -> Option<ArchiveSnapshot> {
        let layers = project_file.pixels.layers.iter().map(|(&(id, channel), image)| (layer_entry_name(id, channel), EntrySource::Tiles(image)));
        let masks = project_file.pixels.masks.iter().map(|(&id, image)| (mask_entry_name(id), EntrySource::Tiles(image)));
        let baked = project_file.baked.iter().flat_map(|(&texture_set, maps)| {
            maps.maps.iter().map(move |(&map, values)| {
                let layout = (maps.resolution, maps.height(map), map.components());
                (baked_entry_name(texture_set, map), EntrySource::Floats(values, layout))
            })
        });

        // The last alias can supply different data than the canonical entry
        let entries = layers.chain(masks).chain(baked).filter(|(name, _)| !aliased.contains(name)).map(|(name, source)| (name, source.identity()));
        ArchiveSnapshot::new(archive, before, entries)
    }

    /// Replace the record for a path after opening or committing a saved file.
    pub(in crate::project_file) fn remember(path: &Path, snapshot: Option<ArchiveSnapshot>) {
        let mut records = records();
        records.retain(|record| record.path != path);
        if let Some(snapshot) = snapshot.filter(|snapshot| !snapshot.entries.is_empty()) {
            if records.len() == MAX_REMEMBERED_ARCHIVES {
                records.remove(0);
            }

            records.push(ArchiveRecord { path: path.to_path_buf(), snapshot });
        }
    }

    pub(super) type CopyArchive = Arc<Mutex<ZipArchive<craft_zip::MetadataReader<BufReader<File>>>>>;
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) use native::{attach, forget_sources, loaded, remember, unchanged_sources, written};
