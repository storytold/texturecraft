use super::WatchHost;

/// A watcher's host that records what it was asked to do
#[derive(Default)]
pub(super) struct RecordedWatch {
    pub(super) events: Vec<String>,
    pub(super) refuse: bool,
}

impl WatchHost for RecordedWatch {
    fn log(&mut self, line: &str) {
        self.events.push(format!("log {line}"));
    }

    fn fall_back(&mut self, _: &str) -> Result<(), String> {
        self.events.push("fall back".into());
        if self.refuse { Err("refused".into()) } else { Ok(()) }
    }

    fn tell(&mut self, _: &str) {
        self.events.push("tell".into());
    }
}
