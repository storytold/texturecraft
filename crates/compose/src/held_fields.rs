use std::collections::BTreeSet;
use std::sync::Arc;

use crate::below::StackKey;
use crate::eval::Fields;
use crate::whole_set_fields::WholeSetFields;

/// Neighbourhood-filter fields kept between the composites of one pass.
pub(crate) struct HeldFields {
    /// Everything the fields read.
    pub key: Arc<StackKey>,
    /// The working size they were built at.
    pub size: (u32, u32),
    /// The tiles every layer's fields hold.
    pub stack_tiles: BTreeSet<(u32, u32)>,
    /// The tiles the hot layer's fields hold (the same tiles when the stack was not split).
    pub hot_tiles: BTreeSet<(u32, u32)>,
    /// Whether every stack layer's held fields already cover the whole texture set
    pub stack_whole_set: bool,
    /// Whether the hot layer's held fields already cover the whole texture set
    pub hot_whole_set: bool,
    pub fields: Arc<Fields>,
    /// Individual whole-set fields and intermediate stages reusable across blocks even when local fields are present
    pub whole: WholeSetFields,
}

impl std::fmt::Debug for HeldFields {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeldFields").field("stack_tiles", &self.stack_tiles.len()).field("hot_tiles", &self.hot_tiles.len()).finish_non_exhaustive()
    }
}
