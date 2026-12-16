use texturecraft_paint::StampSource;

use super::{Dab, GpuBrushStroke, TileDabs, Tiles};

/// Ordinary brush dispatch groups by tile. Smudge reads and deposits one stamp at a time.
pub(super) enum DabBatch {
    Brush { dabs: Vec<Dab>, bins: TileDabs },
    Smudge(Vec<(Dab, Tiles, Option<StampSource>)>),
}

impl DabBatch {
    pub(super) fn new(smudge: bool) -> Self {
        if smudge { Self::Smudge(Vec::new()) } else { Self::Brush { dabs: Vec::new(), bins: TileDabs::new() } }
    }

    pub(super) fn push(&mut self, dab: Dab, tiles: Tiles, source: Option<StampSource>) {
        match self {
            Self::Brush { dabs, bins } => bin_dab(dabs, bins, dab, tiles),
            Self::Smudge(stamps) => stamps.push((dab, tiles, source)),
        }
    }

    /// UV coverage visits each tile once, so only Smudge needs to collect a tile set.
    pub(super) fn push_uv(&mut self, dab: Dab, tiles: impl Iterator<Item = (u32, u32)>, source: Option<StampSource>) {
        match self {
            Self::Brush { dabs, bins } => bin_dab(dabs, bins, dab, tiles),
            Self::Smudge(stamps) => stamps.push((dab, tiles.collect(), source)),
        }
    }

    pub(super) fn paint(self, stroke: &mut GpuBrushStroke, uv: bool) -> Result<Tiles, String> {
        match self {
            Self::Brush { dabs, bins } => {
                stroke.dispatch(&bins, &dabs, uv)?;
                Ok(bins.into_keys().collect())
            }
            Self::Smudge(stamps) => {
                let mut touched = Tiles::new();
                for (_, tiles, _) in &stamps {
                    touched.extend(tiles);
                }

                stroke.smudge_stamps(stamps, uv)?;
                Ok(touched)
            }
        }
    }
}

fn bin_dab(dabs: &mut Vec<Dab>, bins: &mut TileDabs, dab: Dab, tiles: impl IntoIterator<Item = (u32, u32)>) {
    let index = dabs.len() as u32;
    dabs.push(dab);
    for tile in tiles {
        bins.entry(tile).or_default().push(index);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{TILE, Vec2, Zeroable, covered_tiles};
    use super::{Dab, DabBatch};

    #[test]
    fn uv_brush_keeps_tile_order_and_dab_order_when_coverage_overlaps() {
        let tile = TILE as f32;
        let size = Vec2::splat(2.0 * tile);
        let mut batch = DabBatch::new(false);

        batch.push_uv(
            Dab { seed: 10, ..Dab::zeroed() },
            covered_tiles(Vec2::new(tile - 2.0, tile + 2.0), Vec2::new(tile + 2.0, tile + 6.0), size),
            None,
        );
        batch.push_uv(Dab { seed: 20, ..Dab::zeroed() }, covered_tiles(Vec2::splat(tile + 2.0), Vec2::splat(tile - 2.0), size), None);
        batch.push_uv(Dab { seed: 30, ..Dab::zeroed() }, covered_tiles(Vec2::splat(tile - 2.0), Vec2::splat(tile + 2.0), size), None);

        let DabBatch::Brush { dabs, bins } = batch else { panic!("expected ordinary brush batching") };
        assert_eq!(dabs.into_iter().map(|dab| dab.seed).collect::<Vec<_>>(), [10, 20, 30]);
        assert_eq!(bins.into_iter().collect::<Vec<_>>(), [((0, 0), vec![2]), ((0, 1), vec![0, 2]), ((1, 0), vec![2]), ((1, 1), vec![0, 2])]);
    }
}
