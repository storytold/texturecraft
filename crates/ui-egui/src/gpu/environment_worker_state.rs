//! What the viewport's environment filtering shares between the UI thread and its worker

use std::sync::Arc;

use texturecraft_render::ibl::PreparedEnvironment;

use super::environment_key::EnvironmentKey;
use super::environment_worker::Request;

/// What the UI thread and the worker share
#[derive(Default)]
pub(super) struct EnvironmentWorkerState {
    /// The environment the worker is filtering, if it runs
    pub(super) running: Option<EnvironmentKey>,
    /// The one to filter next: a newer request replaces it
    pub(super) pending: Option<Request>,
    /// Results the UI thread has not picked up yet
    pub(super) done: Vec<(EnvironmentKey, Arc<PreparedEnvironment>)>,
}
