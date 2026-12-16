//! A prefiltered environment: its mip chain, the curve that indexes it, its diffuse light and its key light

use texturecraft_compose::environment_key_light::EnvironmentKeyLight;
use texturecraft_core::starter_key_light::StarterKeyLight;

use super::{
    EnvImage, EnvLight, LEGACY_LEVELS, LodCurve, Stop, direction_of, image_levels, lod_scale, prefilter, prefilter_image, prefilter_image_from,
    roughness_to_lod, sh9,
};

/// A prefiltered environment: the mip chain the shaders sample, the curve that indexes it, its diffuse light and its key light
#[derive(Clone, Debug)]
pub struct Prefiltered {
    pub levels: Vec<EnvImage>,
    pub curve: LodCurve,
    /// Diffuse irradiance ([`sh9`]) of what the levels hold, without an extracted key light
    pub sh: [[f32; 3]; 9],
    pub light: EnvLight,
}

impl Prefiltered {
    /// A built-in environment's chain (the filter every project had before environment images)
    pub fn built_in(env: &EnvImage) -> Prefiltered {
        Prefiltered { levels: prefilter(env, LEGACY_LEVELS), curve: LodCurve::Linear, sh: sh9(env), light: EnvLight::Fixed }
    }

    /// An image's chain: unclamped, more levels on the perceptual curve; the browser keeps the drawn filter (too slow without threads). Once `stop` says so, the levels left stay unfiltered
    pub fn image(env: EnvImage, stop: Stop) -> Prefiltered {
        if cfg!(target_arch = "wasm32") {
            return Self::built_in(&env);
        }

        let sh = sh9(&env);
        let levels = image_levels(env.height);
        Prefiltered { levels: prefilter_image(env, levels, stop), curve: LodCurve::Perceptual, sh, light: EnvLight::brightest_side(&sh) }
    }

    /// An image's chain and key light found as `key` says; an extracted light leaves the rough levels and SH, level 0 keeps it for mirrors
    pub fn lit_image(env: EnvImage, key: StarterKeyLight, stop: Stop) -> Prefiltered {
        if cfg!(target_arch = "wasm32") {
            return Self::built_in(&env);
        }

        match key {
            StarterKeyLight::Toward { elevation_deg, azimuth_deg, scale } => {
                Prefiltered { light: EnvLight::Toward { dir: direction_of(elevation_deg, azimuth_deg).to_array(), scale }, ..Self::image(env, stop) }
            }
            StarterKeyLight::FromImage => match EnvironmentKeyLight::extract(env.width, env.height, &env.data) {
                Some((rest, light)) => {
                    let rest = EnvImage { width: env.width, height: env.height, data: rest };
                    let sh = sh9(&rest);
                    let levels = image_levels(env.height);
                    Prefiltered { levels: prefilter_image_from(env, rest, levels, stop), curve: LodCurve::Perceptual, sh, light: EnvLight::Extracted(light) }
                }
                None => Self::image(env, stop),
            },
        }
    }

    /// The value for `Globals.env.y` (see [`lod_scale`])
    pub fn lod_scale(&self) -> f32 {
        lod_scale(self.curve, self.levels.len() as u32)
    }

    /// The level for roughness `rough` (see [`roughness_to_lod`])
    pub fn lod(&self, rough: f32) -> f32 {
        roughness_to_lod(rough, self.curve, self.levels.len() as u32)
    }
}
