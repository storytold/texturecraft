use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// How far a texture library's worker is, and the user's wish to stop it
#[derive(Default)]
pub(crate) struct MaterialLibraryProgress {
    done: AtomicUsize,
    /// 0 while the library is searched
    total: AtomicUsize,
    stop: AtomicBool,
}

impl MaterialLibraryProgress {
    pub(crate) fn start(&self, total: usize) {
        self.total.store(total, Ordering::Relaxed);
    }

    pub(crate) fn advance(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn fraction(&self) -> Option<f32> {
        let total = self.total.load(Ordering::Relaxed);
        (total > 0).then(|| self.done.load(Ordering::Relaxed) as f32 / total as f32)
    }

    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub(crate) fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}
