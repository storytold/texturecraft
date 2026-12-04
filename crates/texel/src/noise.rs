//! Deterministic 3D noise (integer hashing, so results are identical on every platform).

/// PCG3D hash (Jarzynski & Olano 2020).
#[inline]
pub fn pcg3d(x: u32, y: u32, z: u32) -> [u32; 3] {
    let mut v =
        [x.wrapping_mul(1664525).wrapping_add(1013904223), y.wrapping_mul(1664525).wrapping_add(1013904223), z.wrapping_mul(1664525).wrapping_add(1013904223)];
    v[0] = v[0].wrapping_add(v[1].wrapping_mul(v[2]));
    v[1] = v[1].wrapping_add(v[2].wrapping_mul(v[0]));
    v[2] = v[2].wrapping_add(v[0].wrapping_mul(v[1]));
    v = v.map(|a| a ^ (a >> 16));
    v[0] = v[0].wrapping_add(v[1].wrapping_mul(v[2]));
    v[1] = v[1].wrapping_add(v[2].wrapping_mul(v[0]));
    v[2] = v[2].wrapping_add(v[0].wrapping_mul(v[1]));
    v
}

/// Every f32 at least this large is an integer.
const F32_INTEGER_THRESHOLD: f32 = 8_388_608.0;

/// The lattice cell of `p` and the position inside it: `(floor(p) as i32, p − floor(p))`,
/// using hardware floor with SSE4.1 and truncation otherwise to avoid a libm call on baseline
/// x86-64. Bit for bit the same, NaN and huge values included.
#[inline]
fn cell(p: f32) -> (i32, f32) {
    // SSE4.1 floor is cheaper than truncation plus correction and needs no special cases
    if cfg!(target_feature = "sse4.1") || p.is_nan() || p.abs() >= F32_INTEGER_THRESHOLD {
        // Preserve the original result for integral and nonfinite inputs
        let floor_value = p.floor();
        return (floor_value as i32, p - floor_value);
    }

    let truncated = p as i32;
    let cell_index = if (truncated as f32) > p { truncated - 1 } else { truncated };

    // Addition turns negative zero into the positive zero returned by subtraction
    (cell_index, (p - cell_index as f32) + 0.0)
}

#[inline]
fn hash01(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    pcg3d(x as u32 ^ seed.wrapping_mul(0x9E37_79B9), y as u32, z as u32)[0] as f32 / u32::MAX as f32
}

#[inline]
fn smooth(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Value noise in 0..1.
pub fn value(p: [f32; 3], seed: u32) -> f32 {
    let (ix, fx) = cell(p[0]);
    let (iy, fy) = cell(p[1]);
    let (iz, fz) = cell(p[2]);
    let (sx, sy, sz) = (smooth(fx), smooth(fy), smooth(fz));
    let hash = |dx: i32, dy: i32, dz: i32| hash01(ix.wrapping_add(dx), iy.wrapping_add(dy), iz.wrapping_add(dz), seed);
    lerp(
        lerp(lerp(hash(0, 0, 0), hash(1, 0, 0), sx), lerp(hash(0, 1, 0), hash(1, 1, 0), sx), sy),
        lerp(lerp(hash(0, 0, 1), hash(1, 0, 1), sx), lerp(hash(0, 1, 1), hash(1, 1, 1), sx), sy),
        sz,
    )
}

/// Perlin's 12 edge gradients of the unit cube.
const EDGE_GRADIENTS: [[f32; 3]; 12] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
];

/// The dot product of a hashed edge gradient with `f`. A table, not a `match`: the hash is
/// random, so a branch per case mispredicts most of the time. Multiplying by ±1 and adding 0
/// is exact, so the sum equals the two signed components the gradient picks.
#[inline]
fn grad(x: i32, y: i32, z: i32, seed: u32, f: [f32; 3]) -> f32 {
    let gradient = EDGE_GRADIENTS[(pcg3d(x as u32 ^ seed.wrapping_mul(0x85EB_CA6B), y as u32, z as u32)[1] % 12) as usize];
    gradient[0] * f[0] + gradient[1] * f[1] + gradient[2] * f[2]
}

/// Gradient (Perlin) noise in about 0..1.
pub fn perlin(p: [f32; 3], seed: u32) -> f32 {
    let (ix, fx) = cell(p[0]);
    let (iy, fy) = cell(p[1]);
    let (iz, fz) = cell(p[2]);
    let (sx, sy, sz) = (smooth(fx), smooth(fy), smooth(fz));
    let g =
        |dx: i32, dy: i32, dz: i32| grad(ix.wrapping_add(dx), iy.wrapping_add(dy), iz.wrapping_add(dz), seed, [fx - dx as f32, fy - dy as f32, fz - dz as f32]);
    let v = lerp(
        lerp(lerp(g(0, 0, 0), g(1, 0, 0), sx), lerp(g(0, 1, 0), g(1, 1, 0), sx), sy),
        lerp(lerp(g(0, 0, 1), g(1, 0, 1), sx), lerp(g(0, 1, 1), g(1, 1, 1), sx), sy),
        sz,
    );
    (v * 0.5 + 0.5).clamp(0.0, 1.0)
}

/// Worley (cellular) noise: distance to the nearest feature point, about 0..1.
pub fn worley(p: [f32; 3], seed: u32) -> f32 {
    cellular(p, seed).0
}

/// Cellular noise: distances to the nearest and second-nearest feature points (each about
/// 0..1) and a random 0..1 id of the nearest point's cell (for per-cell variation).
pub fn cellular(p: [f32; 3], seed: u32) -> (f32, f32, f32) {
    let (ix, fx) = cell(p[0]);
    let (iy, fy) = cell(p[1]);
    let (iz, fz) = cell(p[2]);
    let (mut f1, mut f2, mut id) = (f32::MAX, f32::MAX, 0u32);
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let h = pcg3d(ix.wrapping_add(dx) as u32 ^ seed.wrapping_mul(0xC2B2_AE35), iy.wrapping_add(dy) as u32, iz.wrapping_add(dz) as u32);
                let o = h.map(|v| v as f32 / u32::MAX as f32);
                let d = [dx as f32 + o[0] - fx, dy as f32 + o[1] - fy, dz as f32 + o[2] - fz];
                let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                if d2 < f1 {
                    (f2, f1, id) = (f1, d2, h[0] ^ h[1]);
                } else if d2 < f2 {
                    f2 = d2;
                }
            }
        }
    }
    (f1.sqrt().min(1.0), f2.sqrt().min(1.0), id as f32 / u32::MAX as f32)
}

/// Random 0..1 value of an integer lattice cell (per-brick or per-tile variation).
pub fn cell_hash(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    hash01(x, y, z, seed)
}

/// Fractal sum of `octaves` layers of `base` noise, normalized to 0..1. Generic, not a `fn`
/// pointer, so each base noise is inlined into the octave loop.
#[inline]
pub fn fbm(p: [f32; 3], octaves: u32, seed: u32, base: impl Fn([f32; 3], u32) -> f32) -> f32 {
    // Bound work even for untrusted octave counts
    const MAX_OCTAVES: u32 = 12;

    // Offset each octave in seed and position to decorrelate its lattice
    const OCTAVE_SEED_STRIDE: u32 = 31;
    const OCTAVE_POSITION_OFFSET: f32 = 17.13;
    let (mut sum, mut amplitude, mut normalization, mut position) = (0.0, 0.5, 0.0, p);

    for octave in 0..octaves.clamp(1, MAX_OCTAVES) {
        sum += amplitude * base(position, seed.wrapping_add(octave * OCTAVE_SEED_STRIDE));
        normalization += amplitude;
        position = position.map(|value| value * 2.0 + OCTAVE_POSITION_OFFSET);
        amplitude *= 0.5;
    }

    sum / normalization
}

/// Gradient noise on a plane in about 0..1 that repeats every `period` lattice cells along both axes (None: never). Its gradients point every way, so no lattice axis shows
pub fn tiled_gradient(p: [f32; 2], period: Option<u32>, seed: u32) -> f32 {
    tiled_gradient_by_axis(p, [period, period], seed)
}

/// [`tiled_gradient`] repeating every `periods[0]` lattice cells across and `periods[1]` down (None: never), for noise squashed along one axis that still tiles
pub fn tiled_gradient_by_axis(p: [f32; 2], periods: [Option<u32>; 2], seed: u32) -> f32 {
    // A random gradient of up to √2 reaches about ±0.7 at a cell's middle
    const OUTPUT_SPREAD: f32 = 0.7;

    let (ix, fx) = cell(p[0]);
    let (iy, fy) = cell(p[1]);
    let (sx, sy) = (smooth(fx), smooth(fy));

    // One division per axis: the next lattice line is one further on, or the first again where the period ends
    let [across, down] = periods.map(|period| period.and_then(|period| i32::try_from(period).ok()).filter(|period| *period > 0));
    let wrap = |index: i32, period: Option<i32>| period.map_or(index, |period| index.rem_euclid(period));
    let next = |wrapped: i32, period: Option<i32>| if Some(wrapped.wrapping_add(1)) == period { 0 } else { wrapped.wrapping_add(1) };
    let (x0, y0) = (wrap(ix, across), wrap(iy, down));
    let (x1, y1) = (next(x0, across), next(y0, down));

    let corner = |x: i32, y: i32, dx: f32, dy: f32| gradient_slope([x, y], seed, [fx - dx, fy - dy]);
    let v = lerp(lerp(corner(x0, y0, 0.0, 0.0), corner(x1, y0, 1.0, 0.0), sx), lerp(corner(x0, y1, 0.0, 1.0), corner(x1, y1, 1.0, 1.0), sx), sy);
    (v / OUTPUT_SPREAD * 0.5 + 0.5).clamp(0.0, 1.0)
}

/// [`tiled_gradient`] on a lattice turned by the whole-number vector `turn` (each component brought into -2..=2; no turn at all draws one flat tone), its cells `|turn|` times smaller, so no row or column of features lines up with the axes. It still repeats every `period` cells of the unturned plane along both axes (None: never): a corner is brought into one cell of the turned lattice of periods before it is hashed
#[inline]
pub fn turned_gradient(p: [f32; 2], turn: [i32; 2], period: Option<u32>, seed: u32) -> f32 {
    // A random gradient of up to √2 reaches about ±0.7 at a cell's middle
    const OUTPUT_SPREAD: f32 = 0.7;
    // Turned cells per period past which the bringing-in below would leave i32: the noise then never repeats, as on the GPU
    const LONGEST_PERIOD: u32 = 0x0FFF_FFFF;

    let [a, b] = turn.map(|component| component.clamp(-2, 2));
    let (ix, fx) = cell(a as f32 * p[0] + b as f32 * p[1]);
    let (iy, fy) = cell(-(b as f32) * p[0] + a as f32 * p[1]);
    let (sx, sy) = (smooth(fx), smooth(fy));

    // The periods' lattice is spanned by period·(a, −b) and period·(b, a): (i, j) in its cells' coordinates, floored, is how many of each to take away. Bringing i and j into 0..period·(a² + b²) first (a whole number of each) keeps that inside i32
    let squared = a.unsigned_abs().pow(2) + b.unsigned_abs().pow(2);
    let periods =
        period.filter(|period| *period > 0 && squared > 0 && *period <= LONGEST_PERIOD / squared).map(|period| (period as i32, (period * squared) as i32));
    let first = match periods {
        Some((period, length)) => {
            let (i, j) = (ix.rem_euclid(length), iy.rem_euclid(length));
            let (along, across) = ((a * i - b * j).div_euclid(length), (b * i + a * j).div_euclid(length));
            [i - period * (along * a + across * b), j - period * (across * a - along * b)]
        }
        None => [ix, iy],
    };

    // A step to a neighbouring corner moves its cells' coordinates by at most |a| + |b| ≤ a² + b², under one length, so taking off or adding one period vector brings it back in
    let step = |dx: i32, dy: i32| -> [i32; 2] {
        let [i, j] = [first[0].wrapping_add(dx), first[1].wrapping_add(dy)];
        let Some((period, length)) = periods else { return [i, j] };
        let floored = |coordinate: i32| i32::from(coordinate >= length) - i32::from(coordinate < 0);
        let (along, across) = (floored(a * i - b * j), floored(b * i + a * j));
        [i - period * (along * a + across * b), j - period * (across * a - along * b)]
    };

    let corner = |dx: i32, dy: i32| gradient_slope(step(dx, dy), seed, [fx - dx as f32, fy - dy as f32]);
    let v = lerp(lerp(corner(0, 0), corner(1, 0), sx), lerp(corner(0, 1), corner(1, 1), sx), sy);
    (v / OUTPUT_SPREAD * 0.5 + 0.5).clamp(0.0, 1.0)
}

/// The random gradient of lattice corner `corner` dotted with `offset`, the point's offset from that corner
#[inline]
fn gradient_slope(corner: [i32; 2], seed: u32, offset: [f32; 2]) -> f32 {
    let hash = pcg3d(corner[0] as u32 ^ seed.wrapping_mul(0x27D4_EB2F), corner[1] as u32, seed);
    let [gx, gy] = [hash[0], hash[1]].map(|component| component as f32 / u32::MAX as f32 * 2.0 - 1.0);
    gx * offset[0] + gy * offset[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiled_gradient_repeats_every_period() {
        for period in [1, 3, 24] {
            for i in 0..400 {
                let p = [(i as f32 * 0.137).fract() * period as f32, (i as f32 * 0.071).fract() * period as f32];
                let here = tiled_gradient(p, Some(period), 5);
                let across = tiled_gradient([p[0] + period as f32, p[1]], Some(period), 5);
                let down = tiled_gradient([p[0], p[1] - period as f32], Some(period), 5);

                assert!((here - across).abs() < 1e-4 && (here - down).abs() < 1e-4, "period {period} at {p:?}: {here} {across} {down}");
                assert!((0.0..=1.0).contains(&here));
            }
        }

        // Without a period the next cell along is another value
        assert_ne!(tiled_gradient([0.5, 0.5], None, 5), tiled_gradient([1.5, 0.5], None, 5));
    }

    #[test]
    fn turned_gradient_has_no_step_where_its_cells_meet() {
        // A cell's corners are brought into the period from its first corner: one brought in wrong hashes unlike the same corner of the next cell and leaves a step
        const STEP: f32 = 0.001;
        for (a, b) in (-2..=2).flat_map(|a| (-2..=2).map(move |b| (a, b))).filter(|turn| *turn != (0, 0)) {
            for period in [1, 2, 5] {
                let tones: Vec<f32> =
                    (0..20_000).map(|i| turned_gradient([i as f32 * STEP * 0.83 - 3.1, i as f32 * STEP * 0.57 + 1.7], [a, b], Some(period), 5)).collect();
                let jump = tones.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);

                assert!(jump < 0.05, "turn ({a}, {b}) period {period}: a step of {jump}");
            }
        }
    }

    #[test]
    fn turned_gradient_repeats_every_period_yet_its_cells_are_finer() {
        for (turn, period) in [([2, 1], 1), ([1, -2], 3), ([2, -1], 8), ([1, 2], 24)] {
            for i in 0..400 {
                let p = [(i as f32 * 0.137).fract() * period as f32, (i as f32 * 0.071).fract() * period as f32];
                let here = turned_gradient(p, turn, Some(period), 5);
                let across = turned_gradient([p[0] + period as f32, p[1]], turn, Some(period), 5);
                let down = turned_gradient([p[0], p[1] - period as f32], turn, Some(period), 5);

                assert!((here - across).abs() < 1e-4 && (here - down).abs() < 1e-4, "{turn:?} period {period} at {p:?}: {here} {across} {down}");
                assert!((0.0..=1.0).contains(&here));
            }
        }

        // Without a period the next cell along is another value, and (2, 1) / 5 is already a corner of the turned lattice, so it draws the middle tone
        assert_ne!(turned_gradient([0.5, 0.5], [2, 1], None, 5), turned_gradient([1.5, 0.5], [2, 1], None, 5));
        assert_eq!(turned_gradient([0.4, 0.2], [2, 1], Some(4), 5), 0.5);
    }

    #[test]
    fn turned_gradient_takes_any_turn_without_a_crash() {
        for period in [None, Some(1), Some(24)] {
            let tones = [[0.3, 0.7], [5.5, -2.25]].map(|p| turned_gradient(p, [0, 0], period, 5));

            assert_eq!(tones[0], tones[1], "no turn draws one flat tone, period {period:?}");
            assert!((0.0..=1.0).contains(&turned_gradient([0.3, 0.7], [40_000, -i32::MAX], period, 5)), "a far turn, period {period:?}");
        }
    }

    #[test]
    fn tiled_gradient_by_axis_repeats_every_period_of_its_own_axis() {
        let periods = [Some(3), Some(12)];
        for i in 0..400 {
            let p = [(i as f32 * 0.137).fract() * 3.0, (i as f32 * 0.071).fract() * 12.0];
            let here = tiled_gradient_by_axis(p, periods, 5);

            assert!((here - tiled_gradient_by_axis([p[0] + 3.0, p[1]], periods, 5)).abs() < 1e-4, "across at {p:?}");
            assert!((here - tiled_gradient_by_axis([p[0], p[1] + 12.0], periods, 5)).abs() < 1e-4, "down at {p:?}");
        }

        // Down, the shorter period of the other axis is no repeat
        assert_ne!(tiled_gradient_by_axis([0.5, 0.5], periods, 5), tiled_gradient_by_axis([0.5, 3.5], periods, 5));
    }

    #[test]
    fn noises_are_deterministic_and_in_range() {
        for i in 0..500 {
            let p = [i as f32 * 0.37, i as f32 * 0.11 - 3.0, (i % 17) as f32 * 0.53];
            for f in [value, perlin, worley] {
                let a = f(p, 3);
                assert!((0.0..=1.0).contains(&a), "{a}");
                assert_eq!(a, f(p, 3));
            }
            let a = fbm(p, 5, 1, value);
            assert!((0.0..=1.0).contains(&a));
            let (f1, f2, id) = cellular(p, 3);
            assert!(f1 <= f2 && (0.0..=1.0).contains(&f2) && (0.0..=1.0).contains(&id), "{f1} {f2} {id}");
        }
    }

    /// FNV-1a of the bits of every noise over points spread across signs, lattice boundaries,
    /// −0 and huge values: the constant was taken from the `floor`/`match`/`fn`-pointer
    /// implementation, so the faster one must reproduce every pattern bit for bit. The points
    /// use only basic arithmetic (no `sin`, whose last bits differ between platforms).
    #[test]
    fn noises_match_the_reference_bit_for_bit() {
        const REFERENCE: u64 = 0x67e8_14aa_2127_b333;
        let mut checksum: u64 = 0xcbf2_9ce4_8422_2325;
        let mut add_to_checksum = |value: f32| {
            checksum = (checksum ^ u64::from(value.to_bits())).wrapping_mul(0x0100_0000_01b3);
        };
        let special_coordinates = [0.0, -0.0, 1.0, -1.0, 0.5, -0.5, 1e-7, -1e-7, 8_388_607.5, -8_388_607.5, 8_388_608.0, 3e9, -3e9];
        let mut points: Vec<[f32; 3]> =
            (0..4000).map(|i| [i as f32 * 0.37 - 700.0, ((i * 7919) % 8000) as f32 * 0.01 - 40.0, (i % 97) as f32 * -0.53]).collect();
        points.extend(special_coordinates.iter().flat_map(|&first| special_coordinates.iter().map(move |&second| [first, second, first - second])));

        for point in points {
            for seed in [0, 7] {
                add_to_checksum(value(point, seed));
                add_to_checksum(perlin(point, seed));
                let (nearest, second_nearest, cell_id) = cellular(point, seed);
                add_to_checksum(nearest);
                add_to_checksum(second_nearest);
                add_to_checksum(cell_id);
                add_to_checksum(fbm(point, 6, seed, perlin));
                add_to_checksum(fbm(point, 3, seed, value));
            }
        }

        assert_eq!(checksum, REFERENCE, "noise output changed: {checksum:#x}");
    }

    /// A coordinate past the i32 range puts its cell at i32::MAX or MIN; the neighbouring cells
    /// wrap around instead of overflowing (which panics in debug builds).
    #[test]
    fn huge_coordinates_do_not_overflow_the_lattice() {
        for coordinate in [3e9, -3e9, 2_147_483_648.0, -2_147_483_904.0, f32::MAX, f32::MIN, f32::INFINITY, f32::NEG_INFINITY] {
            for point in [[coordinate, 0.5, 0.5], [0.5, coordinate, 0.5], [0.5, 0.5, coordinate], [coordinate, coordinate, coordinate]] {
                let (value_noise, perlin_noise, (nearest, second_nearest, cell_id)) = (value(point, 1), perlin(point, 1), cellular(point, 1));

                // Infinities have no finite position inside a cell
                if coordinate.is_finite() {
                    assert!(
                        [value_noise, perlin_noise, nearest, second_nearest, cell_id].iter().all(|value| (0.0..=1.0).contains(value)),
                        "{point:?}: {value_noise} {perlin_noise} {nearest} {second_nearest} {cell_id}"
                    );
                }
            }
        }
    }

    #[test]
    fn cell_matches_floor_exactly() {
        let reference = |p: f32| {
            let f = p.floor();
            (f as i32, p - f)
        };
        let edge = [0.0, -0.0, 0.5, -0.5, 1.0, -1.0, 1.0 - f32::EPSILON, -1e-30, 8_388_607.5, -8_388_607.5, 8_388_608.0, -8_388_609.0, 3e9, -3e9];
        let all =
            edge.into_iter().chain([f32::INFINITY, f32::NEG_INFINITY, f32::NAN, f32::MAX, f32::MIN]).chain((0..20_000).map(|i| (i as f32 - 10_000.0) * 0.013));

        for coordinate in all {
            let (actual, expected) = (cell(coordinate), reference(coordinate));

            assert!(actual.0 == expected.0 && actual.1.to_bits() == expected.1.to_bits(), "{coordinate}: {actual:?} vs {expected:?}");
        }
    }

    #[test]
    fn seeds_change_the_pattern() {
        let p = [1.3, 2.7, 0.4];
        assert_ne!(value(p, 1), value(p, 2));
    }

    #[test]
    fn value_noise_is_continuous() {
        let a = value([0.5, 0.5, 0.5], 0);
        let b = value([0.5001, 0.5, 0.5], 0);
        assert!((a - b).abs() < 1e-2);
    }
}
