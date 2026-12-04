//! The dominant light of an environment image (a sun, a lamp, a hard studio light) pulled out as one directional light, so it can cast
//! shadows and its energy does not also blur into the rough reflections

use crate::environment_sky::dir_of;
use texturecraft_geom::glam::{DVec3, Vec3};

/// Texels further than this from the brightest one stay in the image (a sun disc and its glow fit inside)
const CONE_DEG: f32 = 8.0;
/// A peak dimmer than this (linear luminance) is no light worth a shadow
const MIN_PEAK: f32 = 50.0;
/// The light must carry at least this share of the image's energy, else the image is lit evenly enough as it is
const MIN_SHARE: f64 = 0.15;
/// Smallest angular spread, so an extracted light always reads as one in the shaders (spread 0 = no extracted light)
pub const MIN_SPREAD: f32 = 1e-4;
/// A texel gives the light only what is over the threshold: at least this share of the peak's luminance
const THRESHOLD_SHARE_OF_PEAK: f32 = 0.01;
/// The threshold is also at least this many times the image's mean luminance, so an evenly bright sky gives nothing
const THRESHOLD_TIMES_MEAN: f32 = 8.0;
/// The lowest threshold, linear luminance
const MIN_THRESHOLD: f32 = 4.0;

/// A light pulled out of an environment image
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvironmentKeyLight {
    /// Unit direction to the light, in environment space ([`dir_of`])
    pub dir: [f32; 3],
    /// Irradiance it gives a surface facing it, linear RGB
    pub irradiance: [f32; 3],
    /// Energy-weighted RMS angle of the texels it came from, radians (at least [`MIN_SPREAD`])
    pub spread: f32,
}

fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

impl EnvironmentKeyLight {
    /// The light in the equirect image `width` x `height` (`texels` row-major, linear RGB) and the image without it; None when no light stands out
    pub fn extract(width: u32, height: u32, texels: &[[f32; 3]]) -> Option<(Vec<[f32; 3]>, EnvironmentKeyLight)> {
        let (w, h) = (width as usize, height as usize);
        if w == 0 || h == 0 || texels.len() != w * h {
            return None;
        }

        let solid_angle =
            |y: usize| (std::f64::consts::TAU / w as f64) * (std::f64::consts::PI / h as f64) * (std::f64::consts::PI * (y as f64 + 0.5) / h as f64).sin();
        let texel_dir = |i: usize| dir_of(((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32);

        let mut total = 0.0f64;
        let mut sum = 0.0f64;
        let mut peak = (0.0f32, 0usize);
        for (i, c) in texels.iter().enumerate() {
            let l = luminance(*c);
            if !l.is_finite() {
                continue;
            }

            total += f64::from(l) * solid_angle(i / w);
            sum += f64::from(l);
            if l > peak.0 {
                peak = (l, i);
            }
        }
        if peak.0 < MIN_PEAK {
            return None;
        }

        // Near the brightest texel, every texel above the threshold gives what is over it to the light
        let mean = (sum / texels.len() as f64) as f32;
        let threshold = (peak.0 * THRESHOLD_SHARE_OF_PEAK).max(THRESHOLD_TIMES_MEAN * mean).max(MIN_THRESHOLD);
        let peak_dir = texel_dir(peak.1);
        let cos_cone = CONE_DEG.to_radians().cos();

        let mut rest = texels.to_vec();
        let mut irradiance = DVec3::ZERO;
        let mut weighted_dir = DVec3::ZERO;
        let mut taken = Vec::new();
        for (i, c) in texels.iter().enumerate() {
            let l = luminance(*c);
            if !(l > threshold && l.is_finite()) {
                continue;
            }

            let d = texel_dir(i);
            if d.dot(peak_dir) < cos_cone {
                continue;
            }

            let keep = threshold / l;
            let excess = Vec3::from(*c) * (1.0 - keep);
            let energy = f64::from(luminance(excess.to_array())) * solid_angle(i / w);
            irradiance += excess.as_dvec3() * solid_angle(i / w);
            weighted_dir += d.as_dvec3() * energy;
            taken.push((d, energy));
            rest[i] = (Vec3::from(*c) * keep).to_array();
        }
        let energy = luminance(irradiance.as_vec3().to_array()) as f64;
        if energy < MIN_SHARE * total {
            return None;
        }

        let dir = weighted_dir.as_vec3().normalize_or_zero();
        let spread = (taken.iter().map(|(d, e)| f64::from(d.dot(dir).clamp(-1.0, 1.0).acos()).powi(2) * e).sum::<f64>() / energy).sqrt() as f32;
        Some((rest, EnvironmentKeyLight { dir: dir.to_array(), irradiance: irradiance.as_vec3().to_array(), spread: spread.max(MIN_SPREAD) }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment_sky::uv_of;

    const W: u32 = 256;
    const H: u32 = 128;

    fn sky(radiance: f32) -> Vec<[f32; 3]> {
        vec![[radiance; 3]; (W * H) as usize]
    }

    /// Irradiance-weighted energy of the whole image (luminance times solid angle)
    fn energy(texels: &[[f32; 3]]) -> f64 {
        texels
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let y = i / W as usize;
                f64::from(luminance(*c))
                    * (std::f64::consts::TAU / f64::from(W))
                    * (std::f64::consts::PI / f64::from(H))
                    * (std::f64::consts::PI * (y as f64 + 0.5) / f64::from(H)).sin()
            })
            .sum()
    }

    /// A 3x3 texel sun of `radiance` toward `dir` in a dim sky
    fn with_sun(dir: Vec3, radiance: f32) -> Vec<[f32; 3]> {
        let mut texels = sky(0.5);
        let uv = uv_of(dir.normalize());
        let (cx, cy) = ((uv.x * W as f32) as i64, (uv.y * H as f32) as i64);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (x, y) = ((cx + dx).rem_euclid(i64::from(W)), (cy + dy).clamp(0, i64::from(H) - 1));
                texels[(y * i64::from(W) + x) as usize] = [radiance, radiance * 0.9, radiance * 0.7];
            }
        }
        texels
    }

    #[test]
    fn extracts_a_sun_and_conserves_energy() {
        let toward = Vec3::new(0.3, 0.6, -0.7).normalize();
        let texels = with_sun(toward, 20_000.0);
        let (rest, light) = EnvironmentKeyLight::extract(W, H, &texels).expect("a sun stands out");

        assert!(Vec3::from(light.dir).dot(toward) > 0.995, "light toward {:?}, sun toward {toward:?}", light.dir);
        assert!(light.irradiance[0] > light.irradiance[2], "the warm sun stays warm");
        let moved = f64::from(luminance(light.irradiance));
        let (before, after) = (energy(&texels), energy(&rest));
        assert!(((after + moved) / before - 1.0).abs() < 1e-3, "energy before {before}, after {after} + light {moved}");
        assert!(after < before * 0.5, "most of the energy left the image");
    }

    #[test]
    fn no_light_in_an_even_sky() {
        assert_eq!(EnvironmentKeyLight::extract(W, H, &sky(3.0)), None);

        // A small bright spot carrying a sliver of a bright sky's energy is no key light either
        let mut texels = sky(200.0);
        texels[(H / 3 * W + 10) as usize] = [400.0; 3];
        assert_eq!(EnvironmentKeyLight::extract(W, H, &texels), None);
    }

    #[test]
    fn hostile_images_give_no_light() {
        assert_eq!(EnvironmentKeyLight::extract(0, 0, &[]), None);
        assert_eq!(EnvironmentKeyLight::extract(W, H, &[[1.0; 3]; 3]), None);
        let mut texels = with_sun(Vec3::Y, 20_000.0);
        texels[5] = [f32::NAN, f32::INFINITY, 1.0];
        let (_, light) = EnvironmentKeyLight::extract(W, H, &texels).expect("a sun stands out");
        assert!(light.irradiance.iter().all(|v| v.is_finite()));
    }
}
