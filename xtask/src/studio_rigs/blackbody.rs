//! Light colour from a colour temperature

use super::vec3::Vec3;

/// sRGB-linear from CIE XYZ (D65)
const XYZ_TO_RGB: [[f64; 3]; 3] = [[3.2406, -1.5372, -0.4986], [-0.9689, 1.8758, 0.0415], [0.0557, -0.2040, 1.0570]];
/// Second radiation constant c2 = hc/k (m K)
const SECOND_RADIATION_CONSTANT: f64 = 1.4388e-2;
/// Temperature that counts as white
const WHITE_KELVIN: f64 = 6000.0;

/// CIE 1931 colour matching functions, the multi-lobe Gaussian fit of Wyman, Sloan and Shirley (2013)
fn matching(lam: f64) -> Vec3 {
    let g = |mu: f64, s1: f64, s2: f64| (-0.5 * ((lam - mu) / if lam < mu { s1 } else { s2 }).powi(2)).exp();
    let x = 1.056 * g(599.8, 37.9, 31.0) + 0.362 * g(442.0, 16.0, 26.7) - 0.065 * g(501.1, 20.4, 26.2);
    let y = 0.821 * g(568.8, 46.9, 40.5) + 0.286 * g(530.9, 16.3, 31.1);
    let z = 1.217 * g(437.0, 11.8, 36.0) + 0.681 * g(459.0, 26.0, 13.8);
    [x, y, z]
}

/// Linear RGB of a blackbody at `kelvin`, summed over 380..780 nm in 5 nm steps
fn blackbody_rgb(kelvin: f64) -> Vec3 {
    let mut xyz = [0.0; 3];
    for step in 0..=80 {
        let lam = 380.0 + 5.0 * f64::from(step);
        let metres = lam * 1e-9;
        let planck = 1.0 / (metres.powi(5) * ((SECOND_RADIATION_CONSTANT / (metres * kelvin)).exp() - 1.0));
        let m = matching(lam);
        for c in 0..3 {
            xyz[c] += planck * m[c];
        }
    }
    XYZ_TO_RGB.map(|row| row[0] * xyz[0] + row[1] * xyz[1] + row[2] * xyz[2])
}

/// Tint of a blackbody at `kelvin` relative to a white one, brightest channel 1
pub fn kelvin(kelvin: f64) -> Vec3 {
    let (c, white) = (blackbody_rgb(kelvin), blackbody_rgb(WHITE_KELVIN));
    let rel = [c[0] / white[0], c[1] / white[1], c[2] / white[2]];
    let max = rel[0].max(rel[1]).max(rel[2]);
    rel.map(|v| v / max)
}
