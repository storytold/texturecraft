use super::{Budget, Output};

/// What a CPU worker may do with its current accumulation.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Request {
    pub budget: Budget,
    pub output: Output,
    pub paused: bool,
}
