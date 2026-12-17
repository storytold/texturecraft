//! The OpenGL fallback (#1052): a start that crashed before its first frame is recorded here, and the same build then opens on OpenGL

mod start;

pub(crate) use start::Start;

use std::path::Path;

/// The record's file name, beside `errors.log`; deleting it makes the next start try the default graphics API again
pub(crate) const RECORD: &str = "opengl-fallback.txt";

/// The variables that choose the adapter or the graphics API
const CHOOSING_VARIABLES: [&str; 3] = ["WGPU_BACKEND", "WGPU_ADAPTER_NAME", "WGPU_POWER_PREF"];

/// Whether `--gpu` or `--power-pref` (`chose_on_command_line`) or an environment variable chose the adapter or the graphics API
pub(crate) fn chosen_by_user(chose_on_command_line: bool, variable: impl Fn(&str) -> bool) -> bool {
    chose_on_command_line || CHOOSING_VARIABLES.into_iter().any(variable)
}

/// How this start of `build` picks its graphics API, with the fallback `record` (none without a settings folder)
pub(crate) fn choose(chosen: bool, control: bool, record: Option<&Path>, has_gl: bool, build: &str) -> Start {
    let Some(record) = record.filter(|_| !chosen && !control && has_gl) else {
        return Start::AsChosen;
    };

    if remembered(record, build) { Start::OpenGl } else { Start::Watched }
}

/// Whether `record` holds a fallback of this `build`; a record of another build is deleted, so an update tries the default again
fn remembered(record: &Path, build: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(record) else {
        return false;
    };

    if text.lines().next() == Some(build) {
        return true;
    }

    let _ = std::fs::remove_file(record);
    false
}

/// Record that `build` falls back to OpenGL, and why
pub(crate) fn remember(record: &Path, build: &str, reason: &str) -> std::io::Result<()> {
    if let Some(folder) = record.parent() {
        std::fs::create_dir_all(folder)?;
    }

    std::fs::write(record, format!("{build}\n{reason}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("texturecraft-fallback-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_crash_of_this_build_starts_it_on_opengl_until_the_next_build() {
        let dir = folder("build");
        let record = dir.join(RECORD);
        let start = |build: &str| choose(false, false, Some(&record), true, build);
        assert_eq!(start("1.0 abc"), Start::Watched, "a first start is watched");

        remember(&record, "1.0 abc", "ended before its first frame").unwrap();
        assert_eq!(start("1.0 abc"), Start::OpenGl, "the same build opens on OpenGL");

        assert_eq!(start("1.1 def"), Start::Watched, "a new build tries the default again");
        assert!(!record.exists(), "and the old record is gone");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_users_choice_a_control_run_or_no_settings_folder_starts_as_chosen() {
        let dir = folder("chosen");
        let record = dir.join(RECORD);
        remember(&record, "1.0", "crashed").unwrap();

        assert_eq!(choose(true, false, Some(&record), true, "1.0"), Start::AsChosen, "a user's choice");
        assert_eq!(choose(false, true, Some(&record), true, "1.0"), Start::AsChosen, "--control");
        assert_eq!(choose(false, false, None, true, "1.0"), Start::AsChosen, "no settings folder");
        assert_eq!(choose(false, false, Some(&record), false, "1.0"), Start::AsChosen, "no OpenGL backend (macOS)");
        assert!(record.exists(), "a start as chosen leaves the record alone");

        assert!(chosen_by_user(true, |_| false), "--gpu or --power-pref");
        for name in CHOOSING_VARIABLES {
            assert!(chosen_by_user(false, |variable| variable == name), "{name}");
        }
        assert!(!chosen_by_user(false, |_| false));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
