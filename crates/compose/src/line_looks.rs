//! Checker, Stripes, Halftone dots, Wave scales, Gradient and Round gradient: squares, lines, dots and ramps laid whole in each repeat, so each still tiles

use std::f32::consts::TAU;

use texturecraft_core::{FULL_TURN_DEGREES, HalftoneTone, RampDirection};
use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::pattern_look::{lattice_cell, lattice_feature};
use crate::tile_looks::{soft_step, times};

/// Halftone dots: the lightest dot's radius (of the dot spacing), so even the lightest tone leaves a speck
const SMALLEST_DOT: f32 = 0.008;

/// Halftone dots' cloudy tone: the first layer's cycles per repeat, its layers (each twice as fine, half as strong), how far the sum spreads around mid grey and the seed step between layers
const CLOUDY_CYCLES: u32 = 3;
const CLOUDY_LAYERS: u32 = 3;
const CLOUDY_GAIN: f32 = 2.2;
const CLOUDY_SEED_STRIDE: u32 = 31;

/// Wave scales: the rows' spacing (four rows per repeat), a scale's radius and how many rows either side can reach a point
const SCALE_ROW: f32 = 0.25;
const SCALE_RADIUS: f32 = 0.5;
const SCALE_ROWS_REACHING: i32 = 2;

/// Wave scales: the width of the ramps drawing the lines and rims (wider than the narrowest ramp the GPU and the CPU agree on), and the scales' light and dark tones
const SCALE_EDGE: f32 = 0.02;
const SCALE_LIGHT: f32 = 0.92;
const SCALE_DARK: f32 = 0.12;

/// How far into its repeat `x` lies, 0 up to 1
fn fraction(x: f32) -> f32 {
    x - x.floor()
}

/// 0 up to `at`, rising to 1 across `width`
fn ramp(x: f32, at: f32, width: f32) -> f32 {
    ((x - at) / width).clamp(0.0, 1.0)
}

/// Checker at `point` (in repeats): two squares each way per repeat, the dark ones `dark`, each light one's grey off white by up to `variation`
pub(crate) fn checker(point: Vec2, variation: f32, dark: f32, seed: u32, period: Option<u32>) -> f32 {
    let (ix, _) = lattice_cell(point.x * 2.0);
    let (iy, _) = lattice_cell(point.y * 2.0);
    if ix.wrapping_add(iy).rem_euclid(2) != 0 {
        return dark;
    }

    if variation <= 0.0 {
        return 1.0;
    }

    let squares = times(period, 2);
    let [grey, _, _] = lattice_feature([ix, iy], seed, [squares, squares], 0);
    1.0 + (grey - 1.0) * variation
}

/// Stripes at `point` (in repeats): a light stripe `width` of each repeat, its edges `softness` wide, moved `slant` repeats across per repeat down
pub(crate) fn stripes(point: Vec2, width: f32, softness: f32, slant: i32) -> f32 {
    let along = fraction(point.x + slant as f32 * point.y);
    let half = width * 0.5;
    let inside = half - (fraction(along - half + 0.5) - 0.5).abs();
    soft_step(inside, softness)
}

/// Halftone dots at `point` (in repeats): `dots` × `dots` round dots per repeat, each as large as its tone up to `size` of the spacing; a dot reaching past its square still draws whole
pub(crate) fn halftone_dots(point: Vec2, dots: u32, size: f32, tone: HalftoneTone, seed: u32, period: Option<u32>) -> f32 {
    let count = dots as f32;
    let (ix, fx) = lattice_cell(point.x * count);
    let (iy, fy) = lattice_cell(point.y * count);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let dot = [ix.wrapping_add(dx) as f32, iy.wrapping_add(dy) as f32];
            let radius = SMALLEST_DOT + (size - SMALLEST_DOT) * dot_tone(dot, dots, tone, seed, period);
            let (ox, oy) = (fx - dx as f32 - 0.5, fy - dy as f32 - 0.5);
            if ox * ox + oy * oy - radius * radius < 0.0 {
                return 1.0;
            }
        }
    }

    0.0
}

/// The 0..1 tone of the dot `dot` (its lattice position) of a grid `dots` to a repeat
fn dot_tone(dot: [f32; 2], dots: u32, tone: HalftoneTone, seed: u32, period: Option<u32>) -> f32 {
    let count = dots as f32;
    let down = dot[1].rem_euclid(count) / count + 0.5 / count;
    match tone {
        HalftoneTone::Ramp => down,
        HalftoneTone::Mirrored => (down * 2.0 - 1.0).abs(),
        HalftoneTone::Cloudy => {
            let (mut sum, mut amplitude, mut total) = (0.0, 1.0, 0.0);
            for layer in 0..CLOUDY_LAYERS {
                let cycles = CLOUDY_CYCLES << layer;
                let per_dot = cycles as f32 / count;
                let periods = times(period, cycles);
                let at = [dot[0] * per_dot, dot[1] * per_dot];
                sum += amplitude * (noise::tiled_gradient_by_axis(at, [periods, periods], seed.wrapping_add(layer * CLOUDY_SEED_STRIDE)) - 0.5);
                total += amplitude;
                amplitude *= 0.5;
            }
            (sum / total * CLOUDY_GAIN + 0.5).clamp(0.0, 1.0)
        }
    }
}

/// Wave scales at `point` (in repeats): `rings` lines `line` wide in each scale, a dark rim `outline` wide, the tone falling `shade` toward the rim
pub(crate) fn wave_scales(point: Vec2, rings: u32, line: f32, outline: f32, shade: f32) -> f32 {
    let row = (point.y / SCALE_ROW).floor() as i32;

    // The lowest row reaching the point lies over the ones above it
    for offset in (-SCALE_ROWS_REACHING..=SCALE_ROWS_REACHING).rev() {
        let scale_row = row.wrapping_add(offset);
        let shift = if scale_row.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
        let dy = point.y - scale_row as f32 * SCALE_ROW;
        let dx = point.x - ((point.x - shift + 0.5).floor() + shift);
        let reach = (dx * dx + dy * dy).sqrt() / SCALE_RADIUS;
        if reach - 1.0 > 0.0 {
            continue;
        }

        let count = rings as f32;
        let ring = reach * count;
        let to_line = (ring - (ring + 0.5).floor()).abs() / count;
        let lines = ramp(to_line, line * 0.5 / count - SCALE_EDGE * 0.5, SCALE_EDGE);
        let rim = if outline > 0.0 { ramp(1.0 - reach, outline - SCALE_EDGE * 0.5, SCALE_EDGE) } else { 1.0 };
        let light = SCALE_LIGHT * (1.0 - shade * reach * reach);
        return SCALE_DARK + (light - SCALE_DARK) * lines * rim;
    }

    0.0
}

/// Gradient at `point` (in repeats): black to white once per repeat the way `direction` says, or dark-light-dark when `mirror`, bent by `curve`
pub(crate) fn gradient(point: Vec2, direction: RampDirection, mirror: bool, curve: f32) -> f32 {
    let along = fraction(match direction {
        RampDirection::Up | RampDirection::Down => point.y,
        RampDirection::Right | RampDirection::Left => point.x,
    });
    let ramp = match direction {
        _ if mirror => 1.0 - (along * 2.0 - 1.0).abs(),
        RampDirection::Up | RampDirection::Left => 1.0 - along,
        RampDirection::Right | RampDirection::Down => along,
    };
    ramp.powf(curve)
}

/// Round gradient at `point` (in repeats) about `centre` of each repeat: once around it from the seam at `angle` degrees when `around`, else outward to `radius`, black past it
pub(crate) fn round_gradient(point: Vec2, around: bool, centre: Vec2, angle: f32, radius: f32) -> f32 {
    let offset = Vec2::new(fraction(point.x), fraction(point.y)) - centre;
    if around {
        return fraction(offset.y.atan2(offset.x) / TAU - angle / FULL_TURN_DEGREES);
    }

    let reach = offset.length() / radius;
    if reach - 1.0 < 0.0 { reach } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `look` sampled on a side × side grid over `repeats` repeats
    fn grid(side: usize, repeats: u32, look: impl Fn(Vec2, Option<u32>) -> f32) -> Vec<f32> {
        (0..side * side)
            .map(|index| {
                let at = |i: usize| (i as f32 + 0.5) / side as f32 * repeats as f32;
                look(Vec2::new(at(index % side), at(index / side)), Some(repeats))
            })
            .collect()
    }

    fn mean(values: &[f32]) -> f32 {
        values.iter().sum::<f32>() / values.len() as f32
    }

    #[test]
    fn checker_squares_alternate_and_vary_only_when_asked() {
        let plain = grid(64, 2, |p, period| checker(p, 0.0, 0.0, 3, period));
        let varied = grid(64, 2, |p, period| checker(p, 1.0, 0.0, 3, period));

        let lit = plain.iter().filter(|v| **v == 1.0).count();
        assert_eq!(lit * 2, plain.len(), "half the squares are light");
        let greys: std::collections::BTreeSet<u32> = varied.iter().filter(|v| **v > 0.0).map(|v| v.to_bits()).collect();
        assert!(greys.len() > 4, "variation gives the light squares their own greys");
    }

    #[test]
    fn stripes_cover_their_width_at_any_slant() {
        for slant in [-3, 0, 2] {
            let thin = mean(&grid(64, 4, |p, _| stripes(p, 0.25, 0.0, slant)));
            let wide = mean(&grid(64, 4, |p, _| stripes(p, 0.75, 0.0, slant)));
            assert!(wide > thin + 0.4, "slant {slant}: a wider stripe covers more ({thin} then {wide})");
        }
    }

    #[test]
    fn halftone_dots_grow_down_the_ramp_and_merge_whole() {
        let dots = grid(256, 1, |p, period| halftone_dots(p, 8, 0.672, HalftoneTone::Ramp, 0, period));
        let top = mean(&dots[..256 * 64]);
        let bottom = mean(&dots[256 * 192..]);
        assert!(bottom > top + 0.3, "dots grow down the repeat ({top} then {bottom})");

        // Near the bottom corner of a square in row 6 its own dot (radius 0.59) falls short, the larger one below (0.68) reaches
        let crossing = halftone_dots(Vec2::new(0.85 / 8.0, 6.99 / 8.0), 8, 0.72, HalftoneTone::Ramp, 0, Some(1));
        assert_eq!(crossing, 1.0, "the dot below reaches across its square's edge");
    }

    #[test]
    fn cloudy_halftone_tone_differs_dot_to_dot_and_tiles() {
        let tones: Vec<f32> = (0..16).map(|i| dot_tone([i as f32, 3.0], 16, HalftoneTone::Cloudy, 9, Some(1))).collect();
        let spread = tones.iter().cloned().fold(f32::MIN, f32::max) - tones.iter().cloned().fold(f32::MAX, f32::min);
        assert!(spread > 0.2, "the tone wanders: {tones:?}");
        let wrapped = dot_tone([16.0, 3.0], 16, HalftoneTone::Cloudy, 9, Some(1));
        assert!((wrapped - tones[0]).abs() < 1e-5, "the tone repeats with the dots");
    }

    #[test]
    fn wave_scales_draw_more_lines_with_more_rings() {
        let edges = |rings| {
            let row = grid(512, 1, |p, _| wave_scales(p, rings, 0.28, 0.07, 0.0));
            // Lines' edges are soft ramps a few texels wide: count crossings of the middle tone, not single steps
            let middle = (SCALE_DARK + SCALE_LIGHT) * 0.5;
            row.windows(2).filter(|pair| (pair[0] > middle) != (pair[1] > middle)).count()
        };
        assert!(edges(8) > edges(2), "more rings, more line edges");
    }

    #[test]
    fn gradients_run_the_way_asked() {
        let up = |y| gradient(Vec2::new(0.3, y), RampDirection::Up, false, 1.0);
        let right = |x| gradient(Vec2::new(x, 0.3), RampDirection::Right, false, 1.0);
        assert!(up(0.1) > up(0.9), "up: lighter at the top");
        assert!(right(0.9) > right(0.1), "right: lighter at the right");
        let mirrored = |y| gradient(Vec2::new(0.3, y), RampDirection::Up, true, 1.0);
        assert!(mirrored(0.5) > mirrored(0.1) && mirrored(0.5) > mirrored(0.9), "mirror: light in the middle");
        assert!(gradient(Vec2::new(0.3, 0.5), RampDirection::Up, false, 3.0) < up(0.5), "a curve above 1 narrows the bright end");
    }

    #[test]
    fn round_gradient_climbs_around_or_out_from_its_centre() {
        let centre = Vec2::splat(0.5);
        let around = |a: f32| round_gradient(centre + Vec2::new(a.cos(), a.sin()) * 0.2, true, centre, 0.0, 0.5);
        assert!(around(0.5) < around(2.0) && around(2.0) < around(4.0), "brightens around the centre");
        let out = |r: f32| round_gradient(centre + Vec2::new(r, 0.0), false, centre, 0.0, 0.4);
        assert!(out(0.1) < out(0.3), "brightens outward");
        assert_eq!(out(0.45), 0.0, "black past the radius");
    }
}
