//! App save/restart coverage

use eframe::App as _;
use egui_kittest::Harness;
use texturecraft_ui_egui::{TextureCraftApp, docking::Panel, state::Mode};

#[path = "../src/ui_state_store/memory_storage.rs"]
mod memory_storage;
use memory_storage::MemoryStorage;

fn app(storage: &MemoryStorage) -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    // Existing viewport controls lack accessible names; these tests check persistence
    let builder = Harness::builder().with_size(egui::vec2(1600.0, 960.0)).with_accessibility_check(false);
    builder.with_context_setup(texturecraft_ui_egui::framework::install_headless).build_eframe(|context| {
        let mut creation = eframe::CreationContext::_new_kittest(context.egui_ctx.clone());
        creation.storage = Some(storage);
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

/// The notice cards on screen as `(text, is_error, is_sticky)`. This binary cannot use the helper of `tests/it`.
/// The notice centre puts a posted notice's text in the card's title and leaves the message empty.
fn cards(harness: &Harness<'_, TextureCraftApp>) -> Vec<(String, bool, bool)> {
    craft::ui::runtime::toast::snapshot(&harness.ctx)
        .into_iter()
        .map(|(_, card)| {
            let toast = &card.toast;
            let text = toast.title.as_ref().map(|title| title.as_str()).filter(|text| !text.is_empty()).unwrap_or_else(|| toast.message.as_str());
            (text.to_string(), toast.tone == craft::theme::variant::Tone::Bad, toast.timeout.is_none())
        })
        .collect()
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
            older["swap_views"] = serde_json::json!(!ui.swap_views);
            let text = older.to_string();
            if let Some(path) = &file {
                std::fs::write(path, text).unwrap();
            } else {
                storage.values.insert("ui.json".into(), text);
            }

            store = UiStateStore::new(file.clone());
            let restored = store.load(Some(&storage)).unwrap();
            assert_ne!(restored.swap_views, ui.swap_views);
            assert_eq!(restored.shared_swatches, expected);
            ui = restored;
        }
    }
}

#[test]
fn shared_swatches_do_not_grow_the_settings_payload_after_migration() {
    use texturecraft_ui_egui::state::UiState;
    use texturecraft_ui_egui::ui_state_store::UiStateStore;

    let dir = tempfile::tempdir().unwrap();
    for file in [None, Some(dir.path().join("ui.json"))] {
        let mut storage = MemoryStorage::default();
        let mut ui = UiState::default();
        ui.shared_swatches.push([0.1, 0.2, 0.3]);
        let embedded = serde_json::to_string(&ui).unwrap();
        if let Some(path) = &file {
            std::fs::write(path, embedded).unwrap();
        } else {
            storage.values.insert("ui.json".into(), embedded);
        }

        let mut store = UiStateStore::new(file.clone());
        let mut loaded = store.load(Some(&storage)).unwrap();
        assert_eq!(loaded.shared_swatches, ui.shared_swatches);
        loaded.shared_swatches.extend([[0.5; 3]; 128]);
        loaded.swap_views = !ui.swap_views;
        store.save(&loaded, &mut storage);

        let settings = file.as_ref().map_or_else(|| storage.values["ui.json"].clone(), |path| std::fs::read_to_string(path).unwrap());
        assert!(serde_json::from_str::<UiState>(&settings).unwrap().shared_swatches.is_empty());
        let restored = UiStateStore::new(file).load(Some(&storage)).unwrap();
        assert_eq!(restored.shared_swatches, loaded.shared_swatches);
        assert_eq!(restored.swap_views, loaded.swap_views);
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
    let mut storage = MemoryStorage::default();
    storage.values.insert("ui.swatches.json".into(), "interrupted".into());
    let mut h = app(&storage);
    h.run_steps(4);
    assert!(cards(&h).iter().any(|(text, bad, sticky)| *bad && *sticky && text.contains("ui.swatches.json")));
    let announced = craft::ui::runtime::toast::snapshot(&h.ctx).into_iter().filter(|(_, card)| {
        card.toast.title.as_ref().is_some_and(|text| text.as_str().contains("ui.swatches.json"))
            && card.toast.politeness == craft::ui::runtime::access::Politeness::Assertive
    });
    assert_eq!(announced.count(), 1);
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
fn shared_swatches_failures_leave_preferences_writable() {
    use texturecraft_ui_egui::ui_state_store::{UiStateStore, read};

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("ui.json");
    let palette = file.with_extension("swatches.json");
    std::fs::write(&palette, "interrupted").unwrap();
    let mut store = UiStateStore::new(Some(file.clone()));
    let mut ui = store.load(None).unwrap_or_default();
    ui.split_ratio = 0.35;
    ui.shared_swatches.push([0.3; 3]);
    store.save(&ui, &mut MemoryStorage::default());

    assert_eq!(std::fs::read_to_string(palette).unwrap(), "interrupted");
    assert_eq!(read(&file).unwrap().split_ratio, ui.split_ratio);
    assert!(store.take_warning().unwrap().contains("ui.swatches.json"));
}

#[test]
fn shared_swatches_failed_edits_retry_separately_from_preferences() {
    use texturecraft_ui_egui::ui_state_store::UiStateStore;

    let mut storage = MemoryStorage::default();
    storage.values.insert("ui.swatches.json".into(), "[[0.1,0.2,0.3]]".into());
    let mut store = UiStateStore::default();
    let mut ui = store.load(Some(&storage)).unwrap();
    let original = ui.shared_swatches.clone();
    ui.split_ratio = 0.35;
    ui.shared_swatches.push([0.7; 3]);
    storage.rejected_key = Some("ui.swatches.json");
    store.save(&ui, &mut storage);

    let restored = UiStateStore::default().load(Some(&storage)).unwrap();
    assert_eq!(restored.shared_swatches, original);
    assert_eq!(restored.split_ratio, ui.split_ratio);
    assert!(store.take_warning().unwrap().contains("ui.swatches.json"));
    store.save(&ui, &mut storage);
    assert!(store.take_warning().is_none());

    storage.rejected_key = None;
    store.save(&ui, &mut storage);
    assert_eq!(UiStateStore::default().load(Some(&storage)).unwrap().shared_swatches, ui.shared_swatches);
}

#[test]
fn shared_swatches_merge_two_tabs_additions_once_even_after_a_refused_write() {
    let mut storage = MemoryStorage::default();
    storage.values.insert("ui.swatches.json".into(), "[[0.1,0.2,0.3]]".into());
    let mut first = app(&storage);
    let mut second = app(&storage);
    first.state_mut().ui.shared_swatches.push([0.4; 3]);
    second.state_mut().ui.shared_swatches.push([0.7; 3]);
    first.state_mut().save(&mut storage);
    storage.rejected_key = Some("ui.swatches.json");
    second.state_mut().save(&mut storage);
    storage.rejected_key = None;
    second.state_mut().save(&mut storage);
    second.state_mut().save(&mut storage);

    let mut expected = vec![[0.1, 0.2, 0.3], [0.4; 3], [0.7; 3]];
    assert_eq!(second.state().ui.shared_swatches, expected);
    assert_eq!(app(&storage).state().ui.shared_swatches, expected);

    first.state_mut().ui.shared_swatches.push([0.9; 3]);
    first.state_mut().save(&mut storage);
    expected.push([0.9; 3]);
    assert_eq!(app(&storage).state().ui.shared_swatches, expected);
}

#[test]
fn shared_swatches_conflicting_removal_preserves_the_saved_palette_and_warns() {
    let mut storage = MemoryStorage::default();
    storage.values.insert("ui.swatches.json".into(), "[[0.1,0.2,0.3]]".into());
    let mut first = app(&storage);
    let mut second = app(&storage);
    first.state_mut().ui.shared_swatches.push([0.4; 3]);
    first.state_mut().save(&mut storage);
    second.state_mut().ui.shared_swatches.clear();
    second.state_mut().ui.split_ratio = 0.35;
    second.state_mut().save(&mut storage);

    let restored = app(&storage);
    assert_eq!(restored.state().ui.shared_swatches, first.state().ui.shared_swatches);
    assert_eq!(restored.state().ui.split_ratio, second.state().ui.split_ratio);
    second.run_steps(2);
    assert!(cards(&second).iter().any(|(text, bad, _)| *bad && text.contains("another tab")));
}

#[test]
fn shared_swatches_survive_repeated_saves_of_an_unchanged_snapshot() {
    use texturecraft_ui_egui::ui_state_store::UiStateStore;

    for rejected_key in [None, Some("ui.swatches.json")] {
        let mut storage = MemoryStorage { rejected_key, ..MemoryStorage::default() };
        let mut first = UiStateStore::default();
        let mut other = UiStateStore::default();
        let mut a = first.load(Some(&storage)).unwrap_or_default();
        let mut b = other.load(Some(&storage)).unwrap_or_default();
        a.shared_swatches.push([1.0, 0.0, 0.0]);
        first.save(&a, &mut storage);

        b.split_ratio = 0.35;
        other.save(&b, &mut storage);
        other.save(&b, &mut storage);

        let restored = UiStateStore::default().load(Some(&storage)).unwrap();
        assert_eq!(restored.shared_swatches, a.shared_swatches);
        assert_eq!(restored.split_ratio, b.split_ratio);
        assert!(other.take_warning().unwrap().contains("another tab"));
    }
}

#[test]
fn shared_swatches_survive_another_tabs_save_while_only_embedded() {
    let mut storage = MemoryStorage::default();
    let mut first = app(&storage);
    let mut untouched = app(&storage);
    let mut adding = app(&storage);
    storage.rejected_key = Some("ui.swatches.json");
    first.state_mut().ui.shared_swatches.push([0.3; 3]);
    first.state_mut().save(&mut storage);
    let mut removing = app(&storage);

    untouched.state_mut().save(&mut storage);
    assert_eq!(app(&storage).state().ui.shared_swatches, [[0.3; 3]]);
    adding.state_mut().ui.shared_swatches.push([0.6; 3]);
    adding.state_mut().save(&mut storage);
    adding.state_mut().save(&mut storage);
    let expected = [[0.3; 3], [0.6; 3]];
    assert_eq!(adding.state().ui.shared_swatches, expected);

    removing.state_mut().ui.shared_swatches.clear();
    removing.state_mut().ui.split_ratio = 0.35;
    removing.state_mut().save(&mut storage);
    let restored = app(&storage);
    assert_eq!(restored.state().ui.shared_swatches, expected);
    assert_eq!(restored.state().ui.split_ratio, 0.35);
    removing.run_steps(2);
    assert!(cards(&removing).iter().any(|(text, bad, _)| *bad && text.contains("another tab")));

    storage.rejected_key = None;
    first.state_mut().save(&mut storage);
    assert!(storage.values.contains_key("ui.swatches.json"));
    assert_eq!(app(&storage).state().ui.shared_swatches, expected);
}

#[test]
fn clearing_embedded_swatches_detects_another_tabs_first_palette_save() {
    let mut storage = MemoryStorage::default();
    let mut first = app(&storage);
    first.state_mut().ui.shared_swatches.push([0.3; 3]);
    storage.rejected_key = Some("ui.swatches.json");
    first.state_mut().save(&mut storage);
    assert!(!storage.values.contains_key("ui.swatches.json"));

    let mut second = app(&storage);
    assert_eq!(second.state().ui.shared_swatches, first.state().ui.shared_swatches);
    storage.rejected_key = None;
    first.state_mut().ui.shared_swatches.push([0.8; 3]);
    first.state_mut().save(&mut storage);
    second.state_mut().ui.shared_swatches.clear();
    second.state_mut().save(&mut storage);

    assert_eq!(app(&storage).state().ui.shared_swatches, first.state().ui.shared_swatches);
    second.run_steps(2);
    assert!(cards(&second).iter().any(|(text, bad, _)| *bad && text.contains("another tab")));
}

#[test]
fn app_save_restores_both_customized_modes() {
    let mut storage = MemoryStorage::default();
    let mut original = app(&storage);
    customize(&mut original);
    original.state_mut().save(&mut storage);
    let mut restarted = app(&storage);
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
    let mut harness = app(&storage);
    harness.state_mut().save(&mut storage);
    harness.state_mut().save(&mut storage);
    harness.run_steps(2);
    assert_eq!(storage.values["ui.json"], "not json");
    let warnings = cards(&harness);
    assert_eq!(warnings.len(), 1);
    let (text, error, sticky) = &warnings[0];
    assert!(*error && *sticky);
    assert!(text.contains("Saving is disabled"));
    assert!(harness.state().session.log.iter().any(|line| line == text));
}
