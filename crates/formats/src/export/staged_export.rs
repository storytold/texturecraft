use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use super::{ExportedFile, check_export_file_name, claim_path, create_export_folders};
use crate::content_print::ContentPrint;
use crate::{BATCH_LOCK, BatchRoot, FormatError, Result, StagedFile, create_temp_with_mode, export_name_collision, publish_staged};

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
        claim_path(&mut self.files, &mut self.folders, &file.name)?;

        let target = PathBuf::from(&file.name);
        let root = BatchRoot::Dir(&self.root);
        if root.is_dir(&target) {
            return Err(FormatError::Io(std::io::Error::other(format!("{} is a directory", target.display()))));
        }

        self.reserved.insert(target.clone());
        let (temporary_path, mut handle) = create_temp_with_mode(root, &target, &self.reserved, None)?;
        self.reserved.insert(temporary_path.clone());
        let write_result = handle.write_and_sync(&file.bytes);
        drop(handle);
        if let Err(error) = write_result {
            let _ = root.remove_file(&temporary_path);
            return Err(error.into());
        }

        self.staged.push((temporary_path, target, ContentPrint::of(&file.bytes)));

        Ok(())
    }

    /// Move every staged file to its name, creating the folders; returns the paths in staging order
    pub fn publish(self) -> Result<Vec<PathBuf>> {
        self.publish_with_overwrite(true)
    }

    pub(super) fn publish_with_overwrite(self, overwrite: bool) -> Result<Vec<PathBuf>> {
        self.publish_with_overwrite_and_hook(overwrite, |_, _| Ok(()))
    }

    fn publish_with_overwrite_and_hook(mut self, overwrite: bool, before_rename: impl FnMut(usize, &Path) -> std::io::Result<()>) -> Result<Vec<PathBuf>> {
        // An error here drops `self`, which removes the staged files
        for (_, target, _) in &self.staged {
            create_export_folders(&self.root, target)?;
        }

        let _guard = BATCH_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if !overwrite {
            for (_, target, _) in &self.staged {
                match self.root.symlink_metadata(target) {
                    Ok(_) => return Err(export_name_collision(&self.dir.join(target))),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error.into()),
                }
            }
        }

        let staged = std::mem::take(&mut self.staged);
        let targets: Vec<StagedFile<'_>> = staged.iter().map(|(temporary_path, target, print)| (temporary_path.clone(), target.as_path(), *print)).collect();
        let reserved = std::mem::take(&mut self.reserved);

        publish_staged(BatchRoot::Dir(&self.root), targets, reserved, overwrite, before_rename)?;

        Ok(staged.iter().map(|(_, target, _)| self.dir.join(target)).collect())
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
    use super::*;

    #[test]
    fn a_staged_export_checks_every_name_before_publishing_without_overwrite() {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str| ExportedFile { name: name.into(), bytes: b"new".to_vec(), width: 1, height: 1, warnings: Vec::new() };
        let mut export = StagedExport::new(folder.path()).unwrap();
        export.stage(&file("albedo.png")).unwrap();
        export.stage(&file("roughness.png")).unwrap();

        super::super::write_files(&[ExportedFile { bytes: b"existing".to_vec(), ..file("roughness.png") }], folder.path()).unwrap();
        assert!(export.publish_with_overwrite(false).is_err());
        assert_eq!(std::fs::read(folder.path().join("roughness.png")).unwrap(), b"existing");
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn an_export_without_overwrite_preserves_a_file_created_during_publication() {
        for include_first_channel in [false, true] {
            let folder = tempfile::tempdir().unwrap();
            let file = |name: &str| ExportedFile { name: name.into(), bytes: b"export".to_vec(), width: 1, height: 1, warnings: Vec::new() };
            let mut export = StagedExport::new(folder.path()).unwrap();
            if include_first_channel {
                export.stage(&file("albedo.png")).unwrap();
            }
            export.stage(&file("roughness.png")).unwrap();

            let result = export.publish_with_overwrite_and_hook(false, |_, target| {
                if target == Path::new("roughness.png") {
                    std::fs::write(folder.path().join(target), b"other writer")?;
                }
                Ok(())
            });

            assert!(matches!(result, Err(FormatError::Invalid(message)) if message.contains("roughness.png already exists")));
            assert_eq!(std::fs::read(folder.path().join("roughness.png")).unwrap(), b"other writer");
            assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
        }
    }
}
