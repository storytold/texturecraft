//! Copying unchanged entries from a project file this process saved or opened.
//!
//! Baked maps, paint layers and meshes stay the same through most saves, and compressing them
//! again is most of the work of a save. After a save or an open, each such entry of the file is
//! remembered together with the data it holds, by a weak reference to that data. Editing shared
//! data while a weak reference exists always moves it to a new allocation, so a remembered entry
//! matches only data that is still exactly what the file holds. The next save copies a matching
//! entry from that file as it is compressed, if the file still has the length, modification time
//! and entry checksum it had; anything else is compressed again. A save whose source file changes
//! while the entries are copied fails before it replaces the target, and the file is forgotten.

use std::sync::Arc;

use texturecraft_texel::TileImage;

/// The shared data an entry encodes.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(super) enum Source<'a> {
    /// A dense map: its values and their width, height and components.
    Floats(&'a Arc<Vec<f32>>, (u32, u32, usize)),
    Tiles(&'a TileImage),
    Bytes(&'a Arc<Vec<u8>>),
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) use native::{EarlierEntry, attach, loaded, remember, unchanged_sources, written};

/// Entries are never copied on the web: a save there builds the file in memory.
#[cfg(target_arch = "wasm32")]
pub(super) enum EarlierEntry {}

#[cfg(target_arch = "wasm32")]
impl EarlierEntry {
    pub(super) fn write_to<W: std::io::Write + std::io::Seek>(self, _zip: &mut zip::ZipWriter<W>) -> crate::Result<()> {
        match self {}
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::collections::{HashMap, HashSet};
    use std::fs::File;
    use std::io::{BufReader, Read, Seek, Write};
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex, PoisonError, Weak};
    use std::time::SystemTime;

    use texturecraft_texel::TileIdentity;
    use zip::{ZipArchive, ZipWriter};

    use super::Source;
    use crate::Result;
    use crate::project_file::entries::Entry;
    use crate::project_file::zip_err;

    type Archive = Arc<Mutex<ZipArchive<BufReader<File>>>>;

    /// What a remembered entry was written from.
    enum Held {
        Floats(Weak<Vec<f32>>, (u32, u32, usize)),
        Tiles(TileIdentity, (u32, u32, usize)),
        Bytes(Weak<Vec<u8>>),
    }

    impl Source<'_> {
        fn hold(&self) -> Held {
            match self {
                Source::Floats(data, layout) => Held::Floats(Arc::downgrade(data), *layout),
                Source::Tiles(image) => Held::Tiles(image.identity(), (image.width(), image.height(), image.comps())),
                Source::Bytes(bytes) => Held::Bytes(Arc::downgrade(bytes)),
            }
        }

        /// Whether this is the very data `held` was taken from: a live allocation is never at the
        /// address of another one a weak reference still keeps.
        fn is(&self, held: &Held) -> bool {
            match (self, held) {
                (Source::Floats(data, layout), Held::Floats(weak, held_layout)) => layout == held_layout && std::ptr::eq(Arc::as_ptr(data), weak.as_ptr()),
                (Source::Tiles(image), Held::Tiles(identity, layout)) => {
                    (image.width(), image.height(), image.comps()) == *layout && image.matches_identity(identity)
                }
                (Source::Bytes(bytes), Held::Bytes(weak)) => std::ptr::eq(Arc::as_ptr(bytes), weak.as_ptr()),
                _ => false,
            }
        }
    }

    /// One entry of a remembered file.
    struct Remembered {
        held: Held,
        crc32: u32,
        compressed_size: u64,
        size: u64,
    }

    /// A project file as this process left it.
    struct FileRecord {
        path: PathBuf,
        len: u64,
        modified: SystemTime,
        entries: HashMap<String, Remembered>,
    }

    static RECORDS: Mutex<Vec<FileRecord>> = Mutex::new(Vec::new());

    fn records() -> std::sync::MutexGuard<'static, Vec<FileRecord>> {
        RECORDS.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// An entry to copy from an earlier file instead of compressing it.
    pub(in crate::project_file) struct EarlierEntry {
        archive: Archive,
        index: usize,
    }

    impl EarlierEntry {
        pub(in crate::project_file) fn write_to<W: Write + Seek>(self, zip: &mut ZipWriter<W>) -> Result<()> {
            let mut archive = self.archive.lock().unwrap_or_else(PoisonError::into_inner);
            let entry = archive.by_index_raw(self.index).map_err(zip_err)?;
            zip.raw_copy_file(entry).map_err(zip_err)
        }
    }

    /// A remembered file opened for copying, with a second handle on the same file to see whether
    /// it changed while entries were copied.
    struct Opened {
        archive: Archive,
        probe: Probe,
    }

    /// A file entries are copied from, as it was when it was opened.
    struct Probe {
        path: PathBuf,
        file: File,
        len: u64,
        modified: SystemTime,
    }

    /// Entries of a save, by name, with the data they are written from, and the files they are
    /// copied from.
    pub(in crate::project_file) struct Reused {
        held: Vec<(String, Held)>,
        sources: Vec<Probe>,
    }

    /// Whether every file the save copied from still has the length and modification time it had
    /// when it was opened. A file that changed is forgotten, so the next save writes it afresh.
    pub(in crate::project_file) fn unchanged_sources(reused: &Reused) -> bool {
        let mut unchanged = true;
        for probe in &reused.sources {
            let same =
                probe.file.metadata().is_ok_and(|metadata| metadata.len() == probe.len && metadata.modified().is_ok_and(|modified| modified == probe.modified));
            if !same {
                records().retain(|record| record.path != probe.path);
                unchanged = false;
            }
        }

        unchanged
    }

    /// Give every entry whose data a remembered file still holds a copy from that file. Returns
    /// what the entries were written from, for [`remember`] once the save is in place.
    pub(in crate::project_file) fn attach(entries: &mut [Entry<'_>]) -> Reused {
        let mut records = records();
        let mut opened: Vec<Option<Option<Opened>>> = records.iter().map(|_| None).collect();
        let mut copied = vec![false; records.len()];
        let mut held = Vec::new();
        for entry in entries.iter_mut() {
            let Some(source) = &entry.source else { continue };
            held.push((entry.name.clone(), source.hold()));
            for ((record, archive), copied) in records.iter().zip(opened.iter_mut()).zip(copied.iter_mut()) {
                let Some(remembered) = record.entries.get(&entry.name).filter(|remembered| source.is(&remembered.held)) else { continue };
                let Some(archive) = archive.get_or_insert_with(|| open_unchanged(record)) else { continue };
                if let Some(index) = matching_index(&archive.archive, &entry.name, remembered) {
                    entry.copy = Some(EarlierEntry { archive: Arc::clone(&archive.archive), index });
                    *copied = true;
                    break;
                }
            }
        }

        // Files that changed since this process left them can never be copied from again
        let mut stale = opened.iter().map(|archive| matches!(archive, Some(None)));
        records.retain(|_| !stale.next().unwrap_or(false));

        let sources =
            opened.into_iter().zip(copied).filter_map(|(archive, copied)| archive.flatten().filter(|_| copied).map(|archive| archive.probe)).collect();

        Reused { held, sources }
    }

    /// The remembered file, if it is still as this process left it.
    fn open_unchanged(record: &FileRecord) -> Option<Opened> {
        let file = File::open(&record.path).ok()?;
        let metadata = file.metadata().ok()?;
        if metadata.len() != record.len || metadata.modified().ok()? != record.modified {
            return None;
        }

        let probe = Probe { path: record.path.clone(), file: file.try_clone().ok()?, len: record.len, modified: record.modified };
        let archive = ZipArchive::new(BufReader::new(file)).ok()?;
        Some(Opened { archive: Arc::new(Mutex::new(archive)), probe })
    }

    fn matching_index(archive: &Archive, name: &str, remembered: &Remembered) -> Option<usize> {
        let archive = archive.lock().unwrap_or_else(PoisonError::into_inner);
        let index = archive.index_for_name(name)?;
        let entry = archive.by_index_data(index).ok()?;
        (entry.crc32() == remembered.crc32 && entry.compressed_size() == remembered.compressed_size && entry.size() == remembered.size).then_some(index)
    }

    /// A written or loaded file's entries, as remembered under its path.
    pub(in crate::project_file) struct Snapshot {
        len: u64,
        modified: SystemTime,
        entries: HashMap<String, Remembered>,
    }

    /// The entries a save just wrote to `file` (its temporary path, before it replaces the target).
    pub(in crate::project_file) fn written(file: &Path, reused: Reused) -> Option<Snapshot> {
        let file = File::open(file).ok()?;
        let metadata = file.metadata().ok()?;
        let archive = ZipArchive::new(BufReader::new(file)).ok()?;
        snapshot(&archive, &metadata, reused.held)
    }

    /// Pair the loaded data with the index that supplied it and the file state before loading.
    pub(in crate::project_file) fn loaded(
        archive: &ZipArchive<impl Read + Seek>,
        before: &std::fs::Metadata,
        project_file: &crate::project_file::ProjectFile,
        aliased: &HashSet<String>,
    ) -> Option<Snapshot> {
        // A later alias can overwrite what the archive stores under the canonical name
        let entries = crate::project_file::entries(project_file).ok()?;
        let held = entries
            .iter()
            .filter(|entry| !aliased.contains(&entry.name))
            .filter_map(|entry| Some((entry.name.clone(), entry.source.as_ref()?.hold())))
            .collect();
        snapshot(archive, before, held)
    }

    fn snapshot(archive: &ZipArchive<impl Read + Seek>, metadata: &std::fs::Metadata, held: Vec<(String, Held)>) -> Option<Snapshot> {
        let modified = metadata.modified().ok()?;
        let mut entries = HashMap::new();
        for (name, held) in held {
            let Some(entry) = archive.index_for_name(&name).and_then(|index| archive.by_index_data(index).ok()) else { continue };
            entries.insert(name, Remembered { held, crc32: entry.crc32(), compressed_size: entry.compressed_size(), size: entry.size() });
        }

        Some(Snapshot { len: metadata.len(), modified, entries })
    }

    /// `path` now holds the file of `snapshot` (or a file nothing is known about, for `None`).
    pub(in crate::project_file) fn remember(path: &Path, snapshot: Option<Snapshot>) {
        let mut records = records();
        records.retain(|record| record.path != path);
        if let Some(Snapshot { len, modified, entries }) = snapshot.filter(|snapshot| !snapshot.entries.is_empty()) {
            records.push(FileRecord { path: path.to_path_buf(), len, modified, entries });
        }
    }
}
