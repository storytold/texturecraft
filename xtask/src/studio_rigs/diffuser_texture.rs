//! Faint low-frequency wrinkles and a few soft creases on a diffuser face

use super::seeded_random::SeededRandom;
use std::f64::consts::{PI, TAU};

const WAVES: usize = 6;
const CREASES: usize = 5;
/// Share of the wrinkle amplitude carried by the waves (the creases add the rest)
const WAVE_SHARE: f64 = 0.7;

/// Wrinkles of about +-`amplitude` over a face, fixed per seed
pub struct DiffuserTexture {
    amplitude: f64,
    /// Wavelength (m), angle, phase, weight
    waves: Vec<[f64; 4]>,
    norm: f64,
    /// Centre x, centre y, angle, half length (m), strength, half width (m)
    creases: Vec<[f64; 6]>,
}

impl DiffuserTexture {
    /// `scale` stretches the pattern to the face's size (m)
    pub fn new(seed: u64, amplitude: f64, scale: f64) -> DiffuserTexture {
        let mut rng = SeededRandom::new(seed);
        let waves: Vec<[f64; 4]> =
            (0..WAVES).map(|_| [rng.uniform(0.18, 0.7) * scale, rng.uniform(0.0, PI), rng.uniform(0.0, TAU), rng.uniform(0.5, 1.0)]).collect();
        let norm = (0.5 * waves.iter().map(|w| w[3] * w[3]).sum::<f64>()).sqrt();
        let creases = (0..CREASES)
            .map(|_| {
                let (x, y) = (rng.uniform(-0.6, 0.6) * scale, rng.uniform(-0.6, 0.6) * scale);
                let angle = rng.uniform(0.0, PI);
                let half_length = rng.uniform(0.15, 0.45) * scale;
                let strength = rng.sign() * rng.uniform(0.6, 1.2);
                [x, y, angle, half_length, strength, rng.uniform(0.006, 0.014) * scale]
            })
            .collect();
        DiffuserTexture { amplitude, waves, norm, creases }
    }

    /// The relative change of radiance at face point (`x`, `y`) in metres
    pub fn at(&self, x: f64, y: f64) -> f64 {
        if self.amplitude <= 0.0 {
            return 0.0;
        }

        let waves: f64 = self.waves.iter().map(|&[lam, ang, phase, w]| w * (TAU * (x * ang.cos() + y * ang.sin()) / lam + phase).sin()).sum();
        let creases: f64 = self
            .creases
            .iter()
            .map(|&[cx, cy, ang, half_length, strength, half_width]| {
                let (dx, dy) = (x - cx, y - cy);
                let across = dx * ang.sin() - dy * ang.cos();
                let along = dx * ang.cos() + dy * ang.sin();
                strength * (-(across / half_width).powi(2)).exp() * (-(along / half_length).powi(2)).exp()
            })
            .sum();
        self.amplitude * (WAVE_SHARE * waves / self.norm + creases)
    }
}
