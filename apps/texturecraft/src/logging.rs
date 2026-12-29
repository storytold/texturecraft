//! Desktop logging for launches without an attached terminal.

use std::path::{Path, PathBuf};

use craft::platform::logs::{AppLogger, LogNames};

const NAMES: LogNames = LogNames::new("texturecraft");

/// Install before startup work so early warnings are retained until the profile directory is known.
pub fn install() -> Option<&'static AppLogger> {
    craft::platform::logs::install(NAMES)
}

/// Attach the retained startup records to this launch's settings directory for a persistent launch.
pub fn attach(logger: Option<&AppLogger>, scripted: bool, directory: impl FnOnce() -> Option<PathBuf>) {
    if scripted {
        return;
    }

    let (Some(logger), Some(directory)) = (logger, directory()) else { return };
    let (logs, result) = attach_file(logger, &directory);
    match result {
        Ok(path) => log::info!("TextureCraft {}, log file {}", texturecraft_engine::VERSION, path.display()),
        Err(error) => log::warn!("no log file: {error}"),
    }
    craft::platform::logs::crash::install("TextureCraft", texturecraft_engine::VERSION, Some(logs));
}

fn attach_file(logger: &AppLogger, directory: &Path) -> (PathBuf, Result<PathBuf, String>) {
    let logs = directory.join("logs");
    let result = logger.attach_dir(&logs);
    (logs, result)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use craft::platform::logs::Filter;

    use super::*;

    struct Fixture(PathBuf);

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_scripted_launch_does_not_open_profile_log_sinks() {
        let logger = AppLogger::new(NAMES, Filter::parse(&NAMES.default_filter()), false);
        let mut looked_up_profile = false;

        attach(Some(&logger), true, || {
            looked_up_profile = true;
            None
        });

        assert!(!looked_up_profile, "scripted launches never select a profile for either log sink");
    }

    #[test]
    fn a_buffered_startup_warning_reaches_only_the_selected_profile() -> Result<(), Box<dyn std::error::Error>> {
        let mut suffix = 0;
        let root = loop {
            let path = std::env::temp_dir().join(format!("texturecraft-startup-log-{}-{suffix}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break Fixture(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => suffix += 1,
                Err(error) => return Err(error.into()),
            }
        };
        let profile = root.0.join("nightly");
        let wrapper = root.0.join("wrapper");
        let legacy = root.0.join("legacy");
        let logger = AppLogger::new(NAMES, Filter::parse(&NAMES.default_filter()), false);
        const WARNING: &str = "startup warning before profile selection";

        log::Log::log(&logger, &log::Record::builder().level(log::Level::Warn).target("texturecraft").args(format_args!("{WARNING}")).build());
        let selected = crate::settings_folder(Some(&profile), Some(wrapper.clone()), Some(legacy.clone())).ok_or("no settings folder")?;
        let (_, result) = attach_file(&logger, &selected);
        let file = result?;
        drop(logger);

        assert_eq!(file, profile.join("logs").join(NAMES.file()));
        assert!(fs::read_to_string(file)?.contains(WARNING));
        assert!(!wrapper.exists());
        assert!(!legacy.exists());
        Ok(())
    }
}
