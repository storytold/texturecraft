use super::{Arc, AtomicBool, Mutex, Ordering, PoisonError, SceneSync};

/// Dropped updates kept for the next drawn view; one more releases them all and the next sync sends everything again
const MAX_DROPPED: usize = 4;

/// Scene updates whose view callback egui dropped unpainted, as it drops the shapes of a pass it discards
/// (`Context::request_discard`). The link already counts each one's work as sent, so the next prepared view applies
/// them, oldest first, before its own: sending everything again instead would restart the layer compositor on every
/// frame whose first pass is discarded, and it would never finish.
#[derive(Clone, Default)]
pub(crate) struct DroppedSyncs {
    syncs: Arc<Mutex<Vec<SceneSync>>>,
}

impl DroppedSyncs {
    /// Keeps `sync` for the next drawn view. With too many waiting (no view is drawn) it releases them all and raises
    /// `lost` ([`super::GpuLink::lost`]), so the next sync sends everything again.
    pub(super) fn keep(&self, sync: SceneSync, lost: &AtomicBool) {
        let released = {
            let mut syncs = self.syncs.lock().unwrap_or_else(PoisonError::into_inner);
            if syncs.len() < MAX_DROPPED {
                syncs.push(sync);
                return;
            }
            std::mem::take(&mut *syncs)
        };
        lost.store(true, Ordering::Release);
        drop((released, sync));
    }

    /// The kept updates, oldest first, leaving none.
    pub(super) fn take(&self) -> Vec<SceneSync> {
        std::mem::take(&mut *self.syncs.lock().unwrap_or_else(PoisonError::into_inner))
    }
}
