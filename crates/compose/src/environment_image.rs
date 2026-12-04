//! The image an image-based viewport environment shows: an imported resource or a loaded starter environment

use std::sync::Arc;

use texturecraft_core::project::DisplaySettings;

use crate::starter_registry::StarterRegistry;
use crate::store::{ImageRes, ImageStore};

/// The image `display`'s environment shows: an imported resource from `images`, else a loaded starter environment, else none (drawn in code)
pub fn resolve(display: &DisplaySettings, images: &ImageStore) -> Option<Arc<ImageRes>> {
    match display.environment_resource() {
        Some(name) => images.get(name).cloned(),
        None => StarterRegistry::global().get(&display.environment),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment_sh::EnvironmentSh;

    // Starter environments registered in the process-wide registry by this binary's tests: Skylit Garage only

    /// Environment Lighting reads a loaded starter environment's own image, not the drawn environment standing in for it
    #[test]
    fn starter_image_drives_filter_sh() {
        let display = DisplaySettings { environment: "Skylit Garage".into(), ..Default::default() };
        let blue_sky = Arc::new(ImageRes::new(2, 1, vec![[0.0, 0.0, 5.0, 1.0]; 2], false));
        StarterRegistry::global().register(&display.environment, blue_sky);

        let ambient = EnvironmentSh::of(&display, &ImageStore::new()).coefficients()[0];

        assert!(ambient[2] > 0.0 && ambient[0] == 0.0, "{ambient:?}");
    }
}
