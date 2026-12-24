//! Desktop logging for launches without an attached terminal.

const NAMES: craft::platform::logs::LogNames = craft::platform::logs::LogNames::new("texturecraft");

/// Install before startup work so early warnings are retained until the profile directory is known.
pub fn install() -> Option<&'static craft::platform::logs::AppLogger> {
    craft::platform::logs::install(NAMES)
}

/// Attach the retained startup records to this launch's own settings directory.
pub fn attach(logger: Option<&craft::platform::logs::AppLogger>, directory: Option<&std::path::Path>) {
    let (Some(logger), Some(directory)) = (logger, directory) else { return };
    let logs = directory.join("logs");
    match logger.attach_dir(&logs) {
        Ok(path) => log::info!("TextureCraft {}, log file {}", texturecraft_engine::VERSION, path.display()),
        Err(error) => log::warn!("no log file: {error}"),
    }
    craft::platform::logs::crash::install("TextureCraft", texturecraft_engine::VERSION, Some(logs));
}
