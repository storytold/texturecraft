use std::sync::{
    OnceLock,
    mpsc::{self, Receiver, TryRecvError},
};

use texturecraft_engine::core::LayerId;
use texturecraft_engine::{Session, ViewportOverview};

use super::CompositeKey;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct OverviewKey {
    pub(super) set: usize,
    pub(super) mask: Option<LayerId>,
    pub(super) composite: CompositeKey,
    pub(super) revision: u64,
    pub(super) solo: Option<(LayerId, bool)>,
}

impl OverviewKey {
    fn same_view(self, other: Self) -> bool {
        self.set == other.set
            && self.mask == other.mask
            && self.solo == other.solo
            && self.composite.mesh == other.composite.mesh
            && self.composite.size == other.composite.size
            && self.composite.shift == other.composite.shift
    }
}

#[derive(Default)]
pub(super) struct ColdOverview {
    worker: Option<(OverviewKey, Receiver<Option<ViewportOverview>>)>,
    completed: Option<OverviewKey>,
}

impl ColdOverview {
    /// Keep a single job in flight and sample the most recent request when it finishes.
    pub(super) fn poll(&mut self, session: &Session, wanted: Option<OverviewKey>) -> Option<(usize, ViewportOverview)> {
        if self.completed != wanted {
            self.completed = None;
        }
        if let Some((key, receiver)) = &self.worker {
            match receiver.try_recv() {
                Err(TryRecvError::Empty) => return None,
                result => {
                    let key = *key;
                    self.worker = None;
                    // Progress through completed images during a continuous drag. Never reuse
                    // an image from a different view, or overwrite a ready GPU material.
                    if wanted.is_some_and(|wanted| key.same_view(wanted)) {
                        self.completed = Some(key);
                        return result.ok().flatten().map(|image| (key.set, image));
                    }
                }
            }
        }
        let key = wanted.filter(|key| self.completed != Some(*key))?;
        let job = session.viewport_overview_job(key.set, key.mask, 128)?;
        // The shader compiler can occupy the ordinary worker pool.
        static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
        let pool = POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(1).thread_name(|_| "viewport preview".into()).build().ok()).as_ref()?;
        let (send, receive) = mpsc::sync_channel(1);
        self.worker = Some((key, receive));
        pool.spawn(move || {
            let image = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)).ok().flatten();
            let _ = send.send(image);
        });
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use texturecraft_engine::{execute, geom::primitives};

    #[test]
    fn worker_previews_the_captured_mask_revision() {
        let mut session = Session::new_project("overview", primitives::plane(1.0, 1), "builtin:plane", None, 256).unwrap();
        execute(&mut session, "layer.add.fill", &json!({})).unwrap();
        let layer = session.selected_layer().unwrap();
        execute(&mut session, "mask.add.black", &json!({})).unwrap();
        let effect = execute(&mut session, "effect.add.fill", &json!({"value":0.25})).unwrap()["effect"].as_u64().unwrap();
        let first = session.viewport_overview_job(0, Some(layer), 128).unwrap();
        execute(&mut session, "effect.set", &json!({"effect":effect,"uniform":0.75})).unwrap();
        let last = session.viewport_overview_job(0, Some(layer), 128).unwrap();
        let pixel = |image| {
            let Some(ViewportOverview::Mask { size, rgba }) = image else { panic!("expected a mask") };
            assert_eq!(size, (128, 128));
            rgba[(64 * 128 + 64) * 4]
        };
        assert_eq!(pixel(first()), 64);
        assert_eq!(pixel(last()), 191);
    }
}
