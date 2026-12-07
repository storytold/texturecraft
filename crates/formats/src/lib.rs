//! # texturecraft-formats
//!
//! Everything TextureCraft reads from or writes to disk:
//!
//! - [`mesh_import`]: glTF/GLB, FBX (6.x and 7.x, binary and ASCII), COLLADA, USD (usda, usdc,
//!   usdz), Alembic (Ogawa), OBJ, PLY and STL into a
//!   [`texturecraft_geom::Mesh`] (world space in meters, Y up, glTF UV convention, one submesh
//!   per material), with an automatic unwrap ([`texturecraft_geom::unwrap::auto_unwrap`]) when
//!   the file has no UVs and a [`MeshReport`].
//! - [`mesh_export`]: the working mesh as OBJ, as GLB with its textures embedded, or as USD
//!   (usda / usdc with textures alongside, usdz with them packaged).
//! - [`export`]: texture export from a texture set's composite through [`ExportPreset`]s (file
//!   name templates, channel packing, virtual maps such as the final normal, padding, resizing)
//!   to PNG, JPEG, TGA, TIFF, BMP, WebP, EXR and HDR bytes.
//! - [`materialx`]: a MaterialX (`.mtlx`) OpenPBR document for an exported texture set.
//! - [`mcmat`]: MaterialCraft portable materials (`.mcmat`) and mesh maps as 16-bit PNGs for
//!   MaterialCraft graph inputs.
//! - [`presets`]: the built-in export presets and JSON (de)serialization of user presets.
//! - [`project_file`]: the `.tcraft` project zip (project JSON, sparse lossless pixel tiles,
//!   baked maps, the original mesh and a thumbnail).
//! - `fonts`: the installed fonts' families and styles (native only), for text alphas.
//!
//! Every reader takes untrusted bytes and returns an error, never panics. Byte-based functions
//! work everywhere (including the web build); path-based ones are native only.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

#[cfg(not(target_arch = "wasm32"))]
mod content_print;
pub mod export;
pub mod file_work;
#[cfg(not(target_arch = "wasm32"))]
pub mod fonts;
pub mod icc;
pub mod image_res;
pub mod materialx;
pub mod materialx_read;
pub mod mcmat;
pub mod mesh_export;
pub mod mesh_import;
#[path = "pbr_map/mod.rs"]
pub mod pbr_maps;
pub mod presets;
pub mod project_file;
pub mod zip_read;

/// Common filesystem limit for one path component
const MAX_FILE_NAME_BYTES: usize = 255;

pub use export::{
    Dest, ExportInput, ExportOptions, ExportPreset, ExportedFile, FileFormat, MAX_PREVIEW_SIDE, MapOverride, MapPreview, MapSpec, Padding, PlannedFile,
    SourceRef, VirtualMap, list_outputs, render_maps, skip_repeated_names,
};
pub use image_res::{
    DecodedImage, coverage_png, decode_cooked_image, decode_image, decode_image_within, gray16_png, gray16_resource, image_dimensions, image_pixel_bytes,
    rgba16_resource,
};
pub use mesh_export::{
    GlbTextures, NamedFiles, UsdExport, UsdFormat, UsdTextureBinding, glb_bytes, glb_export_options, obj_bytes, obj_with_mtl, usd_bytes, usd_export_options,
    usd_layer_with_textures, usd_texture_bindings,
};
pub use mesh_import::{
    HighPolyMesh, ImportedMesh, MeshFile, MeshReference, MeshReport, import_high_poly_bytes, import_mesh_bytes, mesh_report, self_contained_mesh,
    self_contained_mesh_bounded, self_contained_mesh_confined,
};
#[cfg(not(target_arch = "wasm32"))]
pub use presets::load_preset;
pub use presets::{DEFAULT_PRESET, NEW_BUILTIN_PRESET_NAMES, builtin_preset, builtin_preset_catalog, builtin_presets, preset_from_json, preset_to_json};
pub use project_file::{
    BakePaintData, DEFAULT_PROJECT_OPEN_LIMIT_GIB, MAX_RESOURCE_NAME_LEN, ProjectFile, RamReservation, StrokeReplayData, load_project_bytes,
    project_open_limit_gib, sanitize_resource_name, save_project_bytes, set_project_open_limit_gib,
};

#[cfg(not(target_arch = "wasm32"))]
pub use export::write_files;
#[cfg(not(target_arch = "wasm32"))]
pub use mesh_import::{import_mesh, read_mesh_file, read_mesh_reference, read_mesh_reference_within};
#[cfg(not(target_arch = "wasm32"))]
pub use project_file::{
    DEFAULT_RAM_PERCENT, DEFAULT_RESERVED_CORES, available_save_resources, configured_ram_budget, load_project, save_project, save_ram_budget,
    set_save_resources,
};

#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("malformed {kind}: {msg}")]
    Malformed { kind: &'static str, msg: String },
    #[error("too large: {0}")]
    TooLarge(String),
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("this file was saved by a newer TextureCraft (format {found}; this version reads up to {supported})")]
    NewerVersion { found: u32, supported: u32 },
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Geom(#[from] texturecraft_geom::GeomError),
    #[error(transparent)]
    Core(#[from] texturecraft_core::CoreError),
}

pub type Result<T> = std::result::Result<T, FormatError>;

#[cfg(not(target_arch = "wasm32"))]
use content_print::ContentPrint;

pub(crate) fn malformed(kind: &'static str, msg: impl std::fmt::Display) -> FormatError {
    FormatError::Malformed { kind, msg: msg.to_string() }
}

/// Last-resort guard around third-party parsers: a panic inside them becomes an error.
pub(crate) fn guard<T>(kind: &'static str, f: impl FnOnce() -> Result<T>) -> Result<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(malformed(kind, "the parser failed on this file")))
}

/// Largest image edge accepted or produced anywhere in this crate.
pub const MAX_IMAGE_SIZE: u32 = 16_384;

/// Read a whole file, refusing files over `cap` bytes. The size check and the read use one open
/// handle, and a file that changes length while it is read is an error ([`read_whole`]).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn read_capped(path: &std::path::Path, cap: u64) -> Result<Vec<u8>> {
    // Checked before opening too: opening a FIFO would wait for a writer
    if !std::fs::metadata(path)?.is_file() {
        return Err(FormatError::Invalid(format!("{} is not a regular file", path.display())));
    }

    let file = std::fs::File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(FormatError::Invalid(format!("{} is not a regular file", path.display())));
    }

    if meta.len() > cap {
        return Err(FormatError::TooLarge(format!("{} is {} bytes (limit {cap})", path.display(), meta.len())));
    }

    read_whole(file, meta.len(), path)
}

/// Read exactly the `len` bytes a file had when it was opened (`len` from its metadata). A file
/// that is still being written grows or shrinks while it is read: rather than return part of it,
/// this is an error that says so.
pub fn read_whole(file: impl std::io::Read, len: u64, path: &std::path::Path) -> Result<Vec<u8>> {
    use std::io::Read as _;

    let changed = || FormatError::Invalid(format!("{} changed while it was read: try again once it is saved", path.display()));
    let capacity = usize::try_from(len).map_err(|_| FormatError::TooLarge(format!("{} is {len} bytes, more than this system can address", path.display())))?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(capacity).map_err(|error| FormatError::TooLarge(format!("{}: {error}", path.display())))?;
    let mut file = file.take(len.saturating_add(1));
    file.read_to_end(&mut bytes)?;
    if bytes.len() as u64 != len {
        return Err(changed());
    }

    Ok(bytes)
}

/// Create a new temporary file beside `path`, refusing to reuse an existing (possibly symlinked) name.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn create_temp(path: &std::path::Path) -> Result<(std::path::PathBuf, std::fs::File)> {
    let (tmp, file) = create_temp_with_mode(BatchRoot::Ambient, path, &std::collections::HashSet::new(), None)?;
    match file {
        BatchFile::Std(file) => Ok((tmp, file)),
        BatchFile::Cap(_) => Err(FormatError::Io(std::io::Error::other("unexpected capability handle"))),
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy)]
enum BatchRoot<'a> {
    Ambient,
    Dir(&'a cap_std::fs::Dir),
}

#[cfg(not(target_arch = "wasm32"))]
enum BatchFile {
    Std(std::fs::File),
    Cap(cap_std::fs::File),
}

#[cfg(not(target_arch = "wasm32"))]
impl BatchFile {
    fn write_and_sync(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        match self {
            Self::Std(file) => file.write_all(bytes).and_then(|()| file.sync_all()),
            Self::Cap(file) => file.write_all(bytes).and_then(|()| file.sync_all()),
        }
    }

    /// Stream all of `source` into this file and sync it
    fn copy_and_sync(&mut self, source: &mut Self) -> std::io::Result<()> {
        let source: &mut dyn std::io::Read = match source {
            Self::Std(file) => file,
            Self::Cap(file) => file,
        };
        match self {
            Self::Std(file) => std::io::copy(source, file).and_then(|_| file.sync_all()),
            Self::Cap(file) => std::io::copy(source, file).and_then(|_| file.sync_all()),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl BatchRoot<'_> {
    fn is_dir(self, path: &std::path::Path) -> bool {
        match self {
            Self::Ambient => path.is_dir(),
            Self::Dir(dir) => dir.is_dir(path),
        }
    }

    fn open_create_new(self, path: &std::path::Path, #[cfg_attr(not(unix), allow(unused_variables))] unix_mode: Option<u32>) -> std::io::Result<BatchFile> {
        match self {
            Self::Ambient => {
                let mut options = std::fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                if let Some(mode) = unix_mode {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(mode);
                }
                options.open(path).map(BatchFile::Std)
            }
            Self::Dir(dir) => {
                let mut options = cap_std::fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                if let Some(mode) = unix_mode {
                    use cap_std::fs::OpenOptionsExt;
                    options.mode(mode);
                }
                dir.open_with(path, &options).map(BatchFile::Cap)
            }
        }
    }

    fn remove_file(self, path: &std::path::Path) -> std::io::Result<()> {
        match self {
            Self::Ambient => std::fs::remove_file(path),
            Self::Dir(dir) => dir.remove_file(path),
        }
    }

    fn rename(self, from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
        match self {
            Self::Ambient => std::fs::rename(from, to),
            Self::Dir(dir) => dir.rename(from, dir, to),
        }
    }

    fn publish_new(self, from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
        self.publish_new_with(
            from,
            to,
            |root, from, to| match root {
                Self::Ambient => std::fs::hard_link(from, to),
                Self::Dir(dir) => dir.hard_link(from, dir, to),
            },
            Self::rename_noreplace,
        )
    }

    /// Publish `from` under the new name `to` without ever replacing an existing file.
    ///
    /// The first two steps publish the already complete file, so no reader sees it partly written:
    /// 1. a hard link, which only adds a name;
    /// 2. a rename that refuses an existing name, for file systems without hard links (FAT32, exFAT)
    ///    on Linux, Android and Apple systems;
    /// 3. a copy into an exclusively created name, the last resort where neither exists.
    fn publish_new_with(
        self,
        from: &std::path::Path,
        to: &std::path::Path,
        link: impl FnOnce(Self, &std::path::Path, &std::path::Path) -> std::io::Result<()>,
        rename: impl FnOnce(Self, &std::path::Path, &std::path::Path) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let published = match link(self, from, to) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Err(error),
            Err(_) => match rename(self, from, to) {
                Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => self.copy_new(from, to),
                other => other,
            },
        };
        published?;

        let _ = self.remove_file(from);
        Ok(())
    }

    /// Rename `from` to the new name `to` in one step that fails with `AlreadyExists` instead of replacing a file
    /// (`renameat2` with `RENAME_NOREPLACE` on Linux and Android, `renameatx_np` with `RENAME_EXCL` on Apple systems).
    ///
    /// A directory handle only stays the limit of what can be touched if the final names are opened through it:
    /// the parent folders are opened with the handle, and only their file names go to the system call.
    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    fn rename_noreplace(self, from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
        use rustix::fs::{CWD, RenameFlags, renameat_with};

        let parent_and_name = |dir: &cap_std::fs::Dir, path: &std::path::Path| -> std::io::Result<(cap_std::fs::Dir, std::ffi::OsString)> {
            let name = path.file_name().ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
            let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
            Ok((dir.open_dir(parent)?, name.to_os_string()))
        };

        match self {
            Self::Ambient => renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE).map_err(std::io::Error::from),
            Self::Dir(dir) => {
                let (from_dir, from_name) = parent_and_name(dir, from)?;
                let (to_dir, to_name) = parent_and_name(dir, to)?;
                renameat_with(&from_dir, from_name, &to_dir, to_name, RenameFlags::NOREPLACE).map_err(std::io::Error::from)
            }
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple")))]
    fn rename_noreplace(self, _from: &std::path::Path, _to: &std::path::Path) -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }

    /// Copy `from` into the new file `to`; an existing `to` is kept and reported as `AlreadyExists`.
    ///
    /// Unlike the hard link and the no-replace rename, this publication is not atomic: `to` exists from the
    /// exclusive create on, so another reader can see it partly written until the copy finishes, and a failed
    /// copy removes it again. It only runs where neither of those works (for example FAT32 or exFAT on Windows).
    fn copy_new(self, from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
        let mut source = match self {
            Self::Ambient => std::fs::File::open(from).map(BatchFile::Std),
            Self::Dir(dir) => dir.open(from).map(BatchFile::Cap),
        }?;

        let mut file = self.open_create_new(to, None)?;
        if let Err(error) = file.copy_and_sync(&mut source) {
            drop(file);
            let _ = self.remove_file(to);
            return Err(error);
        }

        Ok(())
    }

    #[cfg(unix)]
    fn restore_symlink(self, link_target: &std::path::Path, target_path: &std::path::Path) -> std::io::Result<()> {
        match self {
            Self::Ambient => std::fs::remove_file(target_path).and_then(|()| std::os::unix::fs::symlink(link_target, target_path)),
            Self::Dir(dir) => dir.remove_file(target_path).and_then(|()| dir.symlink_contents(link_target, target_path)),
        }
    }

    fn target_matches(self, target_path: &std::path::Path, expected: ContentPrint) -> bool {
        match self {
            Self::Ambient => {
                let Ok(meta) = std::fs::symlink_metadata(target_path) else { return false };
                if !meta.file_type().is_file() {
                    return false;
                }

                let Ok(file) = std::fs::File::open(target_path) else { return false };
                let Ok(handle_meta) = file.metadata() else { return false };
                handle_meta.file_type().is_file() && expected.matches(file)
            }
            Self::Dir(dir) => {
                let Ok(meta) = dir.symlink_metadata(target_path) else { return false };
                if !meta.file_type().is_file() {
                    return false;
                }

                let Ok(file) = dir.open(target_path) else { return false };
                let Ok(handle_meta) = file.metadata() else { return false };
                handle_meta.file_type().is_file() && expected.matches(file)
            }
        }
    }

    fn prepare_backup(
        self,
        target_path: &std::path::Path,
        reserved: &mut std::collections::HashSet<std::path::PathBuf>,
    ) -> std::io::Result<Option<RollbackBackup>> {
        match self {
            Self::Ambient => match std::fs::symlink_metadata(target_path) {
                Ok(meta) => {
                    #[cfg(unix)]
                    if meta.file_type().is_symlink() {
                        return std::fs::read_link(target_path).map(|t| Some(RollbackBackup::Symlink(t)));
                    }
                    if !meta.file_type().is_file() {
                        return Err(std::io::Error::other(format!("{} is not a regular file", target_path.display())));
                    }
                    let (backup_path, backup_file) =
                        create_temp_with_mode(self, target_path, reserved, Some(0o600)).map_err(|e| std::io::Error::other(e.to_string()))?;
                    reserved.insert(backup_path.clone());
                    let copy_result = (|| -> std::io::Result<()> {
                        let mut src = std::fs::File::open(target_path)?;
                        let BatchFile::Std(mut dst) = backup_file else {
                            return Err(std::io::Error::other("unexpected capability handle"));
                        };
                        std::io::copy(&mut src, &mut dst)?;
                        dst.set_permissions(meta.permissions())?;
                        dst.sync_all()?;
                        Ok(())
                    })();
                    if let Err(error) = copy_result {
                        let _ = std::fs::remove_file(&backup_path);
                        return Err(error);
                    }
                    Ok(Some(RollbackBackup::File(backup_path)))
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(error),
            },
            Self::Dir(dir) => match dir.symlink_metadata(target_path) {
                Ok(meta) => {
                    #[cfg(unix)]
                    if meta.file_type().is_symlink() {
                        return dir.read_link_contents(target_path).map(|t| Some(RollbackBackup::Symlink(t)));
                    }
                    if !meta.file_type().is_file() {
                        return Err(std::io::Error::other(format!("{} is not a regular file", target_path.display())));
                    }
                    let (backup_path, backup_file) =
                        create_temp_with_mode(self, target_path, reserved, Some(0o600)).map_err(|e| std::io::Error::other(e.to_string()))?;
                    reserved.insert(backup_path.clone());
                    let copy_result = (|| -> std::io::Result<()> {
                        let mut src = dir.open(target_path)?;
                        let BatchFile::Cap(mut dst) = backup_file else {
                            return Err(std::io::Error::other("unexpected std file handle"));
                        };
                        std::io::copy(&mut src, &mut dst)?;
                        dst.set_permissions(meta.permissions())?;
                        dst.sync_all()?;
                        Ok(())
                    })();
                    if let Err(error) = copy_result {
                        let _ = dir.remove_file(&backup_path);
                        return Err(error);
                    }
                    Ok(Some(RollbackBackup::File(backup_path)))
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(error),
            },
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn create_temp_with_mode(
    root: BatchRoot<'_>,
    path: &std::path::Path,
    excluded: &std::collections::HashSet<std::path::PathBuf>,
    unix_mode: Option<u32>,
) -> Result<(std::path::PathBuf, BatchFile)> {
    // Bound retries when stale files, batch targets, or concurrent writers occupy candidate names
    const MAX_TEMP_ATTEMPTS: u32 = 256;
    const MAX_PID_DIGITS: usize = u32::MAX.ilog10() as usize + 1;
    const MAX_ATTEMPT_DIGITS: usize = (MAX_TEMP_ATTEMPTS - 1).ilog10() as usize + 1;
    const TEMP_NAME_OVERHEAD_BYTES: usize = "....tmp".len() + MAX_PID_DIGITS + MAX_ATTEMPT_DIGITS;

    let short_name = || {
        // Give each staged file and backup its own retry range
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        format!("export-{id}")
    };

    let (parent, name) = match root {
        BatchRoot::Ambient => {
            let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
            let target = path.file_name().and_then(|name| name.to_str()).unwrap_or("out");

            // Leave room for the process id, retry number and separators
            let name = if target.len() > MAX_FILE_NAME_BYTES - TEMP_NAME_OVERHEAD_BYTES { short_name() } else { target.to_owned() };
            (parent.to_path_buf(), name)
        }
        // Stage in the output root so a replaced subfolder cannot hide a staged file
        BatchRoot::Dir(_) => (std::path::PathBuf::from("."), short_name()),
    };

    let process_id = std::process::id();
    for attempt in 0..MAX_TEMP_ATTEMPTS {
        let temporary_path = parent.join(format!(".{name}.{process_id}.{attempt}.tmp"));
        if excluded.contains(&temporary_path) {
            continue;
        }

        match root.open_create_new(&temporary_path, unix_mode) {
            Ok(file) => return Ok((temporary_path, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    }

    Err(FormatError::Io(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "could not create a temporary file")))
}

/// Write `bytes` to `path` atomically: a new temporary file first, then rename over the target.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    write_batch_atomic([(path, bytes)])
}

/// Write every `(path, bytes)` pair by staging and syncing all temporary files first (excluding
/// all batch targets), then renaming them into place one at a time. Concurrent readers can briefly
/// observe a mixed generation during the rename loop. Single-file batches rename directly without
/// creating a backup. For multi-file batches, if a later rename fails, earlier publications are
/// rolled back (restoring backups for overwritten targets and removing newly created targets), or
/// an explicit error is returned naming any incomplete rollback paths.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_batch_atomic<'a>(entries: impl IntoIterator<Item = (&'a std::path::Path, &'a [u8])>) -> Result<()> {
    write_batch_atomic_with_hook(entries, |_, _| Ok(()))
}

/// [`write_batch_atomic`] confined to `root` so nested targets and temporary files cannot follow
/// symlink escapes out of the output directory (tests; exports stage through `StagedExport`).
#[cfg(all(test, unix))]
pub(crate) fn write_batch_atomic_in_dir<'a>(root: &cap_std::fs::Dir, entries: impl IntoIterator<Item = (&'a std::path::Path, &'a [u8])>) -> Result<()> {
    write_batch_atomic_with_root(BatchRoot::Dir(root), entries, |_, _| Ok(()))
}

#[cfg(not(target_arch = "wasm32"))]
enum RollbackBackup {
    File(std::path::PathBuf),
    #[cfg(unix)]
    Symlink(std::path::PathBuf),
}

#[cfg(not(target_arch = "wasm32"))]
fn write_batch_atomic_with_hook<'a>(
    entries: impl IntoIterator<Item = (&'a std::path::Path, &'a [u8])>,
    before_rename: impl FnMut(usize, &std::path::Path) -> std::io::Result<()>,
) -> Result<()> {
    write_batch_atomic_with_root(BatchRoot::Ambient, entries, before_rename)
}

#[cfg(all(test, unix))]
pub(crate) fn write_batch_atomic_in_dir_with_hook<'a>(
    root: &cap_std::fs::Dir,
    entries: impl IntoIterator<Item = (&'a std::path::Path, &'a [u8])>,
    before_rename: impl FnMut(usize, &std::path::Path) -> std::io::Result<()>,
) -> Result<()> {
    write_batch_atomic_with_root(BatchRoot::Dir(root), entries, before_rename)
}

/// Serialize in-process batch publications so concurrent tasks cannot interleave backups/rollbacks.
#[cfg(not(target_arch = "wasm32"))]
static BATCH_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A file staged under a temporary name: the temporary path, the target it replaces and what the target must hold once published
#[cfg(not(target_arch = "wasm32"))]
type StagedFile<'a> = (std::path::PathBuf, &'a std::path::Path, ContentPrint);

#[cfg(not(target_arch = "wasm32"))]
fn remove_staged(root: BatchRoot<'_>, staged: &[StagedFile<'_>]) {
    for (temp_path, _, _) in staged {
        let _ = root.remove_file(temp_path);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write_batch_atomic_with_root<'a>(
    root: BatchRoot<'_>,
    entries: impl IntoIterator<Item = (&'a std::path::Path, &'a [u8])>,
    before_rename: impl FnMut(usize, &std::path::Path) -> std::io::Result<()>,
) -> Result<()> {
    let _guard = BATCH_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    let entries: Vec<(&std::path::Path, &[u8])> = entries.into_iter().collect();
    if entries.is_empty() {
        return Ok(());
    }

    let mut reserved: std::collections::HashSet<std::path::PathBuf> = entries.iter().map(|(path, _)| path.to_path_buf()).collect();
    let mut staged: Vec<StagedFile<'_>> = Vec::with_capacity(entries.len());

    for (path, bytes) in entries {
        if root.is_dir(path) {
            remove_staged(root, &staged);
            return Err(FormatError::Io(std::io::Error::other(format!("{} is a directory", path.display()))));
        }

        let (temporary_path, mut file) = match create_temp_with_mode(root, path, &reserved, None) {
            Ok(pair) => pair,
            Err(error) => {
                remove_staged(root, &staged);
                return Err(error);
            }
        };
        reserved.insert(temporary_path.clone());
        let write_result = file.write_and_sync(bytes);
        drop(file);
        if let Err(error) = write_result {
            let _ = root.remove_file(&temporary_path);
            remove_staged(root, &staged);
            return Err(error.into());
        }

        staged.push((temporary_path, path, ContentPrint::of(bytes)));
    }

    publish_staged(root, staged, reserved, true, before_rename)
}

/// Publish the staged files one at a time, rolling earlier publications back when a later one
/// fails. The caller holds [`BATCH_LOCK`]. `reserved` holds every name a backup must avoid.
#[cfg(not(target_arch = "wasm32"))]
fn publish_staged(
    root: BatchRoot<'_>,
    staged: Vec<StagedFile<'_>>,
    mut reserved: std::collections::HashSet<std::path::PathBuf>,
    overwrite: bool,
    mut before_rename: impl FnMut(usize, &std::path::Path) -> std::io::Result<()>,
) -> Result<()> {
    if staged.is_empty() {
        return Ok(());
    }

    let publish = |temporary: &std::path::Path, target: &std::path::Path| {
        if overwrite {
            root.rename(temporary, target).map_err(FormatError::from)
        } else {
            root.publish_new(temporary, target).map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    export_name_collision(target)
                } else {
                    FormatError::Io(std::io::Error::new(
                        error.kind(),
                        format!("Could not publish {} without replacing a file ({error}). Choose a different export folder.", target.display()),
                    ))
                }
            })
        }
    };

    // Single-file writes have no earlier publications to roll back
    if staged.len() == 1 {
        let (ref temporary_path, target_path, _) = staged[0];
        if let Err(error) = before_rename(0, target_path).map_err(FormatError::from).and_then(|()| publish(temporary_path, target_path)) {
            let _ = root.remove_file(temporary_path);
            return Err(error);
        }

        return Ok(());
    }

    let mut published: Vec<(&std::path::Path, ContentPrint, Option<RollbackBackup>)> = Vec::with_capacity(staged.len());
    let rollback = |published: &mut Vec<(&std::path::Path, ContentPrint, Option<RollbackBackup>)>,
                    remaining: &[(std::path::PathBuf, &std::path::Path, ContentPrint)],
                    cause: FormatError|
     -> FormatError {
        let mut incomplete = Vec::new();
        for (target_path, expected, backup) in published.drain(..).rev() {
            // Do not overwrite if an external writer modified the target after we published it
            if !root.target_matches(target_path, expected) {
                if let Some(RollbackBackup::File(backup_path)) = backup {
                    incomplete.push(format!("{} (modified by another writer; backup at {})", target_path.display(), backup_path.display()));
                } else {
                    incomplete.push(format!("{} (modified by another writer)", target_path.display()));
                }
                continue;
            }

            match backup {
                Some(RollbackBackup::File(backup_path)) => {
                    if let Err(err) = root.rename(&backup_path, target_path) {
                        incomplete.push(format!("{} (backup at {}): {err}", target_path.display(), backup_path.display()));
                    }
                }
                #[cfg(unix)]
                Some(RollbackBackup::Symlink(link_target)) => {
                    if let Err(err) = root.restore_symlink(&link_target, target_path) {
                        incomplete.push(format!("{} (symlink -> {}): {err}", target_path.display(), link_target.display()));
                    }
                }
                None => {
                    if let Err(err) = root.remove_file(target_path) {
                        incomplete.push(format!("{}: {err}", target_path.display()));
                    }
                }
            }
        }
        remove_staged(root, remaining);
        if incomplete.is_empty() {
            cause
        } else {
            let cause = match cause {
                FormatError::Io(error) => error.to_string(),
                other => other.to_string(),
            };
            FormatError::Io(std::io::Error::other(format!("{cause}; incomplete rollback: {}", incomplete.join("; "))))
        }
    };

    for index in 0..staged.len() {
        let target_path = staged[index].1;
        let expected = staged[index].2;
        if let Err(error) = before_rename(index, target_path) {
            return Err(rollback(&mut published, &staged[index..], error.into()));
        }

        let backup = if overwrite {
            match root.prepare_backup(target_path, &mut reserved) {
                Ok(backup) => backup,
                Err(error) => return Err(rollback(&mut published, &staged[index..], error.into())),
            }
        } else {
            None
        };

        if let Err(error) = publish(&staged[index].0, target_path) {
            if let Some(RollbackBackup::File(ref backup_path)) = backup {
                let _ = root.remove_file(backup_path);
            }
            return Err(rollback(&mut published, &staged[index..], error));
        }

        published.push((target_path, expected, backup));
    }

    for (_, _, backup) in published {
        if let Some(RollbackBackup::File(backup_path)) = backup {
            let _ = root.remove_file(&backup_path);
        }
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn export_name_collision(path: &std::path::Path) -> FormatError {
    FormatError::Invalid(format!("{} already exists. Choose a different export name.", path.display()))
}

#[cfg(test)]
mod batch_atomic_tests {
    use super::{write_batch_atomic, write_batch_atomic_with_hook};

    #[test]
    fn write_batch_atomic_publishes_nothing_on_failure() -> std::io::Result<()> {
        let directory = std::env::temp_dir().join(format!("tc-batch-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory)?;
        let existing = directory.join("existing.png");
        std::fs::write(&existing, b"old")?;
        let blocked = directory.join("blocked_dir");
        std::fs::create_dir_all(&blocked)?;

        let result = write_batch_atomic([(existing.as_path(), b"new".as_slice()), (blocked.as_path(), b"data".as_slice())]);
        assert!(result.is_err());
        assert_eq!(std::fs::read(&existing)?, b"old");
        assert!(std::fs::read_dir(&directory)?.all(|entry| !entry.unwrap().file_name().to_string_lossy().ends_with(".tmp")));

        let _ = std::fs::remove_dir_all(&directory);
        Ok(())
    }

    #[test]
    fn write_batch_atomic_avoids_colliding_with_later_batch_target() -> std::io::Result<()> {
        let directory = std::env::temp_dir().join(format!("tc-batch-reserve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory)?;
        let temp_named_target = directory.join(format!(".a.png.{}.0.tmp", std::process::id()));
        let main_target = directory.join("a.png");

        write_batch_atomic([(main_target.as_path(), b"main-bytes".as_slice()), (temp_named_target.as_path(), b"temp-named-bytes".as_slice())])
            .map_err(std::io::Error::other)?;

        assert_eq!(std::fs::read(&main_target)?, b"main-bytes");
        assert_eq!(std::fs::read(&temp_named_target)?, b"temp-named-bytes");

        let _ = std::fs::remove_dir_all(&directory);
        Ok(())
    }

    #[test]
    fn write_batch_atomic_rolls_back_earlier_publications_when_later_rename_fails() -> std::io::Result<()> {
        let directory = std::env::temp_dir().join(format!("tc-batch-rollback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory)?;
        let existing = directory.join("existing.png");
        std::fs::write(&existing, b"old")?;
        let fresh = directory.join("fresh.png");
        let late = directory.join("late.png");

        let result = write_batch_atomic_with_hook(
            [(existing.as_path(), b"new".as_slice()), (fresh.as_path(), b"fresh-bytes".as_slice()), (late.as_path(), b"late-bytes".as_slice())],
            |index, target| {
                if index == 2 {
                    std::fs::create_dir_all(target)?;
                }
                Ok(())
            },
        );

        assert!(result.is_err());
        assert_eq!(std::fs::read(&existing)?, b"old");
        assert!(!fresh.exists());
        assert!(std::fs::read_dir(&directory)?.all(|entry| !entry.unwrap().file_name().to_string_lossy().ends_with(".tmp")));

        let _ = std::fs::remove_dir_all(&directory);
        Ok(())
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod publish_new_tests {
    use super::BatchRoot;
    use std::path::{Path, PathBuf};

    /// A hard link that file systems like FAT32 and exFAT refuse
    fn no_hard_links(_: BatchRoot<'_>, _: &Path, _: &Path) -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
    }

    /// A rename that refuses to replace is missing too
    fn no_rename(_: BatchRoot<'_>, _: &Path, _: &Path) -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }

    /// The staged file, a free name and a taken name, as the root addresses them (`sub/` when `nested`)
    fn names(root: BatchRoot<'_>, folder: &Path, nested: bool) -> std::io::Result<[PathBuf; 3]> {
        let relative = |name: &str| if nested { Path::new("sub").join(name) } else { PathBuf::from(name) };
        if nested {
            std::fs::create_dir_all(folder.join("sub"))?;
        }
        let name = |name: &str| match root {
            BatchRoot::Ambient => folder.join(relative(name)),
            BatchRoot::Dir(_) => relative(name),
        };
        Ok([name("staged.tmp"), name("fresh.png"), name("taken.png")])
    }

    /// Runs `check` once for each way a folder is addressed: by path, by directory handle, and inside a subfolder
    fn each_root(check: impl Fn(BatchRoot<'_>, &Path, [PathBuf; 3]) -> std::io::Result<()>) -> std::io::Result<()> {
        let folder = tempfile::tempdir()?;
        let dir = cap_std::fs::Dir::open_ambient_dir(folder.path(), cap_std::ambient_authority())?;
        for (root, nested) in [(BatchRoot::Ambient, false), (BatchRoot::Dir(&dir), false), (BatchRoot::Dir(&dir), true)] {
            let names = names(root, folder.path(), nested)?;
            check(root, folder.path(), names)?;
        }
        Ok(())
    }

    fn on_disk(folder: &Path, root: BatchRoot<'_>, name: &Path) -> PathBuf {
        match root {
            BatchRoot::Ambient => name.to_path_buf(),
            BatchRoot::Dir(_) => folder.join(name),
        }
    }

    #[test]
    fn publishing_without_replacing_copies_the_file_when_neither_link_nor_rename_work() -> std::io::Result<()> {
        each_root(|root, folder, [staged, fresh, taken]| {
            let disk = |name: &Path| on_disk(folder, root, name);
            std::fs::remove_file(disk(&fresh)).ok();
            std::fs::write(disk(&staged), b"complete")?;
            std::fs::write(disk(&taken), b"other writer")?;

            root.publish_new_with(&staged, &fresh, no_hard_links, no_rename)?;
            assert_eq!(std::fs::read(disk(&fresh))?, b"complete");
            assert!(!disk(&staged).exists());

            std::fs::write(disk(&staged), b"complete")?;
            let error = root.publish_new_with(&staged, &taken, no_hard_links, no_rename).unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
            assert_eq!(std::fs::read(disk(&taken))?, b"other writer");
            Ok(())
        })
    }

    /// A name another writer took is reported as it is: the copy fallback does not start on an `AlreadyExists` rename
    #[test]
    fn a_rename_that_finds_the_name_taken_does_not_start_the_copy() -> std::io::Result<()> {
        each_root(|root, folder, [staged, fresh, _]| {
            let disk = |name: &Path| on_disk(folder, root, name);
            std::fs::remove_file(disk(&fresh)).ok();
            std::fs::write(disk(&staged), b"complete")?;

            let taken = |_: BatchRoot<'_>, _: &Path, _: &Path| Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists));
            let error = root.publish_new_with(&staged, &fresh, no_hard_links, taken).unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
            assert!(!disk(&fresh).exists(), "nothing was copied to the name");
            assert!(disk(&staged).exists());
            Ok(())
        })
    }

    /// Without hard links the complete staged file is renamed into place, not copied, so no reader sees it partly written
    #[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
    #[test]
    fn publishing_without_hard_links_renames_the_complete_file_and_keeps_a_taken_name() -> std::io::Result<()> {
        use std::os::unix::fs::MetadataExt;

        each_root(|root, folder, [staged, fresh, taken]| {
            let disk = |name: &Path| on_disk(folder, root, name);
            std::fs::remove_file(disk(&fresh)).ok();
            std::fs::write(disk(&staged), b"complete")?;
            std::fs::write(disk(&taken), b"other writer")?;
            let staged_inode = std::fs::metadata(disk(&staged))?.ino();

            root.publish_new_with(&staged, &fresh, no_hard_links, BatchRoot::rename_noreplace)?;
            assert_eq!(std::fs::read(disk(&fresh))?, b"complete");
            assert_eq!(std::fs::metadata(disk(&fresh))?.ino(), staged_inode, "the staged file itself was published");
            assert!(!disk(&staged).exists());

            std::fs::write(disk(&staged), b"complete")?;
            let error = root.publish_new_with(&staged, &taken, no_hard_links, BatchRoot::rename_noreplace).unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
            assert_eq!(std::fs::read(disk(&taken))?, b"other writer", "the file another writer created is kept");
            assert!(disk(&staged).exists(), "a refused name leaves the staged file for the caller to clean up");
            Ok(())
        })
    }
}

#[cfg(all(test, unix))]
mod atomic_tests {
    use super::{write_atomic, write_batch_atomic_in_dir_with_hook, write_batch_atomic_with_hook};

    #[test]
    fn write_atomic_does_not_follow_a_planted_temp_symlink() -> std::io::Result<()> {
        let directory = std::env::temp_dir().join(format!("tc-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory)?;
        let target = directory.join("out.png");
        let victim = directory.join("victim.txt");
        std::fs::write(&victim, b"safe")?;
        std::os::unix::fs::symlink(&victim, directory.join(format!(".out.png.{}.0.tmp", std::process::id())))?;

        write_atomic(&target, b"new").map_err(std::io::Error::other)?;

        assert_eq!(std::fs::read(&victim)?, b"safe");
        assert_eq!(std::fs::read(&target)?, b"new");

        let _ = std::fs::remove_dir_all(&directory);
        Ok(())
    }

    #[test]
    fn write_batch_atomic_rolls_back_symlink_target_without_touching_referent() -> std::io::Result<()> {
        let directory = std::env::temp_dir().join(format!("tc-batch-symlink-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory)?;
        let referent = directory.join("referent.png");
        std::fs::write(&referent, b"referent-bytes")?;
        let link = directory.join("link.png");
        std::os::unix::fs::symlink(&referent, &link)?;
        let late = directory.join("late.png");

        let result = write_batch_atomic_with_hook([(link.as_path(), b"new".as_slice()), (late.as_path(), b"late".as_slice())], |index, target| {
            if index == 1 {
                std::fs::create_dir_all(target)?;
            }
            Ok(())
        });

        assert!(result.is_err());
        assert_eq!(std::fs::read_link(&link)?, referent);
        assert_eq!(std::fs::read(&referent)?, b"referent-bytes");

        let _ = std::fs::remove_dir_all(&directory);
        Ok(())
    }

    #[test]
    fn write_batch_atomic_in_dir_rejects_parent_replaced_with_symlink_mid_batch() -> std::io::Result<()> {
        let base = std::env::temp_dir().join(format!("tc-dir-symlink-race-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("out");
        let outside = base.join("outside");
        std::fs::create_dir_all(dir.join("sub"))?;
        std::fs::create_dir_all(&outside)?;

        let root_dir = cap_std::fs::Dir::open_ambient_dir(&dir, cap_std::ambient_authority())?;
        let replaced = std::cell::Cell::new(false);
        let result = write_batch_atomic_in_dir_with_hook(
            &root_dir,
            [(std::path::Path::new("first.png"), b"first".as_slice()), (std::path::Path::new("sub/second.png"), b"second".as_slice())],
            |index, _target| {
                if index == 1 {
                    // Temporary files for capability-scoped writes live in the output root, so `sub` is still empty
                    std::fs::remove_dir(dir.join("sub"))?;
                    std::os::unix::fs::symlink(&outside, dir.join("sub"))?;
                    replaced.set(std::fs::symlink_metadata(dir.join("sub"))?.file_type().is_symlink());
                }
                Ok(())
            },
        );

        assert!(replaced.get(), "the hook must install the escaping symlink before the second rename");
        assert!(result.is_err());
        assert!(!dir.join("first.png").exists());
        assert!(!outside.join("second.png").exists());

        let _ = std::fs::remove_dir_all(&base);
        Ok(())
    }

    #[test]
    fn write_batch_atomic_in_dir_can_stage_more_files_than_the_collision_retry_limit() -> std::io::Result<()> {
        let directory = std::env::temp_dir().join(format!("tc-dir-many-temps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory)?;
        let names: Vec<std::path::PathBuf> = (0..257).map(|i| std::path::PathBuf::from(format!("f{i}.png"))).collect();
        let bytes = vec![b"x".to_vec(); names.len()];
        let entries: Vec<(&std::path::Path, &[u8])> = names.iter().map(std::path::PathBuf::as_path).zip(bytes.iter().map(Vec::as_slice)).collect();

        let root_dir = cap_std::fs::Dir::open_ambient_dir(&directory, cap_std::ambient_authority())?;
        crate::write_batch_atomic_in_dir(&root_dir, entries).map_err(std::io::Error::other)?;
        assert!(names.iter().all(|name| directory.join(name).is_file()));

        let bytes = vec![b"y".to_vec(); names.len()];
        let entries: Vec<(&std::path::Path, &[u8])> = names.iter().map(std::path::PathBuf::as_path).zip(bytes.iter().map(Vec::as_slice)).collect();
        crate::write_batch_atomic_in_dir(&root_dir, entries).map_err(std::io::Error::other)?;
        assert!(names.iter().all(|name| std::fs::read(directory.join(name)).ok() == Some(b"y".to_vec())));

        let _ = std::fs::remove_dir_all(&directory);
        Ok(())
    }
}

#[cfg(test)]
mod read_whole_tests {
    use super::*;

    #[test]
    fn a_file_that_changes_length_while_it_is_read_is_an_error() {
        let path = std::path::Path::new("map.png");

        assert_eq!(read_whole(&b"pixels"[..], 6, path).unwrap(), b"pixels");
        for (contents, len) in [(&b"pixels and more"[..], 6), (&b"pix"[..], 6)] {
            let error = read_whole(contents, len, path).unwrap_err().to_string();
            assert!(error.contains("changed while it was read"), "{error}");
        }
    }
}
