use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use texturecraft_texel::{TILE, TILE_AREA, TileImage};

use crate::brush_device::{BrushTiles, DeviceStroke, ProjectedTiles};

/// Device stroke returning a full-coverage canvas and constant stencil projection while counting projection batches
pub(super) struct BatchedProjectionStroke {
    pub(super) size: (u32, u32),
    pub(super) color: [f32; 4],
    pub(super) projection_batches: Arc<AtomicUsize>,
}

impl BatchedProjectionStroke {
    fn all_tiles(&self) -> BrushTiles {
        (0..self.size.1 / TILE).flat_map(|y| (0..self.size.0 / TILE).map(move |x| (x, y))).collect()
    }
}

impl DeviceStroke for BatchedProjectionStroke {
    fn append_world(&mut self, _: &[texturecraft_paint::Stamp], _: bool) -> Result<BrushTiles, String> {
        Ok(self.all_tiles())
    }

    fn append_uv(&mut self, _: &[texturecraft_paint::UvStamp]) -> Result<BrushTiles, String> {
        Ok(self.all_tiles())
    }

    fn read_alpha(&self, tiles: &BrushTiles) -> Result<TileImage, String> {
        let mut alpha = TileImage::new(self.size.0, self.size.1, 1);
        let full = Arc::new(vec![u16::MAX; TILE_AREA]);
        for &(x, y) in tiles {
            alpha.set_tile(x, y, Some(Arc::clone(&full)));
        }
        Ok(alpha)
    }

    fn read_projection(&self, tiles: &BrushTiles) -> Result<ProjectedTiles, String> {
        self.projection_batches.fetch_add(1, Ordering::Relaxed);
        let tile_data = vec![self.color; TILE_AREA];
        Ok(tiles.iter().map(|&tile| (tile, tile_data.clone())).collect())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
