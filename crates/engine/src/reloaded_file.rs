//! An image file read again for a resource, checked before the project changes

use texturecraft_core::ResourceSource;
use texturecraft_formats::DecodedImage;

use crate::Result;
use crate::resource_cmds::read_image_file;
use crate::resource_update_cmds::{file_matches, file_source};

/// A resource's new bytes, their decoded pixels and the file they came from
pub(crate) struct ReloadedFile {
    pub name: String,
    pub bytes: Vec<u8>,
    pub image: DecodedImage,
    pub source: ResourceSource,
}

impl ReloadedFile {
    pub(crate) fn read(cmd: &str, name: String, path: &str, budget: u64) -> Result<Self> {
        let source = file_source(path);
        let bytes = read_image_file(cmd, path, budget)?;

        Self::decode(cmd, name, source, bytes, budget)
    }

    pub(crate) fn read_changed(cmd: &str, name: &str, previous: &ResourceSource, stored: &[u8], decoded: bool, budget: u64) -> Result<Option<Self>> {
        // An unchanged image already in the cache needs no allocated file read
        if decoded && stored.len() as u64 > budget && file_matches(cmd, previous.path.as_ref(), stored)? {
            return Ok(None);
        }

        let mut source = file_source(&previous.path);
        let bytes = read_image_file(cmd, &previous.path, budget)?;
        let unchanged = bytes == stored;
        if unchanged && decoded {
            return Ok(None);
        }

        source.mesh_map = previous.mesh_map;
        let file = Self::decode(cmd, name.to_owned(), source, bytes, budget)?;
        Ok(Some(file))
    }

    fn decode(cmd: &str, name: String, source: ResourceSource, bytes: Vec<u8>, budget: u64) -> Result<Self> {
        crate::resource_cmds::check_decode_budget(&source.path, &bytes, budget, 0).map_err(|error| crate::commands::bad(cmd, error.to_string()))?;
        let image = texturecraft_formats::decode_image(&bytes).map_err(|error| crate::commands::bad(cmd, format!("{}: {error}", source.path)))?;

        Ok(Self { name, bytes, image, source })
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn relink_and_update_reject_an_over_budget_decode_and_accept_a_valid_image() {
        let path = std::env::temp_dir().join(format!("texturecraft-reload-budget-{}.png", std::process::id()));
        let bytes = texturecraft_formats::gray16_png(4, 4, [0.5; 16].into_iter()).unwrap();
        let previous_bytes = texturecraft_formats::gray16_png(1, 1, [0.25].into_iter()).unwrap();
        let working_set = bytes.len() as u64 + 16 * (size_of::<[f32; 4]>() + size_of::<u16>()) as u64;
        std::fs::write(&path, &bytes).unwrap();
        let path = path.to_str().unwrap();
        let source = file_source(path);

        let relink = ReloadedFile::read("resource.relink", "image.png".into(), path, working_set - 1);
        assert!(relink.is_err(), "relink refuses before decoding when the configured budget is exceeded");

        let update = ReloadedFile::read_changed("resource.update", "image.png", &source, &previous_bytes, true, working_set - 1);
        assert!(update.is_err(), "update refuses the changed image before decoding when over budget");

        let relinked = ReloadedFile::read("resource.relink", "image.png".into(), path, working_set).unwrap();
        assert_eq!((relinked.image.width, relinked.image.height), (4, 4));

        let updated = ReloadedFile::read_changed("resource.update", "image.png", &source, &previous_bytes, true, working_set).unwrap().unwrap();
        assert_eq!(updated.image.rgba[0], relinked.image.rgba[0]);

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn update_returns_unchanged_bytes_when_the_decoded_cache_is_missing() {
        let path = std::env::temp_dir().join(format!("texturecraft-reload-undecoded-{}.png", std::process::id()));
        let bytes = texturecraft_formats::gray16_png(2, 2, [0.25; 4].into_iter()).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let path_text = path.to_str().unwrap();
        let source = file_source(path_text);
        let budget = bytes.len() as u64 + 4 * size_of::<[f32; 4]>() as u64 + 4 * size_of::<u16>() as u64;

        let rebuilt = ReloadedFile::read_changed("resource.update", "image.png", &source, &bytes, false, budget).unwrap().unwrap();
        assert_eq!((rebuilt.image.width, rebuilt.image.height), (2, 2));
        assert_eq!(rebuilt.bytes, bytes, "the decoded cache is rebuilt from the unchanged file");
        assert!(
            ReloadedFile::read_changed("resource.update", "image.png", &source, &bytes, true, budget).unwrap().is_none(),
            "an already-decoded unchanged image remains a no-op"
        );

        let small_budget = bytes.len() as u64 - 1;
        assert!(
            ReloadedFile::read_changed("resource.update", "image.png", &source, &bytes, true, small_budget).unwrap().is_none(),
            "the cached image stays a no-op below the budget needed to read its file into memory"
        );
        assert!(
            ReloadedFile::read_changed("resource.update", "image.png", &source, &bytes, false, small_budget).is_err(),
            "rebuilding a missing cache still requires a budgeted read"
        );
        let changed = texturecraft_formats::gray16_png(4, 4, [0.75; 16].into_iter()).unwrap();
        std::fs::write(&path, &changed).unwrap();
        assert!(
            ReloadedFile::read_changed("resource.update", "image.png", &source, &bytes, true, changed.len() as u64 - 1).is_err(),
            "a changed file still requires a budgeted read"
        );

        std::fs::remove_file(path).unwrap();
    }
}
