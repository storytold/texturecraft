//! Shelf preview work submitted to [`crate::preview_worker::PreviewWorker`]

use egui::ColorImage;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use texturecraft_engine::composite_device::CompositeDevice;

use crate::mask_preview_image::mask_preview_image;
use crate::material_preview_image::material_preview_image;
use crate::orb_shape::OrbShape;
use crate::preview_image::image_environment_image;
use crate::shelf_preview::ShelfPreview;

/// Render `preview` at `size_px²`; the answer comes back under `key`
pub struct PreviewRequest {
    pub key: String,
    pub preview: ShelfPreview,
    pub size_px: usize,
    /// A hover preview: the worker renders the newest of these before anything else
    // The web renders each request at once, so nothing is reordered there
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub hover: bool,
}

impl PreviewRequest {
    /// Render the asset, baking the orb on first use for smart masks, generators and smart materials, reading a starter environment's file
    /// Unknown assets and failed bakes return None
    pub(super) fn render(
        &self,
        shape: &mut OrbShape,
        device: impl FnOnce() -> Option<Arc<dyn CompositeDevice>>,
        cancel: Option<&AtomicBool>,
    ) -> Option<ColorImage> {
        match &self.preview {
            ShelfPreview::SmartMask(id) => Some(mask_preview_image(self.size_px, &shape.get()?.mask(id, self.size_px)?)),
            ShelfPreview::Generator(kind) => Some(mask_preview_image(self.size_px, &shape.get()?.generator(*kind, self.size_px)?)),
            ShelfPreview::Curvature { mode, solo } => {
                let generator = ShelfPreview::curvature_generator(*mode, *solo);
                Some(mask_preview_image(self.size_px, &shape.get()?.generator_of(generator, self.size_px)?))
            }
            ShelfPreview::GeneratorSet { generator, images } => {
                Some(mask_preview_image(self.size_px, &shape.get()?.generator_reading(generator.as_ref().clone(), images, self.size_px)?))
            }
            ShelfPreview::Filter(id) => crate::shelf_preview::filter_image(id, self.size_px, device().as_deref(), cancel),
            ShelfPreview::SmartMaterial(id) => {
                let orb = shape.get()?;
                orb.set_composite_device(device());
                match orb.material_with_cancel(id, self.size_px, cancel) {
                    Ok(pixels) => Some(material_preview_image(self.size_px, &pixels?)),
                    Err(error) => {
                        if !cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
                            crate::preview_device::report_error(id, &error);
                        }

                        None
                    }
                }
            }
            ShelfPreview::StarterEnvironment { entry, dir } => {
                let image = texturecraft_engine::starter_environment_loader::load(dir, entry).ok()?;
                Some(image_environment_image(&image, self.size_px))
            }
            preview => preview.image(self.size_px),
        }
    }
}

#[cfg(test)]
mod tests {
    use texturecraft_engine::core::starter_environment::STARTER_ENVIRONMENTS;

    use super::*;

    /// Swatch size of the test's renders: the 2:1 panorama fills rows 4 to 12
    const SIZE: usize = 16;

    #[test]
    fn a_starter_environment_preview_shows_its_file_and_none_without_it() {
        let folder = tempfile::tempdir().unwrap();
        let entry = &STARTER_ENVIRONMENTS[0];
        let request = PreviewRequest {
            key: "starter".into(),
            preview: ShelfPreview::StarterEnvironment { entry, dir: folder.path().into() },
            size_px: SIZE,
            hover: false,
        };
        assert!(request.render(&mut OrbShape::default(), || None, None).is_none(), "no file, no picture");

        std::fs::create_dir_all(folder.path().join("environments")).unwrap();
        let sky = image::Rgb32FImage::from_fn(64, 32, |_, y| image::Rgb([if y < 16 { 10.0 } else { 0.05 }; 3]));
        image::DynamicImage::ImageRgb32F(sky).save_with_format(folder.path().join("environments").join(entry.file_name), image::ImageFormat::Hdr).unwrap();
        let picture = request.render(&mut OrbShape::default(), || None, None).unwrap();

        let red = |row: usize| picture.pixels[row * SIZE + SIZE / 2].r();
        assert!(red(5) > red(10), "the bright upper half of the file is the bright half of the swatch: {} vs {}", red(5), red(10));
        assert_eq!(picture.pixels[0].a(), 0, "above the panorama stays transparent");
    }
}
