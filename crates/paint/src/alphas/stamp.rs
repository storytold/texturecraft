//! Grunge, organic and seam stamps: paint chips, dirt blots, a fur tuft, scratches, cracks, splashes and seam stitches

use texturecraft_texel::noise;

use super::{AA, BREAKUP, DENSITY, GRUNGE, ORGANIC, SEED_OPTION, ShapeDef, THICKNESS, seg, smoothstep};

mod blot;
mod chip;
mod crack_border;
mod crack_network;
mod cracks;
mod scratch_layout;
mod scratch_lens;
mod scratch_look;
mod scratch_spread;
mod scratches;
mod seam_stitch;
mod seams;
mod splash_droplet;
mod splash_fan;
mod splash_look;
mod splash_spike;
mod splashes;
mod strand;

use blot::{BLOT_SIZE, BLOTS, dirt_blots};
use chip::{CHIP_SIZE, CHIPS, paint_chips};
use strand::{STRANDS, fur_tuft};

/// Every stamp, in shelf order
pub(super) const FAMILIES: [&[ShapeDef]; 5] = [SHAPES, scratches::SHAPES, cracks::SHAPES, splashes::SHAPES, seams::SHAPES];

const SHAPES: &[ShapeDef] = &[
    ("paint_chips", "Paint chips", GRUNGE, &[SEED_OPTION, CHIPS, CHIP_SIZE, BREAKUP], paint_chips),
    ("dirt_blots", "Dirt blots", GRUNGE, &[SEED_OPTION, BLOTS, BLOT_SIZE, DENSITY, BREAKUP], dirt_blots),
    ("fur_tuft", "Fur tuft", ORGANIC, &[SEED_OPTION, STRANDS, THICKNESS, BREAKUP], fur_tuft),
];

/// A distance past anything on the stamp, standing for nothing near
const FAR: f32 = 9.0;

/// 1 inside, falling to exactly 0 at the stamp's square border
fn border(x: f32, y: f32) -> f32 {
    1.0 - smoothstep(0.93, 0.99, x.abs().max(y.abs()))
}

/// The box [x0, y0, x1, y1] around `points`, `pad` wider on every side
fn bounds(points: &[[f32; 2]], pad: f32) -> [f32; 4] {
    points
        .iter()
        .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0] - pad), b[1].min(p[1] - pad), b[2].max(p[0] + pad), b[3].max(p[1] + pad)])
}

fn inside(b: &[f32; 4], x: f32, y: f32) -> bool {
    !culling() || (x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3])
}

#[cfg(test)]
thread_local! {
    /// Tests turn this off to see a stamp with every feature tried at every pixel
    static CULLING: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// Whether features skip pixels outside their boxes
#[cfg(test)]
fn culling() -> bool {
    CULLING.with(std::cell::Cell::get)
}

/// Features always skip pixels outside their boxes outside tests
#[cfg(not(test))]
const fn culling() -> bool {
    true
}

/// `values` read at `s` 0..1 spread evenly over them, linearly between neighbours
fn along(values: &[f32], s: f32) -> f32 {
    let last = values.len().saturating_sub(1);
    let at = (s.clamp(0.0, 1.0) * last as f32).min(last as f32);
    let k = (at as usize).min(last.saturating_sub(1));
    let (a, b) = (values.get(k).copied().unwrap_or(0.0), values.get(k + 1).copied().unwrap_or(0.0));
    a + (b - a) * (at - k as f32)
}

/// Signed distance to a polyline whose half width tapers from node to node (negative inside), and where along it 0..1 the nearest point is
fn polyline(x: f32, y: f32, points: &[[f32; 2]], widths: &[f32]) -> (f32, f32) {
    let n = points.len().saturating_sub(1).max(1) as f32;
    let mut best = (FAR, 0.0f32);
    for (k, (pair, w)) in points.windows(2).zip(widths.windows(2)).enumerate() {
        let (d, t) = seg(x, y, pair[0], pair[1]);
        let sd = d - (w[0] + (w[1] - w[0]) * t);
        if sd < best.0 {
            best = (sd, (k as f32 + t) / n);
        }
    }
    best
}

/// Signed distance to a simple polygon, negative inside
fn polygon(x: f32, y: f32, points: &[[f32; 2]]) -> f32 {
    let (mut nearest, mut inside) = (f32::MAX, false);
    for (k, &a) in points.iter().enumerate() {
        let b = points[(k + 1) % points.len()];
        nearest = nearest.min(seg(x, y, a, b).0);
        if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) {
            inside = !inside;
        }
    }
    if inside { -nearest } else { nearest }
}

/// A V-groove 1 on the line falling to 0 at half width `w`; under a pixel wide it keeps half a pixel and fades instead of breaking up
fn groove(d: f32, w: f32) -> f32 {
    let narrowest = AA * 0.5;
    (1.0 - d / w.max(narrowest)).clamp(0.0, 1.0) * (w / narrowest).min(1.0)
}

/// Polynomial smooth minimum over `k`: two shapes flow into each other like liquid
fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

fn value(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    noise::value([x, y, z], seed)
}

fn value_fbm(x: f32, y: f32, z: f32, octaves: u32, seed: u32) -> f32 {
    noise::fbm([x, y, z], octaves, seed, noise::value)
}

/// The point `distance` from `from` at `angle`
fn polar(from: [f32; 2], angle: f32, distance: f32) -> [f32; 2] {
    [from[0] + angle.cos() * distance, from[1] + angle.sin() * distance]
}

#[cfg(test)]
mod tests {
    use super::super::{AlphaControl, LibraryAlphaParams, find, shelf};

    const SIDE: usize = 128;
    /// A side fine enough to tell a hairline from a wide crack
    const FINE: usize = 512;

    /// The alpha's pixels at `SIDE`², top row first, with `params`
    fn pixels(id: &str, params: &[(AlphaControl, f32)]) -> Vec<f32> {
        pixels_at(SIDE, id, params)
    }

    fn pixels_at(side: usize, id: &str, params: &[(AlphaControl, f32)]) -> Vec<f32> {
        let params: LibraryAlphaParams = params.iter().copied().collect();
        find(id).unwrap_or_else(|| panic!("{id}")).render_configured(side, 1, &params)
    }

    /// Share of the stamp above `level`
    fn cover(image: &[f32], level: f32) -> f32 {
        image.iter().filter(|v| **v > level).count() as f32 / image.len() as f32
    }

    /// Mean and spread of x and of y over the pixels above `level`
    fn spread(image: &[f32], level: f32) -> ([f32; 2], [f32; 2]) {
        let points: Vec<(f32, f32)> = (0..image.len()).filter(|&i| image[i] > level).map(at).collect();
        let m = [mean(points.iter().map(|p| p.0)), mean(points.iter().map(|p| p.1))];
        let sd = [mean(points.iter().map(|p| (p.0 - m[0]).powi(2))).sqrt(), mean(points.iter().map(|p| (p.1 - m[1]).powi(2))).sqrt()];
        (m, sd)
    }

    /// Stamp coordinates (-1..1, y up) of pixel `i`
    fn at(i: usize) -> (f32, f32) {
        let c = |k: usize| (k as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
        (c(i % SIDE), -c(i / SIDE))
    }

    fn mean(values: impl Iterator<Item = f32>) -> f32 {
        let (sum, n) = values.fold((0.0, 0), |(s, n), v| (s + v, n + 1));
        sum / n.max(1) as f32
    }

    #[test]
    fn each_stamp_replaces_an_older_alpha_on_the_shelf() {
        let on_shelf = |id: &str| shelf().any(|alpha| alpha.id == id);
        for (new, old) in [
            ("paint_chips", "chips"),
            ("dirt_blots", "grunge_spots"),
            ("fur_tuft", "fur"),
            ("scratch_field", "scratches"),
            ("crack_plates", "cracks"),
            ("round_splash", "splatter"),
            ("seam_stitches", "stitches"),
        ] {
            assert!(on_shelf(new) && !on_shelf(old) && find(old).is_some(), "{new} replaces {old}, which still loads");
        }
        assert!(on_shelf("sponge"), "Sponge stays");
    }

    #[test]
    fn paint_chips_are_flat_flakes() {
        let image = pixels("paint_chips", &[]);
        let touched: Vec<f32> = image.iter().copied().filter(|v| *v > 0.05).collect();
        assert!(touched.len() > SIDE * SIDE / 40, "chips cover some of the stamp");
        let full = touched.iter().filter(|v| **v > 0.9).count();
        assert!(full * 10 > touched.len() * 7, "a chip is solid paint with a crisp edge: {full} of {}", touched.len());
        // Bigger chips cover more
        let big = pixels("paint_chips", &[(AlphaControl::Scale, 2.0)]);
        assert!(mean(big.iter().copied()) > mean(image.iter().copied()) * 1.5);
    }

    #[test]
    fn dirt_blots_hollow_into_rings_at_high_breakup() {
        let blots = |breakup: f32| pixels("dirt_blots", &[(AlphaControl::Breakup, breakup), (AlphaControl::Density, 0.25)]);
        let (solid, hollow) = (blots(1.0), blots(2.0));
        let covered = |image: &[f32]| image.iter().filter(|v| **v > 0.2).count();
        assert!(covered(&hollow) * 10 < covered(&solid) * 7, "rings cover less than filled blots: {} vs {}", covered(&hollow), covered(&solid));
        // Blots come in many sizes: some fill far more of the stamp than the specks
        assert!(covered(&solid) > SIDE * SIDE / 30);
    }

    #[test]
    fn a_fur_tuft_lightens_towards_its_tips_and_fades_into_its_root() {
        let image = pixels("fur_tuft", &[]);
        let band = |y0: f32, y1: f32| {
            let mut lit: Vec<f32> = (0..image.len()).filter(|&i| (y0..y1).contains(&at(i).1) && image[i] > 0.05).map(|i| image[i]).collect();
            lit.sort_by(f32::total_cmp);
            (lit.get(lit.len() * 9 / 10).copied().unwrap_or(0.0), lit.len())
        };
        // The brightest strands are lighter up at the tips, and the strands thin out as the locks gather
        let ((tips, up), (roots, down)) = (band(0.1, 0.5), band(-0.7, -0.3));
        assert!(tips > roots + 0.03 && up * 3 < down, "tips {tips} over {up} px, roots {roots} over {down} px");
        let bottom = mean((0..image.len()).filter(|&i| at(i).1 < -0.96).map(|i| image[i]));
        assert!(bottom < 0.01, "the root fades out: {bottom}");
    }

    #[test]
    fn scratch_looks_do_different_jobs() {
        let (field, hairlines, gouges) = (pixels("scratch_field", &[]), pixels("sparse_hairlines", &[]), pixels("deep_gouges", &[]));
        assert!(cover(&field, 0.2) > 2.0 * cover(&hairlines, 0.2), "the field is packed, the hairlines sparse");
        assert!(cover(&gouges, 0.8) > 5.0 * cover(&field, 0.8), "gouges are wide with a bright core, the field's hairlines faint");
        let field_at = |density: f32| cover(&pixels("scratch_field", &[(AlphaControl::Density, density)]), 0.2);
        assert!(field_at(2.0) > 2.0 * field_at(0.5), "Density packs the field");
        let patch_at = |breakup: f32| cover(&pixels("rubbed_wear_patch", &[(AlphaControl::Breakup, breakup)]), 0.1);
        assert!(patch_at(2.0) < 0.7 * patch_at(0.0), "Breakup wears more of the patch away");
    }

    #[test]
    fn crack_looks_do_different_jobs() {
        let plates = pixels("crack_plates", &[]);
        assert!(cover(&pixels("shattered_facets", &[]), 0.1) > 4.0 * cover(&plates, 0.1), "facets fill their fragments, plates are only grooves");
        let plates_at = |size: f32| cover(&pixels("crack_plates", &[(AlphaControl::Scale, size)]), 0.1);
        assert!(plates_at(0.5) > 2.0 * plates_at(2.0), "smaller cells crack more");
        let grain = pixels("pebbled_grain", &[]);
        let mut patch: Vec<f32> = grain.iter().copied().filter(|v| *v > 0.05).collect();
        patch.sort_by(f32::total_cmp);
        let typical = patch.get(patch.len() / 2).copied().unwrap_or(1.0);
        assert!(typical < 0.3 && cover(&grain, 0.05) > 0.2, "a low grain over a whole patch: typical {typical}");
    }

    #[test]
    fn the_hairline_crack_web_pools_a_low_glow_beside_its_strongest_cracks() {
        // A soft glow is a patch where every pixel round a pixel is lit; a crack is never that wide
        let image = pixels("hairline_crack_web", &[]);
        let lit = |x: usize, y: usize| image[y * SIDE + x] > 0.03;
        let mut glow: Vec<f32> = (2..SIDE - 2)
            .flat_map(|y| (2..SIDE - 2).map(move |x| (x, y)))
            .filter(|&(x, y)| (0..25).all(|k| lit(x + k % 5 - 2, y + k / 5 - 2)))
            .map(|(x, y)| image[y * SIDE + x])
            .collect();
        glow.sort_by(f32::total_cmp);

        let typical = glow.get(glow.len() / 2).copied().unwrap_or(1.0);
        let strongest = image.iter().copied().fold(0.0, f32::max);
        assert!(!glow.is_empty() && glow.len() * 10 < image.len(), "{} pixels glow: some, yet most of the tip stays dark", glow.len());
        assert!(typical * 4.0 < strongest, "the glow stays far under the cracks: typical {typical}, strongest crack {strongest}");
    }

    #[test]
    fn the_hairline_crack_web_has_no_crack_wider_than_a_hairline() {
        // A wide crack has lit pixels all round it; in a web of hairlines only a few junctions do
        let image = pixels_at(FINE, "hairline_crack_web", &[]);
        let lit = |x: usize, y: usize| image[y * FINE + x] > 0.3;
        let wide = (1..FINE - 1).flat_map(|y| (1..FINE - 1).map(move |x| (x, y))).filter(|&(x, y)| (0..9).all(|k| lit(x + k % 3 - 1, y + k / 3 - 1))).count();
        let cracks = image.iter().filter(|v| **v > 0.3).count();
        assert!(wide * 50 < cracks, "{wide} pixels sit inside a wide crack, of {cracks} lit");
    }

    /// The brightest pixel across each crack of `image` (`FINE` a side) between two radii, sorted
    fn crack_crests(image: &[f32], radii: std::ops::Range<f32>, inside: impl Fn(usize, usize) -> bool) -> Vec<f32> {
        let c = |k: usize| (k as f32 + 0.5) / FINE as f32 * 2.0 - 1.0;
        let crest = |x: usize, y: usize| {
            let v = image[y * FINE + x];
            v > 0.05 && radii.contains(&c(x).hypot(c(y))) && inside(x, y) && (0..9).all(|k| image[(y + k / 3 - 1) * FINE + x + k % 3 - 1] <= v)
        };
        let mut crests: Vec<f32> =
            (1..FINE - 1).flat_map(|y| (1..FINE - 1).map(move |x| (x, y))).filter(|&(x, y)| crest(x, y)).map(|(x, y)| image[y * FINE + x]).collect();
        crests.sort_by(f32::total_cmp);
        crests
    }

    #[test]
    fn the_hairline_crack_web_changes_tone_gradually() {
        // The strong cracks of each block in the middle against those of the blocks next to it: no part far brighter than its neighbours
        const BLOCKS: usize = 8;
        let image = pixels_at(FINE, "hairline_crack_web", &[]);
        let block = FINE / BLOCKS;
        let strong = |i: usize, j: usize| {
            let centre = |k: usize| (k as f32 + 0.5) / BLOCKS as f32 * 2.0 - 1.0;
            let crests = crack_crests(&image, 0.0..2.0, |x, y| x / block == i && y / block == j);
            (centre(i).hypot(centre(j)) < 0.55 && crests.len() >= 8).then(|| crests[crests.len() * 9 / 10])
        };
        let pairs: Vec<(f32, f32)> = (0..BLOCKS * BLOCKS)
            .flat_map(|k| [(k, k + 1), (k, k + BLOCKS)])
            .filter(|&(a, b)| b < BLOCKS * BLOCKS && (b == a + BLOCKS || b % BLOCKS != 0))
            .filter_map(|(a, b)| strong(a % BLOCKS, a / BLOCKS).zip(strong(b % BLOCKS, b / BLOCKS)))
            .collect();

        assert!(pairs.len() > 10, "{} pairs of blocks", pairs.len());
        for (a, b) in pairs {
            assert!(a.min(b) > 0.4 * a.max(b), "cracks of tone {a} lie next to cracks of tone {b}");
        }
    }

    #[test]
    fn the_hairline_crack_web_dims_from_its_heart_to_its_rim() {
        // Cracks reach the rim, there far fainter than at the heart, so the tip ends in no outline
        let image = pixels_at(FINE, "hairline_crack_web", &[]);
        let typical = |radii: std::ops::Range<f32>| {
            let crests = crack_crests(&image, radii, |_, _| true);
            (crests.len(), crests.get(crests.len() / 2).copied().unwrap_or(0.0))
        };
        let ((_, heart), (_, middle), (cracks, rim)) = (typical(0.0..0.3), typical(0.4..0.6), typical(0.7..0.9));

        assert!(heart > middle && middle > rim, "heart {heart}, middle {middle}, rim {rim}");
        assert!(cracks > 100 && rim < 0.4 * heart, "{cracks} crests at the rim of tone {rim}, heart {heart}");
    }

    #[test]
    fn the_hairline_crack_web_leaves_wide_plates_between_its_cracks() {
        // Along every row and column of the middle half, each step from dark onto a crack is one crack met
        let image = pixels_at(FINE, "hairline_crack_web", &[]);
        let crack = |along: usize, across: usize, by_row: bool| image[if by_row { across * FINE + along } else { along * FINE + across }] > 0.15;
        let middle = FINE / 4..FINE * 3 / 4;
        let met = middle
            .clone()
            .flat_map(|across| middle.clone().map(move |along| (along, across)))
            .flat_map(|(along, across)| [true, false].map(|by_row| crack(along, across, by_row) && !crack(along - 1, across, by_row)))
            .filter(|met| *met)
            .count();
        let walked = 2 * middle.len() * middle.len();
        assert!(met * FINE < walked * 11, "{met} cracks met over {walked} pixels: under an eleventh of the tip apart");
    }

    #[test]
    fn a_splash_body_dries_evenly_inside_its_rim() {
        // Means of 8-pixel blocks deep inside the body (the block and its neighbours fully covered) stay close: no darker band
        const BODY_SIDE: usize = 256;
        const BLOCK: usize = 8;
        const BLOCKS_A_SIDE: usize = BODY_SIDE / BLOCK;
        for id in ["round_splash", "heavy_blob"] {
            let image = &pixels_at(BODY_SIDE, id, &[]);
            let block = |bx: usize, by: usize| (0..BLOCK * BLOCK).map(move |k| image[(by * BLOCK + k / BLOCK) * BODY_SIDE + bx * BLOCK + k % BLOCK]);
            let covered = |bx: usize, by: usize| block(bx, by).all(|v| v > 0.3);
            let means: Vec<f32> = (1..BLOCKS_A_SIDE - 1)
                .flat_map(|by| (1..BLOCKS_A_SIDE - 1).map(move |bx| (bx, by)))
                .filter(|&(bx, by)| (0..9).all(|k| covered(bx + k % 3 - 1, by + k / 3 - 1)))
                .map(|(bx, by)| block(bx, by).sum::<f32>() / (BLOCK * BLOCK) as f32)
                .collect();
            let (low, high) = means.iter().fold((1.0f32, 0.0f32), |(l, h), m| (l.min(*m), h.max(*m)));
            assert!(means.len() > 5 && high - low < 0.12, "{id}: {} blocks from {low} to {high}", means.len());
        }
    }

    /// The pixels of `image` (`FINE` a side) whose whole 9x9 neighbourhood is covered: deep inside a splash body
    fn deep_body_pixels(image: &[f32]) -> Vec<(usize, usize)> {
        let covered = |x: usize, y: usize| (0..81).all(|k| image[(y + k / 9 - 4) * FINE + x + k % 9 - 4] > 0.3);
        (4..FINE - 4).flat_map(|y| (4..FINE - 4).map(move |x| (x, y))).filter(|&(x, y)| covered(x, y)).collect()
    }

    #[test]
    fn a_splash_body_keeps_its_streaks_quiet() {
        // Deep inside the body, a step across the lines from the middle changes the value less than a step along them: streaks never outweigh the rest
        for id in ["round_splash", "heavy_blob"] {
            let image = &pixels_at(FINE, id, &[]);
            let deep = deep_body_pixels(image);
            let middle = [mean(deep.iter().map(|p| p.0 as f32)), mean(deep.iter().map(|p| p.1 as f32))];
            let step = |x: usize, y: usize, d: [f32; 2]| {
                let (sx, sy) = ((x as f32 + d[0]).round() as usize, (y as f32 + d[1]).round() as usize);
                (image[sy * FINE + sx] - image[y * FINE + x]).abs()
            };
            let (mut across, mut along) = (0.0f32, 0.0f32);
            for &(x, y) in &deep {
                let (dx, dy) = (x as f32 - middle[0], y as f32 - middle[1]);
                let r = dx.hypot(dy);
                if r < 0.025 * FINE as f32 {
                    continue;
                }

                let (ux, uy) = (dx / r * 2.0, dy / r * 2.0);
                across += step(x, y, [-uy, ux]);
                along += step(x, y, [ux, uy]);
            }
            assert!(deep.len() > 1000 && across < along, "{id}: across {across}, along {along}");
        }
    }

    #[test]
    fn a_splash_body_keeps_its_fine_detail_under_its_rim() {
        // Deep inside the body a pixel sits close to the mean of the pixels round it: all its fine detail is small beside the step up to the rim
        for id in ["round_splash", "heavy_blob"] {
            let image = &pixels_at(FINE, id, &[]);
            let around = |x: usize, y: usize| mean((0..25).map(|k| image[(y + k / 5 - 2) * FINE + x + k % 5 - 2]));
            let deep = deep_body_pixels(image);
            let detail = mean(deep.iter().map(|&(x, y)| (image[y * FINE + x] - around(x, y)).abs()));
            let mut body: Vec<f32> = deep.iter().map(|&(x, y)| image[y * FINE + x]).collect();
            body.sort_by(f32::total_cmp);
            let rim = image.iter().copied().fold(0.0f32, f32::max) - body[body.len() / 2];
            assert!(deep.len() > 1000 && detail < 0.065 * rim, "{id}: detail {detail}, rim step {rim}");
        }
    }

    #[test]
    fn a_splash_dries_with_a_bright_rim_round_a_greyer_middle() {
        let image = pixels_at(FINE, "round_splash", &[]);
        let c = |k: usize| (k as f32 + 0.5) / FINE as f32 * 2.0 - 1.0;
        let mut middle: Vec<f32> = (0..image.len()).filter(|&i| c(i % FINE).hypot(c(i / FINE)) < 0.1).map(|i| image[i]).collect();
        middle.sort_by(f32::total_cmp);
        let (median, peak) = (middle[middle.len() / 2], image.iter().copied().fold(0.0f32, f32::max));
        assert!(median < 0.9 && peak > 0.95, "middle {median}, rim {peak}");
    }

    #[test]
    fn splash_looks_do_different_jobs() {
        let round = pixels("round_splash", &[]);
        let (_, [wide, tall]) = spread(&round, 0.5);
        assert!(wide < 1.5 * tall, "a round splash spreads every way");
        let (_, [wide, tall]) = spread(&pixels("flicked_droplets", &[]), 0.5);
        assert!(wide > 2.0 * tall, "flicked drops lie along a band: {wide} by {tall}");
        let ([_, middle], _) = spread(&pixels("running_splash", &[]), 0.5);
        assert!(middle < 0.3, "the legs run down from a body near the top: {middle}");
        assert!(cover(&pixels("heavy_blob", &[]), 0.5) > 1.3 * cover(&round, 0.5), "the blob is heavier");
    }

    #[test]
    fn seam_stitches_cross_the_seam_once_per_count_above_the_cloth() {
        for count in [3.0, 7.0, 12.0] {
            let image = pixels("seam_stitches", &[(AlphaControl::Count, count)]);
            let row: Vec<bool> = (0..SIDE).map(|x| image[(SIDE / 2 - 1) * SIDE + x].max(image[SIDE / 2 * SIDE + x]) > 0.45).collect();
            let crossings = row.iter().zip(std::iter::once(&false).chain(&row)).filter(|(now, before)| **now && !**before).count();
            assert_eq!(crossings as f32, count, "one thread over the seam per stitch");
            let mut cloth: Vec<f32> = image.iter().copied().filter(|v| *v > 0.05).collect();
            cloth.sort_by(f32::total_cmp);
            assert!(cloth[cloth.len() / 2] < 0.3, "most of the stamp is low cloth under the raised thread");
        }
    }

    #[test]
    fn no_stamp_feature_is_cut_off_at_its_box_at_extreme_settings() {
        use AlphaControl::{Breakup, Count, Density, Thickness};
        // The settings where features reached past the room their boxes left
        let cases: [(&str, &[(AlphaControl, f32)]); 7] = [
            ("scratch_field", &[(Breakup, 2.0)]),
            ("scratch_field", &[(Density, 2.0), (Breakup, 2.0)]),
            ("flicked_droplets", &[(Breakup, 2.0)]),
            ("round_splash", &[(Thickness, 0.25)]),
            ("running_splash", &[(Thickness, 0.25)]),
            ("seam_stitches", &[(Thickness, 0.25)]),
            ("seam_stitches", &[(Count, 20.0)]),
        ];
        // Pixel centres of a FINE² render, -1..1
        let c = |k: usize| (k as f32 + 0.5) / FINE as f32 * 2.0 - 1.0;
        for (id, params) in cases {
            let params: LibraryAlphaParams = params.iter().copied().collect();
            let make = super::FAMILIES.iter().flat_map(|family| family.iter()).find(|shape| shape.0 == id).unwrap_or_else(|| panic!("{id}")).4;
            let render = |culled: bool| {
                super::CULLING.with(|culling| culling.set(culled));
                let generate = make(&params);
                let image: Vec<f32> = (0..FINE * FINE).map(|i| generate(c(i % FINE), -c(i / FINE))).collect();
                super::CULLING.with(|culling| culling.set(true));
                image
            };
            let (culled, whole) = (render(true), render(false));
            // Half an 8-bit level
            let cut = culled.iter().zip(&whole).filter(|(a, b)| (*a - *b).abs() > 0.5 / 255.0).count();
            assert!(cut == 0, "{id} {params:?}: {cut} pixels differ from the stamp with every feature tried everywhere");
        }
    }
}
