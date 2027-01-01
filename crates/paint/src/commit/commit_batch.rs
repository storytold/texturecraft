use std::collections::{BTreeMap, BTreeSet};

use rayon::prelude::*;
use texturecraft_compose::{MaskGray, PixelStore};
use texturecraft_core::{Channel, LayerId};
use texturecraft_texel::TileImage;

use super::{Blend, CommitSource, PendingTiles, StagedImage, Staging, commit_channels, layer_blend, mask_blend, mask_value, over_with_pending};

type BatchChannel<'a> = (Channel, &'a mut TileImage, Option<StagedImage>, PendingTiles);

/// Accumulates a multi-batch commit (such as chunked GPU stencil readbacks) so cross-resolution
/// destination tiles blend once after every contributing source batch has arrived.
#[derive(Default)]
pub struct CommitBatch {
    remaining: BTreeSet<(u32, u32)>,
    pending: BTreeMap<Option<Channel>, PendingTiles>,
}

impl CommitBatch {
    /// Start a batched commit covering `all_tiles` across subsequent batch calls.
    pub fn new(all_tiles: &BTreeSet<(u32, u32)>) -> Self {
        Self { remaining: all_tiles.clone(), pending: BTreeMap::new() }
    }

    /// Commit one source batch into paint layer `layer`.
    pub fn commit_layer(
        &mut self,
        pixels: &mut PixelStore,
        layer: LayerId,
        size: (u32, u32),
        values: &BTreeMap<Channel, [f32; 3]>,
        src: CommitSource,
        staging: &mut Staging,
    ) {
        let mut channels = commit_channels(pixels, layer, values, src.erase);
        if let Some(alphas) = src.carried_alpha {
            channels.retain(|channel| {
                self.pending.contains_key(&Some(*channel)) || alphas.get(channel).is_none_or(|alpha| src.tiles.iter().any(|&(x, y)| alpha.is_allocated(x, y)))
            });
        }

        for &c in &channels {
            pixels.layers.entry((layer, c)).or_insert_with(|| TileImage::new(size.0, size.1, c.components() + 1));
        }

        let batch_tiles = self.take_batch_tiles(src.tiles);
        let remaining = &self.remaining;
        let batch_src = CommitSource { tiles: &batch_tiles, ..src };

        let mut images: Vec<BatchChannel<'_>> = pixels
            .layers
            .iter_mut()
            .filter(|((id, c), _)| *id == layer && channels.contains(c))
            .map(|((_, c), img)| (*c, img, staging.take(Some(*c)), self.pending.remove(&Some(*c)).unwrap_or_default()))
            .collect();

        images.par_iter_mut().for_each(|(c, img, staged, pending)| {
            over_with_pending(img, &layer_blend(*c, values, &batch_src), &batch_src, staged.take(), pending, remaining);
        });

        for (c, _, _, pending) in images {
            if !pending.is_empty() {
                self.pending.insert(Some(c), pending);
            }
        }
    }

    /// Commit one source batch into mask paint effect `effect`.
    pub fn commit_mask(&mut self, pixels: &mut PixelStore, effect: LayerId, size: (u32, u32), gray: &MaskGray, src: CommitSource, staging: &mut Staging) {
        let img = pixels.masks.entry(effect).or_insert_with(|| TileImage::new(size.0, size.1, 2));
        let batch_tiles = self.take_batch_tiles(src.tiles);
        let remaining = &self.remaining;
        let batch_src = CommitSource { tiles: &batch_tiles, ..src };
        let value = mask_value(gray);
        let blend = Blend { carried: batch_src.carried_mask, ..mask_blend(gray, &value) };
        let mut pending = self.pending.remove(&None).unwrap_or_default();

        over_with_pending(img, &blend, &batch_src, staging.take(None), &mut pending, remaining);

        if !pending.is_empty() {
            self.pending.insert(None, pending);
        }
    }

    fn take_batch_tiles(&mut self, tiles: &BTreeSet<(u32, u32)>) -> BTreeSet<(u32, u32)> {
        let batch_tiles: BTreeSet<(u32, u32)> = tiles.intersection(&self.remaining).copied().collect();
        for tile in &batch_tiles {
            self.remaining.remove(tile);
        }
        batch_tiles
    }

    #[cfg(test)]
    pub(super) fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }
}
