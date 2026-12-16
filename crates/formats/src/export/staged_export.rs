use std::collections::{BTreeSet, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use super::{ExportedFile, check_export_file_name, claim_path, create_export_folders, is_direction_control, is_windows_device_name};
use crate::content_print::ContentPrint;
use crate::{BATCH_LOCK, BatchRoot, FormatError, Result, StagedFile, create_temp_with_mode, publish_staged};

/// An export written a file at a time. [`stage`](Self::stage) writes each file under a temporary
/// name as it is encoded, so the caller can drop its bytes; [`publish`](Self::publish) renames all
/// of them into place together, like [`crate::write_batch_atomic`]: a failure before that leaves
/// nothing behind, and a failed rename rolls the earlier ones back.
pub struct StagedExport {
    root: cap_std::fs::Dir,
    dir: PathBuf,
    /// The claimed names of the staged files and of their folders (`claim_path`)
    files: BTreeSet<String>,
    folders: BTreeSet<String>,
    /// Every name a temporary file or a backup must avoid
    reserved: HashSet<PathBuf>,
    /// Per staged file: its temporary path, its path inside `dir` and what it holds
    staged: Vec<(PathBuf, PathBuf, ContentPrint)>,
}

impl StagedExport {
    /// Stage into `dir`, which is created if missing
    pub fn new(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        Self::existing(dir)
    }

    /// Stage into a directory the caller selected, without creating it.
    pub fn existing(dir: &Path) -> Result<Self> {
        let root = cap_std::fs::Dir::open_ambient_dir(dir, cap_std::ambient_authority())?;

        Ok(Self::in_dir(root, dir))
    }

    /// Stage beneath an already authorized directory handle. `dir` labels the returned paths.
    pub fn in_dir(root: cap_std::fs::Dir, dir: &Path) -> Self {
        Self { root, dir: dir.to_path_buf(), files: BTreeSet::new(), folders: BTreeSet::new(), reserved: HashSet::new(), staged: Vec::new() }
    }

    /// Write `file` under a temporary name; its name must be a file name or a relative path that
    /// no other staged file uses as a folder (or the other way round)
    pub fn stage(&mut self, file: &ExportedFile) -> Result<()> {
        check_export_file_name(&file.name)?;
        self.stage_bytes(&file.name, &file.bytes)
    }

    /// Stage a user's chosen file name in this directory, with no folder components.
    pub fn stage_file(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        let invalid_windows_name =
            cfg!(windows) && (name.contains(['<', '>', ':', '"', '|', '?', '*']) || name.ends_with(['.', ' ']) || is_windows_device_name(name));
        if invalid_windows_name
            || name.chars().any(|c| c.is_control() || is_direction_control(c))
            || Path::new(name).file_name().and_then(|name| name.to_str()) != Some(name)
        {
            return Err(FormatError::Invalid(format!("\"{name}\" is not a file name")));
        }

        self.check_individual_target(Path::new(name))?;
        self.stage_bytes(name, bytes)
    }

    fn check_individual_target(&self, target: &Path) -> io::Result<()> {
        let metadata = match self.root.symlink_metadata(target) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };

        // A link whose target cannot be checked within the export directory is not replaceable
        let metadata = if metadata.file_type().is_symlink() { self.root.metadata(target)? } else { metadata };
        if metadata.is_dir() {
            return Err(io::Error::other(format!("{} is a directory", target.display())));
        }

        Ok(())
    }

    fn stage_bytes(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        claim_path(&mut self.files, &mut self.folders, name)?;
        let target = PathBuf::from(name);
        let root = BatchRoot::Dir(&self.root);
        if root.is_dir(&target) {
            return Err(FormatError::Io(std::io::Error::other(format!("{} is a directory", target.display()))));
        }

        self.reserved.insert(target.clone());
        let (temporary_path, mut handle) = create_temp_with_mode(root, &target, &self.reserved, None)?;
        self.reserved.insert(temporary_path.clone());
        let write_result = handle.write_and_sync(bytes);
        drop(handle);
        if let Err(error) = write_result {
            let _ = root.remove_file(&temporary_path);
            return Err(error.into());
        }

        self.staged.push((temporary_path, target, ContentPrint::of(bytes)));

        Ok(())
    }

    /// Move every staged file to its name, creating the folders; returns the paths in staging order
    pub fn publish(mut self) -> Result<Vec<PathBuf>> {
        self.create_target_folders()?;

        let staged = std::mem::take(&mut self.staged);
        let targets: Vec<StagedFile<'_>> = staged.iter().map(|(temporary_path, target, print)| (temporary_path.clone(), target.as_path(), *print)).collect();
        let reserved = std::mem::take(&mut self.reserved);

        let _guard = BATCH_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        publish_staged(BatchRoot::Dir(&self.root), targets, reserved, |_, _| Ok(()))?;

        Ok(staged.iter().map(|(_, target, _)| self.dir.join(target)).collect())
    }

    /// Replace each destination in staging order, reporting earlier publications if a later one fails
    pub fn publish_individually(mut self) -> Result<Vec<PathBuf>> {
        self.create_target_folders()?;
        let root = BatchRoot::Dir(&self.root);
        let _guard = BATCH_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut published = Vec::with_capacity(self.staged.len());
        for index in 0..self.staged.len() {
            let (temporary_path, target, _) = &self.staged[index];
            let file = self.dir.join(target);
            if let Err(error) = self.check_individual_target(target).and_then(|()| root.rename(temporary_path, target)) {
                // Drop cleans up only the files this batch still has staged
                drop(self.staged.drain(..index));
                let mut message = format!("cannot write {}: {error}", file.display());
                if !published.is_empty() {
                    message.push_str(&format!(". Already published: {published:?}"));
                }
                return Err(std::io::Error::new(error.kind(), message).into());
            }
            published.push(file);
        }
        self.staged.clear();
        Ok(published)
    }

    fn create_target_folders(&self) -> Result<()> {
        for (_, target, _) in &self.staged {
            create_export_folders(&self.root, target)?;
        }
        Ok(())
    }
}

impl Drop for StagedExport {
    fn drop(&mut self) {
        let root = BatchRoot::Dir(&self.root);
        for (temporary_path, _, _) in &self.staged {
            let _ = root.remove_file(temporary_path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StagedExport;

    #[test]
    fn a_user_named_file_stays_at_the_selected_directory_level() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("nested");
        std::fs::create_dir(&nested).unwrap();
        let mut export = StagedExport::existing(dir.path()).unwrap();

        for invalid in ["nested/mask.tif", "hidden\nname.tif", ".", ".."] {
            assert!(export.stage_file(invalid, b"rejected").is_err(), "{invalid:?}");
        }
        #[cfg(windows)]
        for invalid in ["NUL.tif", "CONOUT$.tif", "mask:stream.tif", "nested\\mask.tif"] {
            assert!(export.stage_file(invalid, b"rejected").is_err(), "{invalid:?}");
        }
        export.stage_file("chosen mask.tif", b"chosen").unwrap();

        assert_eq!(export.publish().unwrap(), [dir.path().join("chosen mask.tif")]);
        assert_eq!(std::fs::read(dir.path().join("chosen mask.tif")).unwrap(), b"chosen");
        assert_eq!(std::fs::read_dir(&nested).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn a_user_named_export_preserves_links_to_directories_it_cannot_replace() {
        let sandbox = tempfile::tempdir().unwrap();
        let export_dir = sandbox.path().join("output");
        let outside = sandbox.path().join("outside");
        std::fs::create_dir(&export_dir).unwrap();
        std::fs::create_dir(&outside).unwrap();

        let target = export_dir.join("mask.png");
        std::os::unix::fs::symlink(&outside, &target).unwrap();
        let mut export = StagedExport::existing(&export_dir).unwrap();

        assert!(export.stage_file("mask.png", b"new mask").is_err());
        assert_eq!(std::fs::read_link(target).unwrap(), outside);
        assert_eq!(std::fs::read_dir(export_dir).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn individual_publication_rechecks_links_created_after_staging() {
        for names in [&["mask.png"][..], &["first.png", "mask.png", "last.png"][..]] {
            let sandbox = tempfile::tempdir().unwrap();
            let dir = sandbox.path().join("output");
            let outside = sandbox.path().join("outside");
            std::fs::create_dir(&dir).unwrap();
            std::fs::create_dir(&outside).unwrap();
            let target = dir.join("mask.png");
            let first = dir.join("first.png");
            let mut export = StagedExport::existing(&dir).unwrap();
            for name in names {
                export.stage_file(name, b"new mask").unwrap();
            }
            std::os::unix::fs::symlink(&outside, &target).unwrap();

            let error = export.publish_individually().unwrap_err().to_string();
            assert_eq!(std::fs::read_link(&target).unwrap(), outside);
            assert!(error.contains(&format!("cannot write {}", target.display())), "{error}");
            if names.len() > 1 {
                let (_, published) = error.split_once(". Already published: ").unwrap();
                assert_eq!(published, format!("{:?}", [&first]));
                assert_eq!(std::fs::read(first).unwrap(), b"new mask");
            } else {
                assert!(!error.contains("Already published"), "{error}");
            }
            assert_eq!(std::fs::read_dir(dir).unwrap().count(), if names.len() > 1 { 2 } else { 1 });
        }
    }

    #[test]
    fn individual_publication_reports_written_tiles_and_cleans_up_after_a_late_failure() {
        let dir = tempfile::tempdir().unwrap();
        let names = ["mask.1001.png", "mask.1002.png", "mask.1003.png"];
        let [first, blocked, pending] = names.map(|name| dir.path().join(name));
        std::fs::write(&first, b"old first tile").unwrap();
        std::fs::write(&pending, b"old third tile").unwrap();

        let mut export = StagedExport::existing(dir.path()).unwrap();
        for name in names {
            export.stage_file(name, b"new tile").unwrap();
        }
        std::fs::create_dir(&blocked).unwrap();
        let error = export.publish_individually().unwrap_err().to_string();

        let (failure, published) = error.split_once(". Already published: ").unwrap();
        assert!(failure.contains(&format!("cannot write {}", blocked.display())), "{error}");
        assert_eq!(published, format!("{:?}", [&first]));
        assert_eq!(std::fs::read(&first).unwrap(), b"new tile");
        assert!(blocked.is_dir());
        assert_eq!(std::fs::read(&pending).unwrap(), b"old third tile");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 3, "no staging or backup files remain");
    }
}
