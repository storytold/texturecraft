use texturecraft_texel::TILE_AREA;

const STENCIL_MASK_WORDS: usize = TILE_AREA / u64::BITS as usize;

/// Accumulated cross-resolution stroke contributions for one destination tile across batches.
pub(super) struct ResampledTile {
    pub(super) alpha: Vec<f32>,
    pub(super) values: Option<Vec<[f32; 3]>>,
    stencil_mask: [u64; STENCIL_MASK_WORDS],
    pub(super) has_contributions: bool,
}

impl ResampledTile {
    pub(super) fn new(track_values: bool) -> Self {
        Self {
            alpha: vec![0.0; TILE_AREA],
            values: track_values.then(|| vec![[0.0; 3]; TILE_AREA]),
            stencil_mask: [0; STENCIL_MASK_WORDS],
            has_contributions: false,
        }
    }

    pub(super) fn mark_stencil_color(&mut self, texel_index: usize) {
        if let Some(word) = self.stencil_mask.get_mut(texel_index / u64::BITS as usize) {
            *word |= 1u64 << (texel_index % u64::BITS as usize);
        }
    }

    pub(super) fn has_stencil_color(&self, texel_index: usize) -> bool {
        self.stencil_mask.get(texel_index / u64::BITS as usize).is_some_and(|word| (*word & (1u64 << (texel_index % u64::BITS as usize))) != 0)
    }
}
