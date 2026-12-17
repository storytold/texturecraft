//! One configured library alpha image the render cache keeps

use std::sync::{Arc, OnceLock};

use super::{AlphaImage, LibraryAlphaParams};

/// A library alpha rendered with `params` at `side`, filled once by whichever caller renders it first
pub(super) struct CachedAlpha {
    pub(super) id: String,
    pub(super) params: LibraryAlphaParams,
    pub(super) side: usize,
    pub(super) image: Arc<OnceLock<Arc<AlphaImage>>>,
}
