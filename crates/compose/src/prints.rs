//! Goose-eye twill, Diamond brocade, Houndstooth and Chevron: flat two-tone woven prints, one motif per repeat, with woven-thread shading that can be laid over them

use texturecraft_geom::glam::Vec2;

use crate::pattern_look::lattice_cell;

/// The threads per motif of the thread shading: Goose-eye, Diamond brocade, Houndstooth, and Chevron's threads per column (four make one twill step)
const GOOSE_EYE_THREADS: f32 = 32.0;
const BROCADE_THREADS: f32 = 32.0;
const HOUNDSTOOTH_THREADS: f32 = 16.0;
const CHEVRON_THREADS: u32 = 2;

/// The thread shading: how dark the gaps between threads are, and the print's tones under fully shaded threads
const THREAD_GAP: f32 = 0.55;
const SHADED_DARK: f32 = 0.12;
const SHADED_RANGE: f32 = 0.8;

/// A thread's cross-section: how sharply its crown rounds, and its height at its ends against its middle (end plus swell is 1)
const THREAD_CROWN_POWER: f32 = 0.6;
const THREAD_END: f32 = 0.75;
const THREAD_SWELL: f32 = 0.25;

/// How far every print's motif is moved across and down, in motifs: well under a texel, it keeps the prints' straight and diagonal edges off the whole fractions of a motif that texel centres fall on, where rounding would decide the side
const MOTIF_SHIFT: Vec2 = Vec2::new(1.0 / 3000.0, 1.0 / 7000.0);

/// Goose-eye: where the bands start along the chevrons, and the light lines' width along the motif's centre and sides
const BAND_PHASE: f32 = 0.16;
const GOOSE_EYE_LINE: f32 = 0.03;

/// Diamond brocade: the corner diamonds' and the edge diamonds' half-diagonals, in motifs
const CORNER_DIAMOND: f32 = 0.25;
const EDGE_DIAMOND: f32 = 0.1;

/// Goose-eye twill at `point` (in motifs): chevrons mirrored across the motif's centre line and folded top to bottom into diamonds, `bands` light bands of `width` per half motif
pub(crate) fn goose_eye(point: Vec2, bands: u32, width: f32, threads: f32) -> f32 {
    let point = point + MOTIF_SHIFT;
    let (_, x) = lattice_cell(point.x);
    let (_, y) = lattice_cell(point.y);
    let across = (x - 0.5).abs();
    let fold = y.min(1.0 - y);
    let bands = bands as f32;
    let (_, band) = lattice_cell((across - fold + BAND_PHASE) * bands);
    let edge = across < GOOSE_EYE_LINE || across > 0.5 - GOOSE_EYE_LINE;
    let light = band < width || edge;
    shaded(point, light, threads, GOOSE_EYE_THREADS)
}

/// Diamond brocade at `point` (in motifs): two crossing diagonal bars `width` wide reaching `length` from the centre, a diamond at each corner and edge, the bars and corners split by light lines `split` wide
pub(crate) fn diamond_brocade(point: Vec2, width: f32, length: f32, split: f32, threads: f32) -> f32 {
    let point = point + MOTIF_SHIFT;
    let (_, x) = lattice_cell(point.x);
    let (_, y) = lattice_cell(point.y);
    let (u, v) = (x - 0.5, y - 0.5);
    let (rising, falling) = ((u + v).abs(), (u - v).abs());
    let arms = (falling < width && rising < length) || (rising < width && falling < length);
    let arm_line = arms && rising.min(falling) < split;

    // The corner nearest the point, and the edges' midpoints
    let corner_u = if x < 0.5 { x } else { x - 1.0 };
    let corner_v = if y < 0.5 { y } else { y - 1.0 };
    let corner = corner_u.abs() + corner_v.abs() < CORNER_DIAMOND;
    let corner_line = corner && (corner_u + corner_v).abs().min((corner_u - corner_v).abs()) < split;
    let edge = u.abs() + corner_v.abs() < EDGE_DIAMOND || corner_u.abs() + v.abs() < EDGE_DIAMOND;

    let dark = (arms && !arm_line) || (corner && !corner_line) || edge;
    shaded(point, !dark, threads, BROCADE_THREADS)
}

/// Houndstooth at `point` (in motifs): a dark quarter, a light quarter and two quarters of diagonal bands, `teeth` bands each, that make the teeth
pub(crate) fn houndstooth(point: Vec2, teeth: u32, threads: f32) -> f32 {
    let point = point + MOTIF_SHIFT;
    let (_, x) = lattice_cell(point.x);
    let (_, y) = lattice_cell(point.y);
    let (right, low) = (x >= 0.5, y >= 0.5);
    let (_, band) = lattice_cell((x + y) * 2.0 * teeth as f32);
    let banded = band >= 0.5;
    let dark = match (right, low) {
        (false, true) => true,
        (true, false) => false,
        (true, true) => !banded,
        (false, false) => banded,
    };
    shaded(point, !dark, threads, HOUNDSTOOTH_THREADS)
}

/// Chevron at `point` (in motifs): `columns` columns of cells each side of a V, each column's dashes (`dash` cells long, as long a gap) one cell lower than the last, then back up; the rows are a whole number of dash steps per motif so it repeats
pub(crate) fn chevron(point: Vec2, columns: u32, dash: u32, threads: f32) -> f32 {
    let point = point + MOTIF_SHIFT;
    let wide = 2 * columns;
    let tall = chevron_rows(columns, dash);
    let (column, _) = lattice_cell(point.x * wide as f32);
    let (row, _) = lattice_cell(point.y * tall as f32);
    let (columns, dash) = (columns as i32, dash as i32);
    let column_in_motif = column.rem_euclid(2 * columns);
    let step = if column_in_motif < columns { columns - 1 - column_in_motif } else { column_in_motif - columns + dash };
    let dark = row.wrapping_sub(step).rem_euclid(2 * dash) < dash;
    shaded(point, !dark, threads, (wide * CHEVRON_THREADS * 2) as f32)
}

/// The rows of cells per Chevron motif: as near its columns as a whole number of dash-and-gap steps comes, so the cells stay close to square
pub(crate) fn chevron_rows(columns: u32, dash: u32) -> u32 {
    let step = 2 * dash;
    step * ((2 * columns + dash) / step).max(1)
}

/// A print's tone, light or dark, with woven threads shading it by `threads` (0 flat, 1 fully): `count` threads per motif, two over and two under
fn shaded(point: Vec2, light: bool, threads: f32, count: f32) -> f32 {
    let print = if light { 1.0 } else { 0.0 };
    if threads <= 0.0 {
        return print;
    }

    let (i, across) = lattice_cell(point.x * count);
    let (j, down) = lattice_cell(point.y * count);
    let warp = i.wrapping_add(j).rem_euclid(4) < 2;
    let (over, along) = if warp { (across, down) } else { (down, across) };
    let crown = (over * std::f32::consts::PI).sin().powf(THREAD_CROWN_POWER) * (THREAD_END + THREAD_SWELL * (along * std::f32::consts::PI).sin());
    let thread = THREAD_GAP + (1.0 - THREAD_GAP) * crown;
    let woven = (SHADED_DARK + SHADED_RANGE * print) * thread;
    print + (woven - print) * threads
}

#[cfg(test)]
mod tests {
    use texturecraft_core::PatternLook;

    use super::*;

    fn grid(look: impl Fn(Vec2) -> f32) -> Vec<f32> {
        (0..64 * 64).map(|i| look(Vec2::new((i % 64) as f32 + 0.5, (i / 64) as f32 + 0.5) / 64.0)).collect()
    }

    fn dark_share(values: &[f32]) -> f32 {
        values.iter().filter(|v| **v < 0.5).count() as f32 / values.len() as f32
    }

    #[test]
    fn houndstooth_is_half_dark_and_its_teeth_point_into_the_light() {
        let values = grid(|p| houndstooth(p, 1, 0.0));
        assert!((dark_share(&values) - 0.5).abs() < 0.03, "half dark: {}", dark_share(&values));

        // The banded quarters carry both tones, the solid ones only one
        let quarter = |x0: usize, y0: usize| (0..32 * 32).map(|i| values[(y0 + i / 32) * 64 + x0 + i % 32]).collect::<Vec<_>>();
        assert!(dark_share(&quarter(0, 32)) > 0.99 && dark_share(&quarter(32, 0)) < 0.01);
        let banded = dark_share(&quarter(32, 32));
        assert!(banded > 0.2 && banded < 0.8, "banded: {banded}");
    }

    #[test]
    fn chevron_dashes_step_down_one_row_per_column_then_back_up() {
        let (columns, dash) = (4, 2);
        let rows = chevron_rows(columns, dash) as f32;
        let wide = (2 * columns) as f32;
        let dark = |column: u32, row: u32| chevron(Vec2::new((column as f32 + 0.5) / wide, (row as f32 + 0.5) / rows), columns, dash, 0.0) < 0.5;
        let first_dark = |column: u32| (0..rows as u32).find(|row| dark(column, *row) && !dark(column, row.wrapping_sub(1).min(rows as u32 - 1)));

        // The left side of the V steps one way, the right side the other
        let starts: Vec<u32> = (0..2 * columns).filter_map(first_dark).collect();
        assert_eq!(starts.len(), (2 * columns) as usize);
        let steps: Vec<i32> = starts.windows(2).map(|w| (w[1] as i32 - w[0] as i32).rem_euclid((2 * dash) as i32)).collect();
        assert!(steps[..columns as usize - 1].iter().all(|s| *s == 2 * dash as i32 - 1), "left side climbs: {steps:?}");
        assert!(steps[columns as usize..].iter().all(|s| *s == 1), "right side drops: {steps:?}");
    }

    #[test]
    fn chevron_rows_hold_whole_steps() {
        for columns in PatternLook::CHEVRON_COLUMNS {
            for dash in PatternLook::DASHES {
                let rows = chevron_rows(columns, dash);
                assert_eq!(rows % (2 * dash), 0, "{columns} columns, dash {dash}: {rows} rows");
                assert!(rows >= 2 * dash);
            }
        }
    }

    #[test]
    fn thread_shading_shades_the_print_without_swapping_its_tones() {
        let flat = grid(|p| goose_eye(p, 4, 0.28, 0.0));
        let woven = grid(|p| goose_eye(p, 4, 0.28, 1.0));
        assert!(flat.iter().all(|v| *v == 0.0 || *v == 1.0));
        assert!(woven.iter().zip(&flat).any(|(w, f)| (w - f).abs() > 0.1), "threads change the print");
        let mean = |values: &[f32], dark: bool| {
            let picked: Vec<f32> = values.iter().zip(&flat).filter(|(_, f)| (**f < 0.5) == dark).map(|(v, _)| *v).collect();
            picked.iter().sum::<f32>() / picked.len() as f32
        };
        assert!(mean(&woven, false) > mean(&woven, true) + 0.3, "light stays lighter than dark");
    }

    #[test]
    fn diamond_brocade_bars_widen_with_width() {
        let narrow = dark_share(&grid(|p| diamond_brocade(p, 0.15, 0.61, 0.028, 0.0)));
        let wide = dark_share(&grid(|p| diamond_brocade(p, 0.3, 0.61, 0.028, 0.0)));
        assert!(wide > narrow + 0.05, "{narrow} -> {wide}");
    }
}
