use super::{Arc, AtomicUsize, OnceLock, Ordering};

/// Counts a frame's queued composite until submission completes or the frame is dropped.
pub(super) struct CompositeWork {
    pub(super) in_flight: Arc<AtomicUsize>,
    pub(super) timing: Option<(f64, Arc<OnceLock<String>>)>,
}

impl CompositeWork {
    /// A deferred draw can span several submissions. Only the first successful completion reports it.
    pub(super) fn complete(self, submitted_ms: f64) {
        if let Some((started, message)) = &self.timing {
            message.get_or_init(|| {
                let elapsed = crate::now_ms() - started;
                let cpu_ms = submitted_ms - started;
                format!("GPU layer work completed in {elapsed:.0} ms since viewport update started (CPU preparation and submission {cpu_ms:.0} ms)")
            });
        }
    }
}

impl Drop for CompositeWork {
    fn drop(&mut self) {
        self.in_flight.fetch_sub(1, Ordering::AcqRel);
    }
}
