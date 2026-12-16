//! App save/restart coverage, including offscreen rendering when explicitly requested

use eframe::App as _;
use egui_kittest::Harness;
use texturecraft_ui_egui::{TextureCraftApp, docking::Panel, state::Mode};

#[path = "ui_snapshots/capture.rs"]
mod snapshot;

#[path = "../src/ui_state_store/memory_storage.rs"]
mod memory_storage;
use memory_storage::MemoryStorage;

fn app(storage: &MemoryStorage, render: bool) -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    // Existing viewport controls lack accessible names; these tests check persistence and rendering
    let builder = Harness::builder().with_size(egui::vec2(1600.0, 960.0)).with_accessibility_check(false);
    let builder = if render { builder.wgpu() } else { builder };
    builder.with_context_setup(texturecraft_ui_egui::framework::install_headless).build_eframe(|context| {
        let mut creation = eframe::CreationContext::_new_kittest(context.egui_ctx.clone());
        creation.storage = Some(storage);
        creation.wgpu_render_state = context.wgpu_render_state.clone();
        TextureCraftApp::new(&creation, session)
    })
}

fn customize(harness: &mut Harness<'_, TextureCraftApp>) {
    harness.state_mut().ui.dock.close(Panel::Assets);
    harness.state_mut().ui.split_ratio = 0.35;
    harness.state_mut().ui.mode = Mode::Baking;
    harness.run_steps(3);
    harness.state_mut().ui.dock.close(Panel::MeshMapBakers);
    harness.state_mut().ui.mode = Mode::Painting;
    harness.run_steps(3);
}

#[test]
fn shared_swatches_survive_an_older_build_saving_the_ui_again() {
    use texturecraft_ui_egui::ui_state_store::UiStateStore;

    let dir = tempfile::tempdir().unwrap();
    let palette = vec![[0.6, 0.3, 0.5], [0.2, 0.8, 0.1]];
    for file in [None, Some(dir.path().join("ui.json"))] {
        let mut storage = MemoryStorage::default();
        let mut ui = texturecraft_ui_egui::state::UiState::default();
        let mut store = UiStateStore::new(file.clone());
        for expected in [palette.clone(), Vec::new()] {
            ui.shared_swatches.clone_from(&expected);
            store.save(&ui, &mut storage);
            assert!(store.take_warning().is_none());

            // Simulate an older build that only writes the fields it understands
            let mut older = serde_json::to_value(&ui).unwrap();
            older.as_object_mut().unwrap().remove("shared_swatches");
            older["hide_ui"] = serde_json::json!(!ui.hide_ui);
            let text = older.to_string();
            if let Some(path) = &file {
                std::fs::write(path, text).unwrap();
            } else {
                storage.values.insert("ui.json".into(), text);
            }

            store = UiStateStore::new(file.clone());
            let restored = store.load(Some(&storage)).unwrap();
            assert_ne!(restored.hide_ui, ui.hide_ui);
            assert_eq!(restored.shared_swatches, expected);
            ui = restored;
        }
    }
}

#[test]
fn shared_swatches_alone_do_not_override_startup_preferences() {
    use texturecraft_ui_egui::ui_state_store::{UiStateStore, read};

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("ui.json");
    std::fs::write(file.with_extension("swatches.json"), "[[0.1,0.2,0.3]]").unwrap();

    // The launcher needs to try legacy settings, while the app can still restore the palette
    assert!(read(&file).is_none());
    let restored = UiStateStore::new(Some(file)).load(None).unwrap();
    assert_eq!(restored.shared_swatches, [[0.1, 0.2, 0.3]]);
}

#[test]
fn unreadable_shared_swatches_are_preserved_and_announced() {
    use egui_kittest::kittest::{NodeT, Queryable};

    let mut storage = MemoryStorage::default();
    storage.values.insert("ui.swatches.json".into(), "interrupted".into());
    let mut h = app(&storage, false);
    h.run_steps(4);
    let warning = h.state().toasts.iter().find(|notice| notice.error).expect("a persistent storage warning");
    assert!(warning.text.contains("ui.swatches.json"));
    // The log shows the same text. Only the toast announces it
    let notices = h.get_all_by_label(&warning.text).filter(|node| node.accesskit_node().live() == egui::accesskit::Live::Polite);
    assert_eq!(notices.count(), 1);
    h.state_mut().save(&mut storage);
    assert_eq!(storage.values["ui.swatches.json"], "interrupted");
}

#[test]
fn shared_swatches_retry_a_refused_browser_write() {
    use texturecraft_ui_egui::ui_state_store::UiStateStore;

    let mut storage = MemoryStorage::default();
    let mut ui = texturecraft_ui_egui::state::UiState::default();
    ui.shared_swatches.push([0.3; 3]);
    let mut store = UiStateStore::default();
    store.save(&ui, &mut storage);
    let original = ui.shared_swatches.clone();
    ui.shared_swatches.push([0.6; 3]);
    storage.rejected_key = Some("ui.swatches.json");
    store.save(&ui, &mut storage);
    assert!(store.take_warning().is_some());
    assert_eq!(UiStateStore::default().load(Some(&storage)).unwrap().shared_swatches, original);

    storage.rejected_key = None;
    store.save(&ui, &mut storage);
    assert!(store.take_warning().is_none());
    assert_eq!(UiStateStore::default().load(Some(&storage)).unwrap().shared_swatches, ui.shared_swatches);
}

#[test]
fn app_save_restores_both_customized_modes() {
    let mut storage = MemoryStorage::default();
    let mut original = app(&storage, false);
    customize(&mut original);
    original.state_mut().save(&mut storage);
    let mut restarted = app(&storage, false);
    restarted.run_steps(3);
    assert_eq!(restarted.state().ui.dock, original.state().ui.dock);
    assert_eq!(restarted.state().ui.split_ratio, 0.35);

    for harness in [&mut original, &mut restarted] {
        harness.state_mut().ui.mode = Mode::Baking;
        harness.run_steps(3);
    }
    assert_eq!(restarted.state().ui.dock, original.state().ui.dock);
    assert!(!restarted.state().ui.dock.is_open(Panel::MeshMapBakers));
}

#[test]
fn failed_backups_show_one_persistent_warning_and_keep_the_original() {
    let mut storage = MemoryStorage::default();
    storage.values.insert("ui.json".into(), "not json".into());
    for index in 1..=10 {
        let key = if index == 1 { "ui.unreadable.json".into() } else { format!("ui.unreadable-{index}.json") };
        storage.values.insert(key, "previous backup".into());
    }
    let mut harness = app(&storage, false);
    harness.state_mut().save(&mut storage);
    harness.state_mut().save(&mut storage);
    assert_eq!(storage.values["ui.json"], "not json");
    let warnings = &harness.state().toasts;
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].error && warnings[0].until.is_infinite());
    assert!(warnings[0].text.contains("Saving is disabled"));
    assert!(harness.state().session.log.iter().any(|line| line == &warnings[0].text));
}

#[test]
#[ignore = "requires an offscreen GPU and TC_UI_SNAPSHOTS"]
fn customized_layout_restart_snapshots() {
    let output = std::path::PathBuf::from(std::env::var_os("TC_UI_SNAPSHOTS").expect("set TC_UI_SNAPSHOTS"));
    std::fs::create_dir_all(&output).unwrap();
    let settings_dir = tempfile::tempdir().unwrap();
    let file = settings_dir.path().join("restart-ui.json");
    texturecraft_ui_egui::ui_state_store::FILE.set(file.clone()).unwrap();
    let mut storage = MemoryStorage::default();
    let mut original = app(&storage, true);
    eprintln!("Rendering adapter: {}", original.state().gpu.as_ref().unwrap().adapter);
    customize(&mut original);
    original.state_mut().save(&mut storage);
    let mut restarted = app(&storage, true);
    eprintln!("Restart rendering adapter: {}", restarted.state().gpu.as_ref().unwrap().adapter);

    for (mode, name) in [(Mode::Painting, "painting"), (Mode::Baking, "baking")] {
        for (harness, suffix) in [(&mut original, "before"), (&mut restarted, "after")] {
            harness.state_mut().ui.mode = mode;
            harness.run_steps(8);
            snapshot::capture(harness, &output, &format!("restart-{name}-{suffix}"));
        }
        assert_eq!(restarted.state().ui.dock, original.state().ui.dock);
        assert_eq!(restarted.state().ui.split_ratio, original.state().ui.split_ratio);
    }
    drop((original, restarted));

    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    let mut unreadable = app(&storage, true);
    assert!(unreadable.state().toasts.iter().any(|toast| toast.text.contains("Saving is disabled")));
    unreadable.run_steps(8);
    snapshot::capture(&mut unreadable, &output, "settings-read-warning");
}
