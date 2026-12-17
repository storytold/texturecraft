use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::WatchHost;

/// The watcher's system: `errors.log`, the fallback record, a new start and a message box
pub(super) struct SystemWatch<'a> {
    pub(super) record: PathBuf,
    pub(super) log: PathBuf,
    pub(super) build: &'a str,
    pub(super) launch: Vec<OsString>,
    pub(super) log_line: fn(&Path, &str) -> bool,
    pub(super) relaunch: fn(&[OsString]) -> Result<(), String>,
}

impl WatchHost for SystemWatch<'_> {
    fn log(&mut self, line: &str) {
        eprintln!("texturecraft: {line}");
        (self.log_line)(&self.log, line);
    }

    fn fall_back(&mut self, reason: &str) -> Result<(), String> {
        crate::backend_fallback::remember(&self.record, self.build, reason).map_err(|error| error.to_string())?;
        (self.relaunch)(&self.launch)
    }

    fn tell(&mut self, message: &str) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(texturecraft_ui_egui::os_window::name())
            .set_description(message)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
}
