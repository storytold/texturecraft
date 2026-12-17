//! The notice a start shows under the menu bar: the OpenGL fallback (#1052) wins over the Nightly session's notices

use texturecraft_ui_egui::i18n::tr;

/// The notice text, and whether it stands for the Nightly interruption notice (its record is then marked as shown)
pub(crate) fn notice(opengl: bool, restarted_on_opengl: bool, previous_unclean: bool, health_unavailable: bool) -> Option<(&'static str, bool)> {
    let fallback = tr(
        "TextureCraft is using OpenGL because the graphics driver failed to start it the usual way. It will start with OpenGL from now on; the reason is in errors.log.",
    );

    if previous_unclean {
        // The start the watcher made after the crash: the fallback notice already says the last start failed
        let text = if restarted_on_opengl {
            fallback
        } else {
            tr("The previous TextureCraft Nightly session did not finish normally. No diagnostics have been sent.")
        };
        return Some((text, true));
    }

    if opengl {
        return Some((fallback, false));
    }

    health_unavailable.then(|| (tr("TextureCraft Nightly could not record session health in its profile; abnormal-exit detection is unavailable."), false))
}

#[cfg(test)]
mod tests {
    use super::notice;

    #[test]
    fn an_opengl_start_shows_the_fallback_notice_over_the_nightly_ones() {
        let (text, shown) = notice(true, false, false, false).unwrap();
        assert!(text.contains("OpenGL"), "an OpenGL start says so: {text}");
        assert!(!shown, "no Nightly record to mark");

        let (after_crash, shown) = notice(true, true, true, true).unwrap();
        assert_eq!(after_crash, text, "the fallback notice wins on the start after the crash that caused it");
        assert!(shown, "and it counts as the Nightly interruption notice");

        let (later, shown) = notice(true, false, true, false).unwrap();
        assert!(!later.contains("OpenGL") && shown, "a later interruption on OpenGL keeps the Nightly notice");

        let (interrupted, shown) = notice(false, false, true, false).unwrap();
        assert!(!interrupted.contains("OpenGL") && shown, "a default start keeps the Nightly notice");
        assert!(notice(false, false, false, false).is_none(), "a normal start shows nothing");
    }
}
