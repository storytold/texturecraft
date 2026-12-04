//! Digital camo: square blocks in three flat tones, painted by layers of block rectangles so same-tone rectangles merge into stepped blobs and bars; whole-number maths on the block index, so it tiles

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

mod axis;
mod rectangle_layer;

use axis::Axis;
use rectangle_layer::RectangleLayer;

/// The tones: dark, the mid ground and light (dark written as a fraction: its decimal reads as 1/pi to clippy)
const DARK: f32 = 318.0 / 1000.0;
const GROUND: f32 = 0.44;
const LIGHT: f32 = 0.659;

/// The layers, painted in order: two of big bars a shape cell or two wide, then two of smaller bars and notches half as large
const LAYERS: [RectangleLayer; 4] = [
    RectangleLayer { size: 1.0, drawn: 256 },
    RectangleLayer { size: 1.0, drawn: 256 },
    RectangleLayer { size: 0.5, drawn: 230 },
    RectangleLayer { size: 0.5, drawn: 230 },
];

/// The seed step between layers, and the hash's salts
const LAYER_SEED_STRIDE: u32 = 1013;
const HASH_SEED_SALT: u32 = 0x2545_F491;
const HASH_SEED_STRIDE: u32 = 131;

/// The bits a rectangle's width and height choice is read from, above the bits of its place in the cell
const SIZE_BITS: u32 = 16;

/// `count` × `size` blocks rounded to a whole number, at least 1 (ties to even, as WGSL's round)
fn whole(count: f32, size: f32) -> i64 {
    ((count * size).round_ties_even() as i64).max(1)
}

/// Digital camo at `point` (in repeats): `blocks` blocks across a repeat, rectangles about `shape` blocks across, `tones` the shares of rectangles in the dark and the light tone, `layers` layers painted
pub(crate) fn digital_camo(point: Vec2, blocks: u32, shape: u32, tones: [f32; 2], layers: u32, seed: u32, period: Option<u32>) -> f32 {
    let [dark, light] = tones;
    let per_repeat = i64::from(blocks.max(1));
    let repeat_blocks = period.map(|repeats| i64::from(repeats) * per_repeat).filter(|blocks| *blocks > 0);
    let mut block = [(point.x * per_repeat as f32).floor() as i64, (point.y * per_repeat as f32).floor() as i64];
    if let Some(repeat) = repeat_blocks {
        block = block.map(|index| index.rem_euclid(repeat));
    }

    let mut tone = GROUND;
    for (index, layer) in LAYERS.iter().enumerate().take(layers as usize) {
        let size = whole(shape as f32, layer.size);
        let axis = match repeat_blocks {
            Some(repeat) => Axis::Repeating { blocks: repeat, cells: ((repeat as f32 / size as f32).round_ties_even() as i64).max(1) },
            None => Axis::Endless { size },
        };
        let (widest, narrowest) = (whole(size as f32, 2.0), size);
        let (tallest, shortest) = (size, whole(size as f32, 0.5));
        let layer_seed = seed.wrapping_add((index as u32).wrapping_mul(LAYER_SEED_STRIDE));
        let [home_x, home_y] = block.map(|index| axis.cell(index));

        // A rectangle reaches at most two shape cells right and one down
        for dy in -1..=0 {
            for dx in -2..=0 {
                let (cell_x, cell_y) = (home_x + dx, home_y + dy);
                let [across, down, pick] = noise::pcg3d(
                    axis.wrap(cell_x) as u32 ^ layer_seed.wrapping_mul(HASH_SEED_SALT),
                    axis.wrap(cell_y) as u32,
                    layer_seed.wrapping_mul(HASH_SEED_STRIDE),
                );
                let (start_x, start_y) = (axis.start(cell_x), axis.start(cell_y));
                let (cell_width, cell_height) = (axis.start(cell_x + 1) - start_x, axis.start(cell_y + 1) - start_y);
                let left = i64::from(across % cell_width.max(1) as u32);
                let top = i64::from(down % cell_height.max(1) as u32);
                let width = (narrowest + i64::from((across >> SIZE_BITS) % (widest - narrowest + 1) as u32)).min(axis.start(cell_x + 3) - start_x - left);
                let height = (shortest + i64::from((down >> SIZE_BITS) % (tallest - shortest + 1) as u32)).min(axis.start(cell_y + 2) - start_y - top);

                let (inside_x, inside_y) = (block[0] - start_x - left, block[1] - start_y - top);
                let inside = (0..width).contains(&inside_x) && (0..height).contains(&inside_y);
                if inside && (pick & 255) < layer.drawn {
                    let chance = pick as f32 / u32::MAX as f32;
                    tone = if chance < dark {
                        DARK
                    } else if chance < dark + light {
                        LIGHT
                    } else {
                        GROUND
                    };
                }
            }
        }
    }
    tone
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tone of every block over one repeat of 32 blocks, sampled at the blocks' middles
    fn blocks(dark: f32) -> Vec<Vec<f32>> {
        let side = 32;
        (0..side)
            .map(|y| (0..side).map(|x| digital_camo(Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / side as f32 * 4.0, 8, 4, [dark, 0.3], 4, 3, Some(4))).collect())
            .collect()
    }

    #[test]
    fn digital_camo_paints_shapes_of_several_blocks_not_salt() {
        let rows = blocks(0.34);
        let tones = |rows: &[Vec<f32>], tone: f32| rows.iter().flatten().filter(|value| **value == tone).count();
        assert!([DARK, GROUND, LIGHT].iter().all(|tone| tones(&rows, *tone) > 0), "all three tones show");

        // Neighbours across share a tone far more often than blocks drawn at random with the same shares would
        let pairs = rows.iter().map(|row| row.len() - 1).sum::<usize>() as f32;
        let same = rows.iter().map(|row| row.windows(2).filter(|pair| pair[0] == pair[1]).count()).sum::<usize>() as f32 / pairs;
        let blocks_total = (rows.len() * rows[0].len()) as f32;
        let salt = [DARK, GROUND, LIGHT].iter().map(|tone| (tones(&rows, *tone) as f32 / blocks_total).powi(2)).sum::<f32>();
        assert!(same > 1.5 * salt, "neighbours share a tone {same}, at random {salt}");
        assert!(tones(&blocks(0.6), DARK) > tones(&blocks(0.1), DARK), "Dark paints more shapes dark");
    }
}
