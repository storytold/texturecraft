/// What the watcher does when the start dies
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Start again on OpenGL
    Fallback,
    /// Tell the user: the start was already on OpenGL
    Report,
}

impl Mode {
    pub(super) fn name(self) -> &'static str {
        match self {
            Mode::Fallback => "fallback",
            Mode::Report => "report",
        }
    }

    pub(super) fn parse(name: &str) -> Option<Mode> {
        [Mode::Fallback, Mode::Report].into_iter().find(|mode| mode.name() == name)
    }
}
