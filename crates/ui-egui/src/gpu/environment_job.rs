//! Filtering the viewport environment on a worker thread, so picking one never stalls a frame; the last few are kept for switching back

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use texturecraft_engine::compose::ImageRes;
use texturecraft_render::ibl::PreparedEnvironment;

use super::environment_key::EnvironmentKey;
use super::environment_worker::{Prepare, Request, Wake, run};
use super::environment_worker_state::EnvironmentWorkerState;

/// Filtered environments kept: the shown one and the last two, about 21 MB each for a 2K image
const KEPT: usize = 3;

/// The viewport's environment filtering: at most one job running and one waiting, results kept by environment
pub struct EnvironmentJob {
    shared: Arc<Mutex<EnvironmentWorkerState>>,
    prepare: Prepare,
    wake: Wake,
    /// Filtered environments, least recently used first
    kept: VecDeque<(EnvironmentKey, Arc<PreparedEnvironment>)>,
    /// The environment the renderer shows
    shown: Option<EnvironmentKey>,
}

impl EnvironmentJob {
    /// Filters with [`PreparedEnvironment::new`] and calls `wake` when a result is ready
    pub fn new(wake: Wake) -> EnvironmentJob {
        Self::with(Arc::new(PreparedEnvironment::new), wake)
    }

    fn with(prepare: Prepare, wake: Wake) -> EnvironmentJob {
        EnvironmentJob { shared: Arc::default(), prepare, wake, kept: VecDeque::new(), shown: None }
    }

    /// Environment `name` showing `image` is wanted: its filtered levels to show now, else None (shown already, or the old one stays while it filters)
    pub fn poll(&mut self, name: &str, image: Option<Arc<ImageRes>>) -> Option<Arc<PreparedEnvironment>> {
        // Every frame asks: the one already shown is answered without building a key
        if self.shown.as_ref().is_some_and(|shown| shown.is(name, image.as_ref())) {
            return None;
        }

        let done = std::mem::take(&mut self.lock().done);
        for (finished, prepared) in done {
            self.keep(finished, prepared);
        }

        // An environment whose image is gone never shows again
        self.kept.retain(|(kept, _)| kept.is_live());

        let key = EnvironmentKey::new(name, image.as_ref());
        if let Some(index) = self.kept.iter().position(|(kept, _)| *kept == key) {
            let entry = self.kept.remove(index)?;
            let prepared = Arc::clone(&entry.1);
            self.kept.push_back(entry);
            self.shown = Some(key);
            return Some(prepared);
        }

        self.request((key, image));
        None
    }

    /// The renderer lost what it showed (a new device): the next poll gives the wanted environment again
    pub fn forget_shown(&mut self) {
        self.shown = None;
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, EnvironmentWorkerState> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep(&mut self, key: EnvironmentKey, prepared: Arc<PreparedEnvironment>) {
        self.kept.retain(|(kept, _)| *kept != key);
        self.kept.push_back((key, prepared));
        while self.kept.len() > KEPT {
            self.kept.pop_front();
        }
    }

    /// Filters `request` next, unless it is already being filtered; a waiting older request is dropped
    fn request(&self, request: Request) {
        let mut shared = self.lock();
        if shared.running.as_ref() == Some(&request.0) {
            shared.pending = None;
            return;
        }

        if shared.running.is_some() {
            shared.pending = Some(request);
            return;
        }

        shared.running = Some(request.0.clone());
        drop(shared);

        // A thread that can't start drops its job, so the request is filtered here instead of staying "running" forever
        #[cfg(not(target_arch = "wasm32"))]
        let request = {
            let (shared, prepare, wake) = (Arc::clone(&self.shared), Arc::clone(&self.prepare), Arc::clone(&self.wake));
            let queued = request.clone();
            match std::thread::Builder::new().name("environment filter".into()).spawn(move || run(&shared, &prepare, &wake, queued)) {
                Ok(_) => return,
                Err(error) => {
                    log::warn!("No thread to filter the environment on ({error}); filtering it on the UI thread");
                    request
                }
            }
        };

        // The browser has no threads: filter here (it keeps the cheap filter there)
        run(&self.shared, &self.prepare, &self.wake, request);
    }
}

impl Default for EnvironmentJob {
    fn default() -> EnvironmentJob {
        Self::new(Arc::new(|| {}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use texturecraft_render::ibl::{EnvLight, LodCurve};

    fn prepared(name: &str) -> PreparedEnvironment {
        PreparedEnvironment {
            name: name.to_owned(),
            is_image: false,
            levels: vec![(1, 1, vec![0; 8])],
            backdrop_levels: 0,
            curve: LodCurve::Linear,
            sh: [[0.0; 3]; 9],
            light: EnvLight::Fixed,
        }
    }

    /// A job whose filter waits for a go from the test for each environment, and reports which environments it filtered
    fn gated() -> (EnvironmentJob, mpsc::Sender<()>, mpsc::Receiver<String>) {
        let (go, gate) = mpsc::channel::<()>();
        let (filtered, record) = mpsc::channel::<String>();
        let gate = Mutex::new(gate);
        let prepare: Prepare = Arc::new(move |name, _| {
            let _ = gate.lock().unwrap().recv();
            let _ = filtered.send(name.to_owned());
            prepared(name)
        });
        (EnvironmentJob::with(prepare, Arc::new(|| {})), go, record)
    }

    /// Polls `name` showing `image` until its result is there
    fn wait_for_image(job: &mut EnvironmentJob, name: &str, image: Option<Arc<ImageRes>>) -> Arc<PreparedEnvironment> {
        for _ in 0..5000 {
            if let Some(prepared) = job.poll(name, image.clone()) {
                return prepared;
            }

            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("{name} was never filtered");
    }

    fn wait_for(job: &mut EnvironmentJob, name: &str) -> Arc<PreparedEnvironment> {
        wait_for_image(job, name, None)
    }

    /// Picking A, then B, then A again while A is being filtered: B is never filtered, A only once, and A is what shows
    #[test]
    fn latest_request_wins() {
        let (mut job, go, filtered) = gated();

        assert!(job.poll("A", None).is_none(), "filtering takes time: the viewport keeps its environment");
        assert!(job.poll("B", None).is_none());
        assert!(job.poll("A", None).is_none());
        go.send(()).unwrap();

        assert_eq!(wait_for(&mut job, "A").name, "A");
        drop(go);
        assert_eq!(filtered.try_iter().collect::<Vec<_>>(), ["A"]);
    }

    /// A result that arrives after the viewport moved on is kept, but not shown
    #[test]
    fn stale_result_is_not_shown() {
        let (mut job, go, _filtered) = gated();
        assert!(job.poll("A", None).is_none());
        assert!(job.poll("B", None).is_none());
        go.send(()).unwrap();
        go.send(()).unwrap();

        assert_eq!(wait_for(&mut job, "B").name, "B");
        assert!(job.poll("B", None).is_none(), "B shows already");
    }

    /// Switching back to a recently filtered environment shows it at once, without filtering it again
    #[test]
    fn switching_back_skips_the_filter() {
        let (mut job, go, filtered) = gated();
        for name in ["A", "B"] {
            job.poll(name, None);
            go.send(()).unwrap();
            wait_for(&mut job, name);
        }

        assert!(job.poll("A", None).is_some());
        drop(go);
        assert_eq!(filtered.try_iter().collect::<Vec<_>>(), ["A", "B"]);
    }

    /// The levels of an environment whose image is gone are freed, not kept until newer ones push them out
    #[test]
    fn levels_of_a_dropped_image_are_freed() {
        let prepare: Prepare = Arc::new(|name, _| prepared(name));
        let mut job = EnvironmentJob::with(prepare, Arc::new(|| {}));
        let sky = Some(Arc::new(ImageRes::new(1, 1, vec![[1.0; 4]], false)));
        let levels = wait_for_image(&mut job, "resource:sky", sky.clone());

        drop(sky);
        wait_for(&mut job, "Studio Soft");

        assert_eq!(Arc::strong_count(&levels), 1, "only the test still holds the dropped image's levels");
    }

    /// A re-imported image under the same name is filtered again
    #[test]
    fn new_image_under_the_same_name_is_filtered_again() {
        let prepare: Prepare = Arc::new(|name, image| PreparedEnvironment { is_image: image.is_some(), ..prepared(name) });
        let mut job = EnvironmentJob::with(prepare, Arc::new(|| {}));
        let image = |value| Some(Arc::new(ImageRes::new(1, 1, vec![[value; 4]], false)));
        let first = image(1.0);
        wait_for_image(&mut job, "resource:sky", first.clone());

        let second = image(2.0);
        assert!(wait_for_image(&mut job, "resource:sky", second).is_image);
        drop(first);
    }
}
