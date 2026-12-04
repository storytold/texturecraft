//! The nearest cell border of a jittered lattice, which cracks and dried splash creases are drawn along

use texturecraft_texel::noise;

use super::super::len;
use super::FAR;

/// The nearest cell border of a jittered lattice at a point
pub(super) struct CrackBorder {
    /// Distance to the border, in cells
    pub(super) distance: f32,
    /// The point's cell
    pub(super) cell: [i32; 2],
    /// The offset from the point to its cell's site
    pub(super) to_site: [f32; 2],
    /// The cell across the nearest border
    neighbour: [i32; 2],
    /// Distance to the cell's own site, in cells
    pub(super) site_distance: f32,
}

impl CrackBorder {
    /// The nearest site to (px, py), then the nearest bisector to it over the 5x5 cells round that site
    pub(super) fn nearest(px: f32, py: f32, seed: u32) -> Self {
        let (ix, iy) = (px.floor() as i32, py.floor() as i32);
        let (fx, fy) = (px - ix as f32, py - iy as f32);

        let (mut best, mut cell, mut to_site) = (FAR, [ix, iy], [0.0f32, 0.0f32]);
        for ring in [1i32, 2] {
            // A site two cells away is more than a cell from the point, so that ring matters only when the 3x3 cells hold no site within one
            if ring == 2 && best < 1.0 {
                break;
            }

            for dj in -ring..=ring {
                for di in -ring..=ring {
                    let seen_in_the_inner_ring = ring == 2 && di.abs().max(dj.abs()) < 2;
                    if seen_in_the_inner_ring {
                        continue;
                    }

                    let candidate = [ix + di, iy + dj];
                    let candidate_site = site(candidate, seed);
                    let offset = [di as f32 + candidate_site[0] - fx, dj as f32 + candidate_site[1] - fy];
                    let squared_distance = offset[0] * offset[0] + offset[1] * offset[1];
                    if squared_distance < best {
                        (best, cell, to_site) = (squared_distance, candidate, offset);
                    }
                }
            }
        }

        let (mut distance, mut neighbour) = (FAR, cell);
        for dj in -2..=2 {
            for di in -2..=2 {
                if di == 0 && dj == 0 {
                    continue;
                }

                let other = [cell[0] + di, cell[1] + dj];
                let other_site = site(other, seed);
                let offset = [(other[0] - ix) as f32 + other_site[0] - fx, (other[1] - iy) as f32 + other_site[1] - fy];
                let between = [offset[0] - to_site[0], offset[1] - to_site[1]];
                // The distance from the point to the bisector between the two sites
                let bisector_distance =
                    ((to_site[0] + offset[0]) * 0.5 * between[0] + (to_site[1] + offset[1]) * 0.5 * between[1]) / (len(between[0], between[1]) + 1e-9);
                if bisector_distance < distance {
                    (distance, neighbour) = (bisector_distance, other);
                }
            }
        }

        CrackBorder { distance, cell, to_site, neighbour, site_distance: best.sqrt() }
    }

    /// A hash both cells of the border share
    pub(super) fn shared_hash(&self, k: i32, seed: u32) -> f32 {
        let (cell, neighbour) = (self.cell, self.neighbour);
        // Symmetric in the two cells; 3 and 5 tell most directions between them apart, and 100 keeps clear of the per-cell hash slots
        let pair = (cell[0] - neighbour[0]) * 3 + (cell[1] - neighbour[1]) * 5;
        noise::cell_hash(cell[0] + neighbour[0], cell[1] + neighbour[1], 100 + k + pair * pair, seed)
    }
}

/// The jittered site of `cell`, as an offset inside it
fn site(cell: [i32; 2], seed: u32) -> [f32; 2] {
    [noise::cell_hash(cell[0], cell[1], 0, seed), noise::cell_hash(cell[0], cell[1], 1, seed)]
}

#[cfg(test)]
mod tests {
    use super::CrackBorder;

    #[test]
    fn a_point_is_never_past_its_own_cell_s_border() {
        // Lattice corners where every site of the 3x3 cells lies over a cell away and one two cells off is nearer (about one corner in two thousand)
        const SPARSE_CORNERS: [(u32, [f32; 2]); 3] = [(30, [188.0, 5.0]), (31, [60.0, 12.0]), (29, [248.0, 35.0])];
        const STEPS: usize = 64;
        for (seed, corner) in SPARSE_CORNERS {
            // Half a cell each way round the corner
            let along = |k: usize| (k as f32 + 0.5) / STEPS as f32 - 0.5;
            let lowest = (0..STEPS * STEPS)
                .map(|i| CrackBorder::nearest(corner[0] + along(i % STEPS), corner[1] + along(i / STEPS), seed).distance)
                .fold(f32::MAX, f32::min);
            assert!(lowest > -1e-4, "seed {seed}: a point sits {lowest} cells past its border");
        }
    }
}
