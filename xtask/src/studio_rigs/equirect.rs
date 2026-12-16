//! The map's texel grid: a direction and a solid angle per texel, and the blur used for gloss and halation

use super::vec3::Vec3;
use std::f64::consts::{PI, TAU};

/// The blur works on texel blocks this wide
const BLUR_BLOCK: usize = 4;

/// A `w` x `h` equirectangular map, row by row from the top
pub struct Equirect {
    pub w: usize,
    pub h: usize,
    pub dirs: Vec<Vec3>,
    pub solid_angle: Vec<f64>,
}

impl Equirect {
    /// Column 0 starts at the map's back (azimuth -180°), row 0 at the zenith; `w` and `h` are multiples of 4
    pub fn new(w: usize, h: usize) -> Equirect {
        let mut dirs = Vec::with_capacity(w * h);
        let mut solid_angle = Vec::with_capacity(w * h);
        for row in 0..h {
            let theta = (row as f64 + 0.5) / h as f64 * PI;
            for col in 0..w {
                let phi = ((col as f64 + 0.5) / w as f64 - 0.5) * TAU;
                dirs.push([theta.sin() * phi.sin(), theta.cos(), -theta.sin() * phi.cos()]);
                solid_angle.push(PI / h as f64 * (TAU / w as f64) * theta.sin());
            }
        }
        Equirect { w, h, dirs, solid_angle }
    }

    /// One texel's angular size (radians)
    pub fn texel(&self) -> f64 {
        PI / self.h as f64
    }

    /// Elevation of texel `i` (degrees)
    pub fn elevation(&self, i: usize) -> f64 {
        self.dirs[i][1].clamp(-1.0, 1.0).asin().to_degrees()
    }

    /// Approximate Gaussian blur (`sigma_deg` across, `stretch_y` times that down): separable on 4x4 blocks, wraps in x, held at the poles
    pub fn blur(&self, img: &[Vec3], sigma_deg: f64, stretch_y: f64) -> Vec<Vec3> {
        let (w, h) = (self.w / BLUR_BLOCK, self.h / BLUR_BLOCK);
        let mut small = vec![[0.0; 3]; w * h];
        for row in 0..self.h {
            for col in 0..self.w {
                let (p, s) = (img[row * self.w + col], &mut small[(row / BLUR_BLOCK) * w + col / BLUR_BLOCK]);
                for c in 0..3 {
                    s[c] += p[c] / (BLUR_BLOCK * BLUR_BLOCK) as f64;
                }
            }
        }

        let sigma = sigma_deg / 180.0 * h as f64;
        let across = kernel(sigma);
        let mut wide = vec![[0.0; 3]; w * h];
        for row in 0..h {
            for col in 0..w {
                let out = &mut wide[row * w + col];
                for &(offset, weight) in &across {
                    let from = small[row * w + (col as isize - offset).rem_euclid(w as isize) as usize];
                    for c in 0..3 {
                        out[c] += weight * from[c];
                    }
                }
            }
        }
        let down = kernel(sigma * stretch_y);
        let mut tall = vec![[0.0; 3]; w * h];
        for row in 0..h {
            for col in 0..w {
                let out = &mut tall[row * w + col];
                for &(offset, weight) in &down {
                    let from = wide[(row as isize + offset).clamp(0, h as isize - 1) as usize * w + col];
                    for c in 0..3 {
                        out[c] += weight * from[c];
                    }
                }
            }
        }
        (0..self.w * self.h).map(|i| tall[(i / self.w / BLUR_BLOCK) * w + (i % self.w) / BLUR_BLOCK]).collect()
    }
}

/// Normalised Gaussian taps (offset, weight) out to 3 sigma and one more
fn kernel(sigma: f64) -> Vec<(isize, f64)> {
    let reach = (3.0 * sigma) as isize + 1;
    let taps: Vec<(isize, f64)> = (-reach..=reach).map(|k| (k, (-0.5 * (k as f64 / sigma.max(1e-3)).powi(2)).exp())).collect();
    let sum: f64 = taps.iter().map(|t| t.1).sum();
    taps.into_iter().map(|(k, g)| (k, g / sum)).collect()
}
