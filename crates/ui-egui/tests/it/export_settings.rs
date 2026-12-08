//! Export textures › SETTINGS (texturecraft #671): Cancel going back to the settings the window opened with,
//! the dialog's close and Escape, the saved-settings rule and the two resets.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::ExportUi;

/// The Export textures window open on SETTINGS
fn harness() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    h
}

fn click(h: &mut Harness<'_, TextureCraftApp>, label: &str) {
    h.get_all_by_label(label).last().unwrap_or_else(|| panic!("no {label}")).click();
    h.run_steps(4);
}

#[test]
fn cancel_undoes_the_changes_and_the_window_reopens_on_settings() {
    let mut h = harness();
    let before = h.state().ui.export.clone();
    let e = &mut h.state_mut().ui.export;
    e.size = 512;
    e.padding = "dilation".into();
    e.skip = vec![0];
    e.tab = 2;
    h.run_steps(3);
    click(&mut h, "Cancel");
    let app = h.state();
    assert!(!app.ui.windows.export);
    assert_eq!((app.ui.export.size, app.ui.export.padding.as_str(), app.ui.export.skip.as_slice()), (before.size, before.padding.as_str(), &[][..]));

    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    assert_eq!(h.state().ui.export.tab, 0, "the window reopens on SETTINGS");

    // Save settings keeps them
    h.state_mut().ui.export.size = 1024;
    h.run_steps(3);
    click(&mut h, "Save settings");
    assert!(!h.state().ui.windows.export);
    assert_eq!(h.state().ui.export.size, 1024);
}

#[test]
fn closing_or_escape_is_cancel() {
    for escape in [false, true] {
        let mut h = harness();
        let folder = std::path::PathBuf::from(r"\\studio\projects\textures");
        click(&mut h, "Choose the output folder");
        // The folder pick is answered through the control channel, as a script does
        let ctx = h.ctx.clone();
        let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.pick", &serde_json::json!({"folder": folder}));
        assert!(reply.get("error").is_none(), "{reply}");
        h.run_steps(4);
        assert_eq!(h.state().ui.export.dir, folder.to_string_lossy());

        h.state_mut().ui.export.size = 2048;
        h.run_steps(3);
        if escape {
            h.key_press(egui::Key::Escape);
        } else {
            h.get_by_role_and_label(egui::Role::Button, "Close").click();
        }
        h.run_steps(4);

        assert!(!h.state().ui.windows.export, "escape: {escape}");
        assert_eq!(h.state().ui.export.size, 0, "the opening settings are back (escape: {escape})");

        h.state_mut().ui.windows.export = true;
        h.run_steps(4);
        assert_eq!(h.state().ui.export.dir, folder.to_string_lossy(), "the chosen folder stays (escape: {escape})");
    }
}

#[test]
fn a_saved_legacy_preset_name_resolves_to_its_current_name() {
    let mut h = harness();
    h.state_mut().ui.export.preset = "Document channels + Normal + AO".into();
    h.run_steps(3);
    assert_eq!(h.state().ui.export.preset, "Document channels + Normal + AO (No Alpha)");
}

#[test]
fn the_resets_put_the_parameters_back() {
    // (button, whether it also clears the texture set ticks)
    for (button, clears_ticks) in [("Restore the default export parameters", false), ("Reset all", true)] {
        let mut h = harness();
        let e = &mut h.state_mut().ui.export;
        e.size = 4096;
        e.padding = "none".into();
        e.dilation = 4;
        e.usd_asset = true;
        e.materialx = true;
        e.shader_parameters = true;
        e.skip = vec![0];
        h.run_steps(3);
        click(&mut h, button);

        let defaults = ExportUi::default();
        let e = &h.state().ui.export;
        assert_eq!(e.size, defaults.size, "{button}: size");
        assert_eq!(e.padding, defaults.padding, "{button}: padding");
        assert_eq!(e.dilation, defaults.dilation, "{button}: dilation");
        assert!(!e.usd_asset && !e.materialx && !e.shader_parameters, "{button}: the extra files are unticked");
        if clears_ticks {
            assert!(e.skip.is_empty(), "{button}: the ticks are cleared");
            assert!(e.opened_with.is_some(), "{button}: Cancel still has the opening settings");
        } else {
            assert_eq!(e.skip, vec![0], "{button}: the texture set ticks are not parameters of the page");
        }
    }
}
