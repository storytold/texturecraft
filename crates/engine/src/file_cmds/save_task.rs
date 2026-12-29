use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use texturecraft_core::PROJECT_EXT;
use texturecraft_formats::{ProjectFile, RamReservation, project_file::SaveProgress};
use texturecraft_geom::Mesh;

use super::{BakePaintMaps, SaveOutput, ext_of, fe, prepare_archive, save_target::SaveTarget};
use crate::Result;
use crate::commands::bad;
use crate::session::Session;

/// A manual save of the document at the moment it was requested. Large payloads are shared
/// until the worker assembles the archive.
pub struct SaveTask {
    target: SaveTarget,
    archive: ProjectFile<Arc<Vec<u8>>, Arc<Vec<u8>>>,
    bake_paint: BakePaintMaps,
    uv_source: Option<Arc<Mesh>>,
    stroke_replays: crate::stroke_replay::StrokeReplays,
    mesh: Arc<Mesh>,
}

impl Session {
    pub fn save_task(&self, path: &str, adopt: bool) -> SaveTask {
        let path = if ext_of(path) == PROJECT_EXT { path.to_string() } else { format!("{path}.{PROJECT_EXT}") };
        let saved_revision = (!self.stroke_active()).then_some(self.save_revision);

        SaveTask {
            target: SaveTarget { project_id: self.project_id, saved_revision, adopt, path, copy_from: None },
            archive: self.capture_archive(self.doc.resources.clone(), Arc::clone),
            bake_paint: self.doc.bake_paint.clone(),
            uv_source: self.saved_uv_source().cloned(),
            stroke_replays: self.doc.stroke_replays.clone(),
            mesh: self.mesh.clone(),
        }
    }

    /// Save a copy without replacing the active project's archive.
    pub fn save_copy_task(&self, path: &str) -> SaveTask {
        let mut task = self.save_task(path, false);
        task.target.copy_from = self.path.clone();
        task
    }
}

impl SaveTask {
    /// Complete the atomic write on the worker. Waiting for a previous save to release the
    /// RAM allowance also happens here.
    pub fn run(self, progress: Option<&SaveProgress>) -> Result<SaveOutput> {
        self.run_with_reservation(progress, || RamReservation::for_save().map_err(fe))
    }

    fn run_with_reservation(mut self, progress: Option<&SaveProgress>, reserve: impl FnOnce() -> Result<RamReservation>) -> Result<SaveOutput> {
        let mut reservation = reserve()?;
        let path = Path::new(&self.target.path);

        // Other saves in this process cannot replace the archive between the identity reads
        if self.target.copy_from.as_deref().is_some_and(|current| same_archive(Path::new(current), path)) {
            return Err(bad("file.saveCopy", "Choose a different file for the project copy"));
        }

        prepare_archive(&mut self.archive, self.uv_source.as_deref(), &self.bake_paint, (&self.stroke_replays, &self.mesh));
        drop(self.uv_source);
        drop(self.bake_paint);
        drop(self.stroke_replays);
        drop(self.mesh);

        match progress {
            Some(progress) => reservation.save_with_progress(path, &self.archive, progress),
            None => reservation.save(path, &self.archive),
        }
        .map_err(fe)?;

        Ok(SaveOutput { path: self.target.path, project_id: self.target.project_id, saved_revision: self.target.saved_revision, adopt: self.target.adopt })
    }
}

fn same_archive(current: &Path, target: &Path) -> bool {
    if current == target || same_file_identity(current, target) {
        return true;
    }

    let (Some(current), Some(target)) = (archive_location(current), archive_location(target)) else { return false };
    current == target || archive_referent(current).as_ref() == Some(&target)
}

// The active archive may have been opened through a file link. Follow its relative links
// even if the final file is missing, so a copy cannot take over the archive's location.
fn archive_referent(mut location: PathBuf) -> Option<PathBuf> {
    let mut followed = HashSet::new();
    loop {
        let link = match std::fs::read_link(&location) {
            Ok(link) => link,
            Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::InvalidInput) => return Some(location),
            Err(_) => return None,
        };
        let next = archive_location(&location.parent()?.join(link))?;
        if !followed.insert(location) {
            return None;
        }
        location = next;
    }
}

// Resolve the directory independently so replacing the archive cannot change its location
fn archive_location(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?;
    let directory = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    Some(directory.canonicalize().ok()?.join(name))
}

// Use the filesystem's identity for aliases and spelling without assuming case rules for the volume
#[cfg(unix)]
fn same_file_identity(current: &Path, target: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;

    matches!((current.metadata(), target.metadata()), (Ok(current), Ok(target)) if (current.dev(), current.ino()) == (target.dev(), target.ino()))
}

#[cfg(not(unix))]
fn same_file_identity(current: &Path, target: &Path) -> bool {
    same_file::is_same_file(current, target).unwrap_or(false)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn a_missing_archive_still_has_a_location() {
        let directory = tempfile::tempdir().unwrap();
        let other = directory.path().join("other");
        std::fs::create_dir(&other).unwrap();
        let original = directory.path().join("project.tcraft");
        let alias = other.join("..").join("project.tcraft");

        assert!(!original.exists());
        assert!(same_archive(&original, &alias));
        assert!(!same_archive(&original, &directory.path().join("copy.tcraft")));
    }

    #[cfg(unix)]
    #[test]
    fn a_cyclic_active_archive_link_does_not_match_a_distinct_copy() {
        let directory = tempfile::tempdir().unwrap();
        let active = directory.path().join("active.tcraft");
        let second = directory.path().join("second.tcraft");
        std::os::unix::fs::symlink("second.tcraft", &active).unwrap();
        std::os::unix::fs::symlink("active.tcraft", &second).unwrap();

        assert!(same_archive(&active, &active));
        assert!(!same_archive(&active, &directory.path().join("copy.tcraft")));
    }

    #[test]
    fn save_copy_rechecks_file_identity_after_an_earlier_save() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("project.tcraft");
        let alias = directory.path().join("copy.tcraft");

        let mut session = Session::new_project("Earlier save", texturecraft_geom::primitives::sphere(1.0, 16, 8), "builtin:sphere", None, 128).unwrap();
        session.path = Some(original.to_str().unwrap().to_owned());
        let earlier_archive = session.project_file();
        crate::execute(&mut session, "project.rename", &serde_json::json!({"name": "Later copy"})).unwrap();
        let copy = session.save_copy_task(alias.to_str().unwrap());

        let mut earlier_save = RamReservation::for_save().unwrap();
        std::thread::scope(|scope| {
            let (entering_reservation, entered_reservation) = std::sync::mpsc::channel();
            let copy_worker = scope.spawn(move || {
                copy.run_with_reservation(None, || {
                    entering_reservation.send(()).unwrap();
                    RamReservation::for_save().map_err(fe)
                })
            });

            // Give the copy a new filesystem alias before it can acquire the save reservation
            entered_reservation.recv().unwrap();
            let published = earlier_save.save(&original, &earlier_archive);
            let linked = std::fs::hard_link(&original, &alias);
            let earlier_bytes = std::fs::read(&original);
            drop(earlier_save);

            published.unwrap();
            linked.unwrap();
            let error = copy_worker.join().unwrap().err().expect("the copy must reject the archive created by the earlier save");
            assert!(error.to_string().contains("Choose a different file"), "{error}");
            let earlier_bytes = earlier_bytes.unwrap();
            assert_eq!(std::fs::read(&original).unwrap(), earlier_bytes);
            assert_eq!(std::fs::read(&alias).unwrap(), earlier_bytes);
        });
    }
}
