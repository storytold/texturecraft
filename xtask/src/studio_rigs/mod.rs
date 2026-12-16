//! `cargo xtask studio-rigs <dir> [rig ...]`: our own studio light rigs as 4096x2048 Radiance `.hdr` maps
//!
//! Each rig is a small scene ray-traced from the ball's position (metres, ball at the origin)
//! - real-size softboxes, strips, octas, a ring light, a window grid, a curved gradient scrim, a fresnel spot or a beauty dish
//! - bounce cards, a dark studio floor the lights actually light, or a fabric light tent lit from outside
//! - a near-black void around them and a faint lens halation, like a photographed studio map
//!
//! The layouts are in `rigs.json` beside this file. Every map is scaled so a white Lambert ball's brightest side gets the
//! rig's `exposure`, so all of them sit at one brightness; the output is the same on every run and machine. The app reads
//! the files from the starter folder like the photographed maps (`texturecraft-core` `starter_environment`)

mod arc_scrim;
mod blackbody;
mod diffuser_texture;
mod emitter;
mod equirect;
mod geometry;
mod hit;
mod lights;
mod panel;
mod panel_shape;
mod sample_set;
mod scene;
mod scrim_band;
mod seeded_random;
mod spec;
mod tent;
mod vec3;

use equirect::Equirect;
use serde_json::{Map, Value};
use spec::Spec;
use vec3::Vec3;

const RIGS_JSON: &str = include_str!("rigs.json");
/// The shipped map size
const MAP_W: usize = 4096;
const MAP_H: usize = 2048;
/// White Lambert peak a rig is scaled to when it sets no `exposure` (about the brightest photographed studio map's)
const DEFAULT_EXPOSURE: f64 = 1.2;
/// Faces are shaped in render units, so the exposure scale is iterated until it moves less than this
const SCALE_SETTLED: f64 = 0.03;
const MAX_PASSES: usize = 4;

pub const USAGE: &str = "studio-rigs <dir> [rig ...]";

/// Writes `<dir>/<rig>_4k.hdr` for the named rigs, or all of them
pub fn run(args: &[&str]) -> Result<(), String> {
    let (dir, names) = args.split_first().ok_or_else(|| format!("usage: cargo xtask {USAGE}"))?;
    let rigs = rigs()?;
    let chosen: Vec<&String> = if names.is_empty() {
        rigs.keys().collect()
    } else {
        names.iter().map(|name| rigs.keys().find(|rig| rig == name).ok_or(format!("unknown rig `{name}`"))).collect::<Result<_, _>>()?
    };
    std::fs::create_dir_all(dir).map_err(|error| format!("{dir}: {error}"))?;

    let grid = Equirect::new(MAP_W, MAP_H);
    for name in chosen {
        let spec = rigs.get(name).and_then(Value::as_object).ok_or(format!("rig `{name}` is not an object"))?;
        let (map, scale, passes) = generate(&Spec::new(spec), &grid);
        let path = std::path::Path::new(dir).join(format!("{name}_4k.hdr"));
        write_hdr(&path, &map, MAP_W, MAP_H)?;
        let peak = map.iter().flat_map(|texel| texel.iter()).fold(0.0_f64, |brightest, value| brightest.max(*value));
        println!("{name}: peak {peak:.1}, scale {scale:.4}, passes {passes}, {}", path.display());
    }

    Ok(())
}

fn rigs() -> Result<Map<String, Value>, String> {
    match serde_json::from_str(RIGS_JSON) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err("rigs.json: not an object".into()),
        Err(error) => Err(format!("rigs.json: {error}")),
    }
}

/// The rig's map at `grid`'s size, its exposure scale and the passes it took
fn generate(spec: &Spec, grid: &Equirect) -> (Vec<Vec3>, f64, usize) {
    let target = spec.number("exposure", DEFAULT_EXPOSURE);
    let mut scale = spec.number("k_start", 1.0);
    let mut passes = 0;
    loop {
        passes += 1;
        let map = scene::halation(spec, grid, &scene::render(spec, grid, scale), scale);
        let settled = target / scene::irradiance_peak(grid, &map);
        let map: Vec<Vec3> = map.into_iter().map(|texel| texel.map(|value| value * settled)).collect();
        if (settled / scale - 1.0).abs() < SCALE_SETTLED || passes == MAX_PASSES {
            return (map, settled, passes);
        }

        scale = settled;
    }
}

/// `rgb` with even 8-bit RGBE mantissas (the encoder's own rounding): longer runs, files a third smaller, at most 0.8% darker
fn even_mantissa(rgb: [f32; 3]) -> [f32; 3] {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    if max <= 0.0 {
        return rgb;
    }

    let step = 2f32.powi(max.log2().floor() as i32 + 1) / 256.0;
    // the largest channel keeps a mantissa of at least 128, so the shared exponent does not change
    rgb.map(|v| (((v / step).trunc() as u32).min(255) & !1) as f32 * step)
}

/// Writes `map` (`w` x `h`, negative light as 0) to `path` as a run-length encoded Radiance file
fn write_hdr(path: &std::path::Path, map: &[Vec3], w: usize, h: usize) -> Result<(), String> {
    let pixels: Vec<image::Rgb<f32>> = map.iter().map(|texel| image::Rgb(even_mantissa(texel.map(|value| value.max(0.0) as f32)))).collect();
    let file = std::fs::File::create(path).map_err(|error| format!("{}: {error}", path.display()))?;
    image::codecs::hdr::HdrEncoder::new(std::io::BufWriter::new(file)).encode(&pixels, w, h).map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use geometry::{CAMERA_ELEVATION_DEG, around_camera};
    use vec3::{dot, mean};

    /// Small maps keep the tests quick; the shapes only get coarser
    const TEST_W: usize = 256;
    const TEST_H: usize = 128;

    fn each_rig(check: impl Fn(&str, &Spec, &Equirect, &[Vec3])) {
        let rigs = rigs().unwrap();
        let grid = Equirect::new(TEST_W, TEST_H);
        for (name, spec) in &rigs {
            let spec = Spec::new(spec.as_object().unwrap());
            let (img, _, _) = generate(&spec, &grid);
            check(name, &spec, &grid, &img);
        }
    }

    /// Every rig's file lights a white ball to the rig's exposure, so switching rigs keeps the model's brightness
    #[test]
    fn exposure_is_normalised() {
        let dir = std::env::temp_dir().join(format!("studio-rigs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        each_rig(|name, spec, grid, img| {
            let path = dir.join(format!("{name}.hdr"));
            write_hdr(&path, img, grid.w, grid.h).unwrap();
            let read: Vec<Vec3> = image::open(&path).unwrap().into_rgb32f().pixels().map(|p| p.0.map(f64::from)).collect();
            let peak = scene::irradiance_peak(grid, &read);
            let target = spec.number("exposure", DEFAULT_EXPOSURE);
            assert!((peak / target - 1.0).abs() < 0.02, "{name}: peak {peak} for {target}");
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Straight behind the ball, as the default camera sees it, the void stays dark: the model stands out from the backdrop
    #[test]
    fn backdrop_behind_the_ball_stays_dark() {
        each_rig(|name, spec, grid, img| {
            if spec.has("tent") {
                return;
            }
            let behind = around_camera(180.0, -CAMERA_ELEVATION_DEG);
            let brightest = img.iter().map(|p| mean(*p)).fold(0.0, f64::max);
            let cone = (0..img.len()).filter(|&i| dot(grid.dirs[i], behind) > 25f64.to_radians().cos() && grid.dirs[i][1] > -0.2);
            let backdrop = cone.map(|i| mean(img[i])).fold(0.0, f64::max);
            assert!(backdrop < 0.05 * brightest, "{name}: backdrop {backdrop} of {brightest}");
        });
    }
}
