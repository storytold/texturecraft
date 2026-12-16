//! An environment ready to upload: its prefiltered levels packed as the GPU texture's texels

use texturecraft_compose::ImageRes;
use texturecraft_compose::environment_sky;
use texturecraft_core::starter_environment::StarterEnvironment;
use texturecraft_core::starter_key_light::StarterKeyLight;

use std::sync::atomic::{AtomicBool, Ordering};

use super::{EnvImage, EnvLight, LodCurve, MAX_BACKDROP_WIDTH, MAX_IMPORT_WIDTH, MIN_IMPORT_HEIGHT, MIN_IMPORT_WIDTH, NEVER, Prefiltered, Stop, environment};

/// An environment ready to upload: what [`Prefiltered`] holds, with each level packed as the GPU texture's f16 RGBA texels
#[derive(Clone, Debug)]
pub struct PreparedEnvironment {
    /// The environment's name (a starter or built-in one, or `resource:<name>`)
    pub name: String,
    /// Whether the levels come from an image rather than a built-in environment drawn in code
    pub is_image: bool,
    /// Each level's width, height and texels, finest first: the backdrop levels, then the lighting chain
    pub levels: Vec<(u32, u32, Vec<u8>)>,
    /// How many of the finest levels only the background reads (1 for an image larger than [`MAX_IMPORT_WIDTH`] that halves to its lighting source, else 0); lighting reads the levels after them
    pub backdrop_levels: u32,
    pub curve: LodCurve,
    pub sh: [[f32; 3]; 9],
    pub light: EnvLight,
}

impl PreparedEnvironment {
    /// Filters environment `name`: `image` when it holds a usable one (an import or a starter file), else the built-in of that name
    pub fn new(name: &str, image: Option<&ImageRes>) -> PreparedEnvironment {
        Self::filter(name, image, NEVER)
    }

    /// [`PreparedEnvironment::new`] on a worker: None once `stop` has said true (the levels are not all filtered then), even if it says false again later
    pub fn new_unless(name: &str, image: Option<&ImageRes>, stop: Stop) -> Option<PreparedEnvironment> {
        let stopped = AtomicBool::new(false);
        let latched = || {
            if !stopped.load(Ordering::Relaxed) && stop() {
                stopped.store(true, Ordering::Relaxed);
            }
            stopped.load(Ordering::Relaxed)
        };
        let prepared = Self::filter(name, image, &latched);
        (!stopped.into_inner()).then_some(prepared)
    }

    fn filter(name: &str, image: Option<&ImageRes>, stop: Stop) -> PreparedEnvironment {
        let imported = image.and_then(|image| Some((image, EnvImage::from_rgba(image.width, image.height, &image.rgba, image.srgb)?)));
        let is_image = imported.is_some();
        let (source, filtered) = match imported {
            Some((image, env)) => {
                (Some(image), Prefiltered::lit_image(env, StarterEnvironment::find(name).map_or(StarterKeyLight::FromImage, |entry| entry.key_light), stop))
            }
            None => (None, Prefiltered::built_in(&environment(name, environment_sky::VIEWPORT_WIDTH))),
        };

        // Each full-precision level is dropped once packed
        let chain: Vec<_> = filtered.levels.into_iter().map(|level| (level.width, level.height, pack(level.data.iter().copied()))).collect();

        // Packed last and straight from the source, so the backdrop never sits beside the filter's levels at full precision
        let backdrop = source.and_then(packed_backdrop);

        PreparedEnvironment {
            name: name.to_owned(),
            is_image,
            backdrop_levels: u32::from(backdrop.is_some()),
            levels: backdrop.into_iter().chain(chain).collect(),
            curve: filtered.curve,
            sh: filtered.sh,
            light: filtered.light,
        }
    }
}

/// The backdrop level above the lighting source [`EnvImage::from_rgba`] keeps of `image`: its texels up to [`MAX_BACKDROP_WIDTH`] wide, packed; none when that source is the whole image, for a sliver and in the browser
fn packed_backdrop(image: &ImageRes) -> Option<(u32, u32, Vec<u8>)> {
    let (width, height) = (image.width, image.height);
    if cfg!(target_arch = "wasm32") || (width <= MAX_IMPORT_WIDTH && height <= MAX_IMPORT_WIDTH) {
        return None;
    }

    // A sliver the minimum size stretched is not a halving of what `from_rgba` keeps
    let halves_to_lighting = |width: u32, height: u32| width / 2 >= MIN_IMPORT_WIDTH && height / 2 >= MIN_IMPORT_HEIGHT;

    // Within the backdrop width the source texels are packed as they are, without a full-precision copy
    if width <= MAX_BACKDROP_WIDTH && height <= MAX_BACKDROP_WIDTH {
        let linear_rgb = |pixel: &[f32; 4]| std::array::from_fn(|component| environment_sky::environment_linear(pixel[component], image.srgb));
        return halves_to_lighting(width, height).then(|| (width, height, pack(image.rgba.iter().map(linear_rgb))));
    }

    let reduced = EnvImage::from_pixels(width, height, &image.rgba, image.srgb, MAX_BACKDROP_WIDTH)?;
    let above_lighting = reduced.width > MAX_IMPORT_WIDTH || reduced.height > MAX_IMPORT_WIDTH;
    (above_lighting && halves_to_lighting(reduced.width, reduced.height)).then(|| (reduced.width, reduced.height, pack(reduced.data.iter().copied())))
}

/// `texels` as f16 RGBA with alpha 1
fn pack(texels: impl Iterator<Item = [f32; 3]>) -> Vec<u8> {
    texels.flat_map(|[r, g, b]| [r, g, b, 1.0]).flat_map(|v| half::f16::from_f32(v).to_le_bytes()).collect()
}
