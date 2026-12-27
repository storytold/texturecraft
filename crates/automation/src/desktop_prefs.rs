//! The desktop app's saved settings (`ui.json`), read by the CLI, MCP and JSON-lines servers so a
//! project that opens, bakes or exports in the app does the same there

use std::path::{Path, PathBuf};

use serde::Deserialize;

mod library_location;

pub use library_location::LibraryLocation;

/// The folder a Stable package wrapper keeps the app's settings in, as the desktop app reads it
const DATA_DIR_ENV: &str = "TEXTURECRAFT_DATA_DIR";

/// The name the desktop app keeps its settings under
const APP_NAME: &str = "TextureCraft";

/// The data folder's subfolder holding the user's saved smart materials and smart masks
const LIBRARY_SUBFOLDER: &str = "library";

/// The operating system's Documents directory, falling back to `Documents` under the user home
/// when the platform cannot report one.
pub fn documents_dir() -> PathBuf {
    documents_dir_from(dirs::document_dir(), dirs::home_dir())
}

fn documents_dir_from(documents: Option<PathBuf>, home: Option<PathBuf>) -> PathBuf {
    documents.or_else(|| home.map(|home| home.join("Documents"))).unwrap_or_else(|| PathBuf::from("Documents"))
}

/// The previous default data folder, used for children without data under a redirected Documents
/// location. An absolute user-selected folder has no legacy fallback.
pub fn legacy_data_dir(data_folder: &str) -> Option<PathBuf> {
    if Path::new(data_folder.trim()).is_absolute() {
        return None;
    }

    let home = dirs::home_dir()?;
    let legacy = home.join("Documents").join(APP_NAME);
    (legacy != documents_dir().join(APP_NAME)).then_some(legacy)
}

/// The path for a data-folder child, retaining an existing child in the previous default folder
/// until the current child contains data.
pub fn data_dir_for(data_folder: &str, child: &str) -> PathBuf {
    DesktopPrefs { data_folder: data_folder.to_owned(), ..DesktopPrefs::default() }.data_dir().join(child)
}

/// Read roots for a child in the default Documents data folder, newest default first.
/// An explicit data folder remains exclusive.
pub fn data_dirs_for(data_folder: &str, child: &str) -> Vec<PathBuf> {
    let current = DesktopPrefs { data_folder: data_folder.to_owned(), ..DesktopPrefs::default() }.data_dir().join(child);
    let Some(legacy) = legacy_data_dir(data_folder).map(|folder| folder.join(child)) else { return vec![current] };

    data_dirs_from(current, legacy)
}

fn data_dirs_from(current: PathBuf, legacy: PathBuf) -> Vec<PathBuf> {
    if current == legacy { vec![current] } else { vec![current, legacy] }
}

/// The settings that decide what file work, caches, undo and renders may use, with the app's defaults
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct DesktopPrefs {
    /// Settings › Files › Data folder: brushes, templates and export templates (empty or relative: `Documents/TextureCraft`)
    pub data_folder: String,
    /// Cores file work leaves free
    pub reserved_cores: u32,
    /// Largest decompressed project accepted on open, in GiB
    pub project_open_limit_gib: u32,
    /// Share of free RAM file work may use, in percent
    pub save_ram_percent: u8,
    /// Worker threads (0: one per logical CPU)
    pub work_threads: u32,
    /// Bakes cast their rays on the GPU when one is available
    pub gpu_raytracing: bool,
    /// Undo steps kept (0: every step)
    pub undo_history_steps: u32,
    /// Local cache budget (in MB): a cap on the rebuildable caches in MiB; None (Auto) keeps them while memory is free
    pub cache_budget_mib: Option<u32>,
    /// The plain background of renders at Environment Opacity 0: top and bottom, linear RGB
    pub background: [[f32; 3]; 2],
    /// Settings › Preview options › Local cache directory: an absolute folder holds the large
    /// temporary files in its `work` folder (else they stay in the system's temporary folder)
    pub local_cache_directory: String,
    /// Settings › Baking options › Save preprocessed scene files: keep prepared high polys in the cache's `prepared` folder
    pub save_preprocessed_scene_files: bool,
    /// Settings › Libraries: the locations added after the data folder's `library` folder
    pub libraries: Vec<LibraryLocation>,
}

impl Default for DesktopPrefs {
    fn default() -> Self {
        DesktopPrefs {
            data_folder: String::new(),
            reserved_cores: texturecraft_engine::formats::DEFAULT_RESERVED_CORES as u32,
            project_open_limit_gib: texturecraft_engine::formats::DEFAULT_PROJECT_OPEN_LIMIT_GIB,
            save_ram_percent: texturecraft_engine::formats::DEFAULT_RAM_PERCENT,
            work_threads: 0,
            gpu_raytracing: true,
            undo_history_steps: texturecraft_engine::history_limit::DEFAULT_HISTORY_STEPS,
            cache_budget_mib: None,
            background: texturecraft_render::DEFAULT_BACKGROUND,
            local_cache_directory: String::new(),
            save_preprocessed_scene_files: true,
            libraries: Vec::new(),
        }
    }
}

impl DesktopPrefs {
    /// The desktop app's saved settings; the defaults when there are none or they cannot be read.
    /// A saved value that is not valid keeps its default and is reported on stderr.
    pub fn load() -> DesktopPrefs {
        let saved = settings_folder().and_then(|folder| std::fs::read(folder.join("ui.json")).ok()).and_then(|bytes| Self::from_ui_json_reporting(&bytes));
        let Some((prefs, invalid)) = saved else { return DesktopPrefs::default() };

        for key in invalid {
            eprintln!("texturecraft: the saved setting `{key}` is not valid and keeps its default");
        }
        prefs
    }

    /// The settings in a desktop `ui.json`; None when it is not one
    pub fn from_ui_json(bytes: &[u8]) -> Option<DesktopPrefs> {
        Self::from_ui_json_reporting(bytes).map(|(prefs, _)| prefs)
    }

    /// The settings in a desktop `ui.json` and the keys whose values are not valid: those keep their
    /// defaults while every valid one is kept. None when it is not one
    fn from_ui_json_reporting(bytes: &[u8]) -> Option<(DesktopPrefs, Vec<String>)> {
        let mut state: serde_json::Value = serde_json::from_slice(bytes).ok()?;
        let saved = state.get_mut("prefs")?.as_object_mut()?;
        let saved = std::mem::take(saved);
        let recovered = serde_json::from_value(serde_json::Value::Object(saved.clone()));
        let mut invalid = Vec::new();
        let mut prefs: DesktopPrefs = if let Ok(prefs) = recovered {
            prefs
        } else {
            // Isolate malformed values so valid neighbors still load
            let mut valid = serde_json::Map::new();
            for (key, value) in saved {
                let alone = serde_json::Value::Object(std::iter::once((key.clone(), value.clone())).collect());
                if serde_json::from_value::<DesktopPrefs>(alone).is_ok() {
                    valid.insert(key, value);
                } else {
                    invalid.push(key);
                }
            }

            serde_json::from_value(serde_json::Value::Object(valid)).ok()?
        };

        let defaults = DesktopPrefs::default();
        if !(1..=100).contains(&prefs.save_ram_percent) {
            prefs.save_ram_percent = defaults.save_ram_percent;
            invalid.push("save_ram_percent".to_owned());
        }
        if prefs.project_open_limit_gib == 0 {
            prefs.project_open_limit_gib = defaults.project_open_limit_gib;
            invalid.push("project_open_limit_gib".to_owned());
        }

        Some((prefs, invalid))
    }

    /// Apply the limits to this process before its first command
    pub fn apply_resource_limits(&self) {
        texturecraft_engine::formats::set_project_open_limit_gib(self.project_open_limit_gib);
        texturecraft_engine::formats::set_save_resources(self.reserved_cores as usize, self.save_ram_percent);
        texturecraft_engine::bake::set_gpu_raytracing(self.gpu_raytracing);
        texturecraft_engine::history_limit::set_history_steps(self.undo_history_steps);
        texturecraft_engine::compose::cache_budget::set_cache_limits(self.cache_budget_mib, self.save_ram_percent);

        let cache = Path::new(self.local_cache_directory.trim());
        if cache.is_absolute() {
            texturecraft_engine::work_folder::set_work_folder(cache.join("work"));
        }

        texturecraft_engine::bake::set_prepared_cache(self.prepared_cache_folder());
    }

    /// Where Save preprocessed scene files keeps prepared high polys (None when off): the local cache directory, else the user's own cache, never shared temp
    pub fn prepared_cache_folder(&self) -> Option<PathBuf> {
        if !self.save_preprocessed_scene_files {
            return None;
        }

        let cache = Path::new(self.local_cache_directory.trim());
        let cache_root = if cache.is_absolute() { Some(cache.to_path_buf()) } else { dirs::cache_dir().map(|folder| folder.join(APP_NAME.to_lowercase())) };
        cache_root.map(|root| root.join("prepared"))
    }

    /// Size the shared worker pool to `work_threads` (0 keeps one thread per logical CPU). Only
    /// the first call of a process can do this, before any parallel work: true when it did.
    pub fn apply_work_threads(&self) -> bool {
        if self.work_threads == 0 {
            return false;
        }

        let available_threads = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
        let work_threads = (self.work_threads as usize).min(available_threads);
        rayon::ThreadPoolBuilder::new().num_threads(work_threads).build_global().is_ok()
    }

    /// The folders the shelf reads saved smart materials and masks from: the data folder's `library`
    /// folder, then each absolute location added in Settings › Libraries
    pub fn library_folders(&self) -> Vec<PathBuf> {
        let folders = self.library_roots();
        folders.defaults.into_iter().chain(folders.added).collect()
    }

    pub(crate) fn library_roots(&self) -> LibraryFolders {
        let added = self.libraries.iter().map(|location| PathBuf::from(location.path.trim())).filter(|path| path.is_absolute()).collect();
        LibraryFolders { defaults: self.data_dirs_for(LIBRARY_SUBFOLDER), added }
    }

    /// The data folder: the chosen one when it is absolute, else the OS Documents folder's `TextureCraft`
    pub fn data_dir(&self) -> PathBuf {
        let chosen = Path::new(self.data_folder.trim());
        if chosen.is_absolute() {
            return chosen.to_path_buf();
        }

        documents_dir().join(APP_NAME)
    }

    /// The child folder for new writes under the current data root.
    pub fn data_dir_for(&self, child: &str) -> PathBuf {
        data_dir_for(&self.data_folder, child)
    }

    /// Read roots in current-first precedence order. New data remains under [`Self::data_dir`].
    pub fn data_dirs_for(&self, child: &str) -> Vec<PathBuf> {
        data_dirs_for(&self.data_folder, child)
    }
}

/// Keep the optional legacy default separate from independent locations added in Settings
#[derive(Default)]
pub(crate) struct LibraryFolders {
    defaults: Vec<PathBuf>,
    added: Vec<PathBuf>,
}

/// Search in preference order, with a stable path order inside each folder
pub(crate) fn saved_library_files(folders: &LibraryFolders) -> Vec<PathBuf> {
    let is_saved_asset = |path: &PathBuf| {
        path.extension().is_some_and(|extension| {
            extension == texturecraft_engine::material_lib::SMART_MATERIAL_EXT
                || extension == texturecraft_engine::formats::mcmat::MCMAT_EXT
                || extension == texturecraft_engine::smart_masks::SMART_MASK_EXT
        })
    };

    let mut files: Vec<PathBuf> = Vec::new();
    let mut visited = std::collections::HashSet::new();
    for folder in folders.defaults.iter().chain(&folders.added) {
        if !visited.insert(folder) {
            continue;
        }

        let mut entries: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).filter(is_saved_asset).collect();
        entries.sort();
        if folders.defaults.get(1) == Some(folder) {
            // Only the current default has been scanned when we reach the legacy fallback
            let current_names: std::collections::HashSet<_> = files.iter().filter_map(|path| path.file_name()).collect();
            entries.retain(|path| path.file_name().is_none_or(|name| !current_names.contains(name)));
        }
        files.extend(entries);
    }

    files
}

/// The saved smart mask (`mask`) or smart material in `folders` whose file name without the extension is `name`
pub(crate) fn find_saved_library_file(folders: &LibraryFolders, name: &str, mask: bool) -> Option<PathBuf> {
    saved_library_files(folders).into_iter().find(|path| {
        let is_mask = path.extension().is_some_and(|extension| extension == texturecraft_engine::smart_masks::SMART_MASK_EXT);
        is_mask == mask && path.file_stem().is_some_and(|stem| stem == name)
    })
}

/// The desktop app's settings folder: a Stable wrapper's `TEXTURECRAFT_DATA_DIR`, else the
/// per-user folder the app keeps `ui.json` in (as `eframe::storage_dir` names it)
pub fn settings_folder() -> Option<PathBuf> {
    if let Some(wrapper_dir) = std::env::var_os(DATA_DIR_ENV).filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(wrapper_dir));
    }

    per_user_folder()
}

#[cfg(target_os = "windows")]
fn per_user_folder() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|roaming| PathBuf::from(roaming).join(APP_NAME).join("data"))
}

#[cfg(target_os = "macos")]
fn per_user_folder() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library").join("Application Support").join(APP_NAME))
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn per_user_folder() -> Option<PathBuf> {
    let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|path| path.is_absolute());
    data_home.or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))).map(|data| data.join(APP_NAME.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_settings_are_read_and_missing_ones_keep_the_app_defaults() {
        let ui_json = br#"{"shelf_tab": 2, "prefs": {"project_open_limit_gib": 32, "undo_history_steps": 0, "gpu_raytracing": false, "language": "de"}}"#;

        let prefs = DesktopPrefs::from_ui_json(ui_json).unwrap();

        assert_eq!((prefs.project_open_limit_gib, prefs.undo_history_steps, prefs.gpu_raytracing), (32, 0, false));
        assert_eq!(prefs.save_ram_percent, DesktopPrefs::default().save_ram_percent);
        assert!(DesktopPrefs::from_ui_json(b"not json").is_none());
    }

    #[test]
    fn an_invalid_saved_value_keeps_its_default_and_the_valid_ones_stay() {
        let ui_json = br#"{"prefs": {"work_threads": "many", "data_folder": "/studio", "undo_history_steps": 0}}"#;

        let (prefs, invalid) = DesktopPrefs::from_ui_json_reporting(ui_json).unwrap();

        assert_eq!((prefs.data_folder.as_str(), prefs.undo_history_steps), ("/studio", 0));
        assert_eq!(prefs.work_threads, DesktopPrefs::default().work_threads);
        assert_eq!(invalid, ["work_threads"]);
    }

    #[test]
    fn out_of_range_saved_limits_keep_defaults_and_report_the_keys() {
        let defaults = DesktopPrefs::default();
        let complete = br#"{"prefs":{"save_ram_percent":200,"project_open_limit_gib":0,"undo_history_steps":0}}"#;
        let partial = br#"{"prefs":{"save_ram_percent":0,"project_open_limit_gib":0,"undo_history_steps":0,"work_threads":"many"}}"#;

        for saved in [complete.as_slice(), partial.as_slice()] {
            let (prefs, invalid) = DesktopPrefs::from_ui_json_reporting(saved).unwrap();

            assert_eq!(prefs.save_ram_percent, defaults.save_ram_percent);
            assert_eq!(prefs.project_open_limit_gib, defaults.project_open_limit_gib);
            assert!(invalid.iter().any(|key| key == "save_ram_percent"));
            assert!(invalid.iter().any(|key| key == "project_open_limit_gib"));
            assert_eq!(prefs.undo_history_steps, 0);
        }
    }

    #[test]
    fn the_default_prepared_cache_is_the_users_own_not_the_shared_temporary_folder() {
        let prefs = DesktopPrefs { save_preprocessed_scene_files: true, ..DesktopPrefs::default() };
        let folder = prefs.prepared_cache_folder().expect("on, with a per-user cache folder");

        assert!(!folder.starts_with(std::env::temp_dir()), "{} is in the temporary folder other users can write", folder.display());
        assert!(dirs::cache_dir().is_some_and(|own| folder.starts_with(own)), "{} is in the user's own cache folder", folder.display());
        assert!(DesktopPrefs { save_preprocessed_scene_files: false, ..prefs }.prepared_cache_folder().is_none(), "off keeps none");
    }

    #[test]
    fn a_relative_data_folder_is_the_documents_folder() {
        let relative = DesktopPrefs { data_folder: "brushes".into(), ..DesktopPrefs::default() };
        let chosen = std::env::temp_dir().join("tc-data");
        let absolute = DesktopPrefs { data_folder: chosen.display().to_string(), ..DesktopPrefs::default() };

        assert_eq!(relative.data_dir(), documents_dir().join(APP_NAME));
        assert_eq!(absolute.data_dir(), chosen);
    }

    #[test]
    fn documents_directory_uses_platform_location_then_home_fallback() {
        let platform = PathBuf::from("redirected/docs");
        assert_eq!(documents_dir_from(Some(platform.clone()), Some(PathBuf::from("home"))), platform);
        assert_eq!(documents_dir_from(None, Some(PathBuf::from("home"))), PathBuf::from("home/Documents"));
        assert_eq!(documents_dir_from(None, None), PathBuf::from("Documents"));
    }

    #[test]
    fn current_and_previous_default_roots_are_kept_in_precedence_order() {
        let root = tempfile::tempdir().unwrap();
        let current = root.path().join("redirected").join(APP_NAME).join("brushes");
        let legacy = root.path().join("home").join("Documents").join(APP_NAME).join("brushes");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join("brush"), b"legacy").unwrap();

        assert_eq!(data_dirs_from(current.clone(), legacy.clone()), vec![current.clone(), legacy.clone()]);
        assert!(current.parent().is_some_and(|parent| !parent.exists()), "the fallback does not copy or move user data");

        std::fs::create_dir_all(&current).unwrap();
        assert_eq!(data_dirs_from(current.clone(), legacy.clone()), vec![current.clone(), legacy.clone()], "both roots remain available");
        std::fs::write(current.join("brush"), b"current").unwrap();
        assert_eq!(data_dirs_from(current.clone(), legacy.clone()), vec![current.clone(), legacy.clone()], "current is first when both roots contain data");
        assert_eq!(std::fs::read(legacy.join("brush")).unwrap(), b"legacy", "the legacy data remains untouched");
    }

    #[test]
    fn only_the_legacy_default_yields_to_a_current_file_of_the_same_name() {
        let root = tempfile::tempdir().unwrap();
        let current = root.path().join("z-current");
        let legacy = root.path().join("a-legacy");
        let added = root.path().join("added");
        for folder in [&current, &legacy, &added] {
            std::fs::create_dir(folder).unwrap();
        }
        std::fs::write(current.join("Plate.tcmat"), b"current").unwrap();
        std::fs::write(legacy.join("Plate.tcmat"), b"legacy").unwrap();
        std::fs::write(legacy.join("Dust.tcmask"), b"mask").unwrap();
        std::fs::write(added.join("Plate.tcmat"), b"studio").unwrap();
        let folders = LibraryFolders { defaults: data_dirs_from(current.clone(), legacy.clone()), added: vec![added.clone()] };

        let files = saved_library_files(&folders);

        assert_eq!(files, [current.join("Plate.tcmat"), legacy.join("Dust.tcmask"), added.join("Plate.tcmat")]);
        assert_eq!(find_saved_library_file(&folders, "Plate", false), Some(current.join("Plate.tcmat")));
        assert_eq!(find_saved_library_file(&folders, "Dust", true), Some(legacy.join("Dust.tcmask")));
        assert_eq!(std::fs::read(legacy.join("Plate.tcmat")).unwrap(), b"legacy");
    }

    #[test]
    fn distinct_added_assets_survive_repeated_locations_and_case_variants() {
        let root = tempfile::tempdir().unwrap();
        let first = root.path().join("z-studio");
        let second = root.path().join("a-studio");
        std::fs::create_dir(&first).unwrap();
        std::fs::create_dir(&second).unwrap();
        std::fs::write(first.join("Plate.tcmat"), b"first").unwrap();
        std::fs::write(second.join("Plate.tcmat"), b"second").unwrap();
        let variant = first.join("plate.tcmat");
        let case_sensitive = !variant.exists();
        if case_sensitive {
            std::fs::write(&variant, b"variant").unwrap();
        }
        let prefs = DesktopPrefs {
            data_folder: root.path().join("chosen").display().to_string(),
            libraries: [&first, &second, &first].map(|path| LibraryLocation { name: String::new(), path: path.display().to_string() }).to_vec(),
            ..DesktopPrefs::default()
        };

        let files = saved_library_files(&prefs.library_roots());

        assert_eq!(prefs.library_folders(), [root.path().join("chosen/library"), first.clone(), second.clone(), first.clone()]);
        let mut expected = vec![first.join("Plate.tcmat")];
        if case_sensitive {
            expected.push(variant);
        }
        expected.push(second.join("Plate.tcmat"));
        assert_eq!(files, expected);
        assert_eq!(std::fs::read(&files[0]).unwrap(), b"first");
        assert_eq!(std::fs::read(files.last().unwrap()).unwrap(), b"second");
    }

    #[test]
    fn an_explicit_data_folder_does_not_gain_a_home_documents_fallback() {
        let chosen = std::env::temp_dir().join("tc-selected-data");
        let prefs = DesktopPrefs { data_folder: chosen.display().to_string(), ..DesktopPrefs::default() };

        assert!(legacy_data_dir(&chosen.display().to_string()).is_none());
        assert_eq!(prefs.data_dirs_for("brushes"), vec![chosen.join("brushes")]);
    }
}
