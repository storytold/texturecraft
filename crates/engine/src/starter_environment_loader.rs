//! Reading the built-in environments that ship as image files in the install's starter folder

use std::path::{Path, PathBuf};
use std::sync::Arc;

use texturecraft_compose::ImageRes;
use texturecraft_compose::starter_registry::StarterRegistry;
use texturecraft_core::starter_environment::{NEW_PROJECT_ENVIRONMENT, StarterEnvironment};

use crate::Session;

/// Environment variable naming the starter folder of a development checkout
pub const STARTER_ASSETS_VARIABLE: &str = "TEXTURECRAFT_STARTER_ASSETS";

/// The starter folder's name beside the executable
const STARTER_ASSETS_DIR: &str = "starter_assets";

/// The directory in the starter folder that holds environment images
const ENVIRONMENTS_DIR: &str = "environments";

/// Largest starter environment read: a 4K equirect image
const MAX_TEXELS: u64 = 4096 * 2048;

/// Largest file read: an uncompressed Radiance image at the texel limit (4 bytes a texel) plus room for its header
const MAX_FILE_BYTES: u64 = MAX_TEXELS * 4 + (1 << 16);

/// The starter folder: the development path in [`STARTER_ASSETS_VARIABLE`], else `starter_assets` beside the executable
pub fn starter_assets_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(STARTER_ASSETS_VARIABLE).filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir));
    }

    let executable = std::env::current_exe().ok()?;
    Some(executable.parent()?.join(STARTER_ASSETS_DIR))
}

/// Where starter folder `dir` keeps the image of `entry`
pub fn environment_path(dir: &Path, entry: &StarterEnvironment) -> PathBuf {
    dir.join(ENVIRONMENTS_DIR).join(entry.file_name)
}

/// The image of `entry` read from starter folder `dir`: linear radiance with the entry's exposure applied, unusable values as 0
pub fn load(dir: &Path, entry: &StarterEnvironment) -> Result<Arc<ImageRes>, String> {
    let path = environment_path(dir, entry);
    let failed = |reason: String| format!("{}: {reason}", path.display());
    let size = std::fs::metadata(&path).map_err(|error| failed(error.to_string()))?.len();
    if size > MAX_FILE_BYTES {
        return Err(failed(format!("{size} bytes, more than {MAX_FILE_BYTES}")));
    }

    let bytes = std::fs::read(&path).map_err(|error| failed(error.to_string()))?;
    let decoded = texturecraft_formats::decode_image_within(&bytes, MAX_TEXELS).map_err(|error| failed(error.to_string()))?;
    if decoded.srgb {
        return Err(failed("not a high dynamic range image".into()));
    }

    let gain = entry.exposure_ev.exp2();
    let radiance = |value: f32| if value.is_finite() && value > 0.0 { value * gain } else { 0.0 };
    let rgba = decoded.rgba.into_iter().map(|[r, g, b, a]| [radiance(r), radiance(g), radiance(b), a]).collect();
    Ok(Arc::new(ImageRes::new(decoded.width, decoded.height, rgba, false)))
}

/// Loads starter environment `name` from `dir` into `registry` unless it is there: the warning when it can't be read, else None
pub fn ensure_loaded(registry: &StarterRegistry, dir: Option<&Path>, name: &str) -> Option<String> {
    let entry = StarterEnvironment::find(name)?;
    if registry.get(name).is_some() {
        return None;
    }

    let loaded = match dir {
        Some(dir) => load(dir, entry),
        None => Err("the starter folder is not installed".into()),
    };
    match loaded {
        Ok(image) => {
            registry.register(name, image);
            None
        }
        Err(reason) => Some(format!("{name} is not available ({reason}): showing {} instead", entry.fallback)),
    }
}

impl Session {
    /// Loads the starter environment the project shows unless it is loaded; the warning to show when it can't be read
    pub fn load_starter_environment(&self) -> Option<String> {
        ensure_loaded(StarterRegistry::global(), self.starter_dir.as_deref(), &self.doc.project.display.environment)
    }

    /// A new project starts lit by [`NEW_PROJECT_ENVIRONMENT`] when the starter folder has it, else keeps the drawn default
    pub fn start_with_starter_environment(&mut self) {
        let (Some(entry), Some(dir)) = (StarterEnvironment::find(NEW_PROJECT_ENVIRONMENT), self.starter_dir.as_deref()) else { return };
        if !environment_path(dir, entry).is_file() {
            return;
        }

        match load(dir, entry) {
            Ok(image) => {
                StarterRegistry::global().register(NEW_PROJECT_ENVIRONMENT, image);
                self.doc.project.display.environment = NEW_PROJECT_ENVIRONMENT.to_owned();
            }
            Err(reason) => {
                let drawn = &self.doc.project.display.environment;
                let message = format!("{NEW_PROJECT_ENVIRONMENT} could not be read ({reason}): the new project starts with {drawn}");
                self.log.warn("Project", message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use texturecraft_core::starter_environment::STARTER_ENVIRONMENTS;

    fn write_hdr(dir: &Path, entry: &StarterEnvironment, value: f32) {
        let path = environment_path(dir, entry);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let (width, height) = (8, 4);
        let texels = vec![image::Rgb([value; 3]); width * height];
        let mut bytes = Vec::new();
        image::codecs::hdr::HdrEncoder::new(&mut bytes).encode(&texels, width, height).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// An entry's exposure offset scales the image once at load, so every reader sees the same light; other entries load as stored
    #[test]
    fn exposure_offset_scales_the_loaded_image() {
        let dir = tempfile::tempdir().unwrap();
        let darkened = STARTER_ENVIRONMENTS.iter().find(|entry| entry.exposure_ev < 0.0).unwrap();
        let plain = STARTER_ENVIRONMENTS.iter().find(|entry| entry.exposure_ev == 0.0).unwrap();
        write_hdr(dir.path(), darkened, 1.0);
        write_hdr(dir.path(), plain, 1.0);

        let darkened_texel = load(dir.path(), darkened).unwrap().rgba[0][0];
        let plain_texel = load(dir.path(), plain).unwrap().rgba[0][0];

        assert!(darkened_texel < plain_texel);
        assert!((plain_texel - 1.0).abs() < 0.01);
    }

    /// A missing file leaves the registry alone and says which drawn environment shows instead
    #[test]
    fn missing_file_warns_with_the_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let registry = StarterRegistry::new();
        let entry = &STARTER_ENVIRONMENTS[0];

        let warning = ensure_loaded(&registry, Some(dir.path()), entry.name).unwrap();

        assert!(warning.contains(entry.fallback));
        assert!(registry.get(entry.name).is_none());
        assert!(ensure_loaded(&registry, None, "Studio Soft").is_none());
    }

    /// A new project (or an opened mesh) starts with the installed starter environment; without the starter folder it keeps the drawn default
    #[test]
    fn a_new_project_starts_with_the_installed_starter_environment() {
        let dir = tempfile::tempdir().unwrap();
        let mut without_folder = Session::closed().unwrap();
        crate::execute(&mut without_folder, "project.new", &serde_json::Value::Null).unwrap();
        let drawn_default = without_folder.doc.project.display.environment.clone();

        // An unreadable file leaves the drawn default and says so (checked before the good file is registered)
        let broken_dir = tempfile::tempdir().unwrap();
        let broken = environment_path(broken_dir.path(), StarterEnvironment::find(NEW_PROJECT_ENVIRONMENT).unwrap());
        std::fs::create_dir_all(broken.parent().unwrap()).unwrap();
        std::fs::write(&broken, b"not a radiance image").unwrap();
        let mut unreadable = Session::closed().unwrap();
        unreadable.starter_dir = Some(broken_dir.path().to_path_buf());
        crate::execute(&mut unreadable, "project.new", &serde_json::Value::Null).unwrap();

        assert_eq!(unreadable.doc.project.display.environment, drawn_default);
        let says_kept = |entry: &crate::LogEntry| entry.message.contains(NEW_PROJECT_ENVIRONMENT) && entry.message.contains(drawn_default.as_str());
        assert!(unreadable.log.entries().iter().any(says_kept), "the log names the environment the project keeps");

        let mut session = Session::closed().unwrap();
        session.starter_dir = Some(dir.path().to_path_buf());
        write_hdr(dir.path(), StarterEnvironment::find(NEW_PROJECT_ENVIRONMENT).unwrap(), 1.0);
        crate::execute(&mut session, "project.new", &serde_json::Value::Null).unwrap();

        assert_eq!(session.doc.project.display.environment, NEW_PROJECT_ENVIRONMENT);
        assert_ne!(drawn_default, NEW_PROJECT_ENVIRONMENT);
        assert!(!session.modified, "the starting environment is not an edit");

        // A mesh file opened on its own is a new project too
        let mesh = dir.path().join("triangle.obj");
        std::fs::write(&mesh, "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\nf 1/1 2/2 3/3\n").unwrap();
        crate::execute(&mut session, "file.open", &serde_json::json!({ "path": mesh })).unwrap();

        assert_eq!(session.doc.project.display.environment, NEW_PROJECT_ENVIRONMENT);
    }
}
