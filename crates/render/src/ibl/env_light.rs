//! Where an environment's key light comes from, and the light the shaders get from it

use texturecraft_compose::environment_key_light::EnvironmentKeyLight;
use texturecraft_geom::glam::Vec3;

use super::PLAIN_KEY_LIGHT;

/// Where an environment's key light (the one that casts shadows) comes from
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EnvLight {
    /// The display's fixed light, as before environment images
    Fixed,
    /// Pulled out of the image: always on, since the image no longer holds its energy
    Extracted(EnvironmentKeyLight),
    /// The display's light turned toward `dir` (environment space), its strength times `scale`
    Toward { dir: [f32; 3], scale: f32 },
}

/// An image lights from its brightest side only when the side stands out by this much (first SH band over the constant one)
const MIN_SIDEDNESS: f32 = 0.1;

fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

impl EnvLight {
    /// `Globals.light` (before the environment's turn) and `Globals.key_light` from the display's `light` (environment space, w 0 = off)
    pub fn key_light(&self, light: [f32; 4]) -> ([f32; 4], [f32; 4]) {
        match *self {
            EnvLight::Extracted(k) => {
                let strength = luminance(k.irradiance).max(1e-6);
                let [r, g, b] = k.irradiance.map(|v| v / strength);
                ([k.dir[0], k.dir[1], k.dir[2], strength], [r, g, b, k.spread])
            }
            _ if light[3] <= 0.0 => (light, PLAIN_KEY_LIGHT),
            EnvLight::Toward { dir: [x, y, z], scale } => ([x, y, z, light[3] * scale], PLAIN_KEY_LIGHT),
            EnvLight::Fixed => (light, PLAIN_KEY_LIGHT),
        }
    }

    /// Toward the brightest side of the diffuse light `sh`, or the fixed light when no side stands out
    pub(super) fn brightest_side(sh: &[[f32; 3]; 9]) -> EnvLight {
        let band = Vec3::new(luminance(sh[3]), luminance(sh[1]), luminance(sh[2]));
        if band.length() < MIN_SIDEDNESS * luminance(sh[0]) {
            return EnvLight::Fixed;
        }

        EnvLight::Toward { dir: band.normalize().to_array(), scale: 1.0 }
    }
}
