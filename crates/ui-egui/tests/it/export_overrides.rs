//! Export textures › a texture set's page (texturecraft #669): each set can override the output
//! template, file type, size and padding of the global settings.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::{ConsoleLine, FileType, SetExport};

/// The Export textures window open on the first texture set's page
fn harness() -> Harness<'static, TextureCraftApp> {
    harness_with_session(texturecraft_engine::sample_session(256, 64).unwrap())
}

fn harness_with_session(session: texturecraft_engine::Session) -> Harness<'static, TextureCraftApp> {
    harness_with_library(session, None)
}

fn harness_with_library(
    session: texturecraft_engine::Session,
    template: Option<texturecraft_engine::formats::ExportPreset>,
) -> Harness<'static, TextureCraftApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.state_mut().session.export_presets.list.extend(template);
    h.run_steps(4);
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    // The window's set list row; its name cell carries the same name, and the dock's list comes first
    let name = h.state().session.doc.project.texture_sets[0].name.clone();
    h.get_all_by_role_and_label(egui::Role::ListItem, &name).last().unwrap().click();
    h.run_steps(4);
    h
}

fn click(h: &mut Harness<'_, TextureCraftApp>, label: &str) {
    h.get_all_by_label(label).last().unwrap_or_else(|| panic!("no {label}")).click();
    h.run_steps(4);
}

/// The `row`th "Enable override" button (Output template, File type, Size, Padding)
fn toggle(h: &mut Harness<'_, TextureCraftApp>, row: usize) {
    h.get_all_by_label_contains("Enable override for ").nth(row).unwrap().click();
    h.run_steps(4);
}

fn overrides(h: &Harness<'_, TextureCraftApp>) -> SetExport {
    h.state().ui.export.sets.get(&0).cloned().unwrap_or_default()
}

/// A scratch folder of its own for `name`
fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("tc-export-overrides-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Width of a PNG file from its header
fn png_width(path: &std::path::Path) -> u32 {
    let bytes = std::fs::read(path).unwrap();
    u32::from_be_bytes(bytes[16..20].try_into().unwrap())
}

#[test]
fn a_texture_set_page_shows_what_it_inherits() {
    let h = harness();

    assert_eq!(h.state().ui.export.page, Some(0));
    assert!(h.get_all_by_label_contains("Enable override for ").count() >= 4, "four rows, then the output maps");
    let own = h.state().session.doc.project.texture_sets[0].resolution;
    for text in ["Document channels + Normal + AO (No Alpha)", "Based on output template", &format!("{own}x{own} (Texture Set size)"), "Dilation infinite"] {
        assert!(h.query_by_label(text).is_some(), "{text}");
    }
}

#[test]
fn rectangular_export_sizes_follow_the_plan_in_settings_and_the_file_list() {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    session.doc.project.texture_sets[0].set_size(256, 128);
    let mut h = harness_with_session(session);

    assert!(h.query_by_label("256x128 (Texture Set size)").is_some());
    toggle(&mut h, 2);
    let size = h.get_all_by_role(egui::Role::ComboBox).find(|node| node.value().as_deref() == Some("256x128 (Texture Set size)")).unwrap();
    size.click();
    h.run_steps(4);
    click(&mut h, "128x64");

    h.state_mut().ui.export.tab = 2;
    h.run_steps(4);

    assert!(h.query_all_by_label("128x64").next().is_some());
}

/// One step of the override table: what the user does on the page, then what the set's stored overrides say
type OverrideStep = (&'static str, fn(&mut Harness<'static, TextureCraftApp>), fn(&Harness<'static, TextureCraftApp>, u32));

#[test]
fn an_override_turns_the_row_into_a_list_and_marks_the_set() {
    let mut h = harness();
    let own = h.state().session.doc.project.texture_sets[0].resolution;
    let steps: [OverrideStep; 5] = [
        (
            "the Size pencil",
            |h| toggle(h, 2),
            |h, own| {
                let o = overrides(h);
                assert_eq!(o.size, Some(own), "the override starts at the inherited size");
                assert!(o.preset.is_none() && o.file_type.is_none() && o.padding.is_none(), "{o:?}");
            },
        ),
        (
            "a size from the list",
            |h| {
                let own = h.state().session.doc.project.texture_sets[0].resolution;
                let label = format!("{own}x{own} (Texture Set size)");
                h.get_all_by_role(egui::Role::ComboBox).find(|c| c.value().as_deref() == Some(label.as_str())).expect("the size list shows the size").click();
                h.run_steps(4);
                click(h, "128x128");
            },
            |h, _| assert_eq!(overrides(h).size, Some(128)),
        ),
        (
            "the Size pencil again",
            |h| toggle(h, 2),
            |h, _| assert!(!h.state().ui.export.sets.contains_key(&0), "switching the only override off leaves nothing to remember"),
        ),
        (
            "Override every item",
            |h| {
                click(h, "General Export Parameters menu");
                click(h, "Override every item");
            },
            |h, _| {
                let o = overrides(h);
                assert!(o.preset.is_some() && o.file_type.is_some() && o.size.is_some() && o.padding.is_some(), "{o:?}");
                // The default template writes 8- and 16-bit files: the override keeps them until a type is picked
                assert_eq!(o.file_type.map(|file_type| file_type.format), Some(String::new()));
            },
        ),
        (
            "Clear all overrides",
            |h| {
                click(h, "General Export Parameters menu");
                click(h, "Clear all overrides");
            },
            |h, _| assert!(h.state().ui.export.sets.is_empty(), "{:?}", h.state().ui.export.sets),
        ),
    ];

    for (action, act, check) in steps {
        act(&mut h);
        let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(&h, own)));
        assert!(checked.is_ok(), "after {action}");
    }
}

#[test]
fn enabling_size_override_preserves_mixed_udim_tile_sizes() {
    use texturecraft_engine::{Session, execute, geom::primitives};

    let mut session = Session::new_project("Export", primitives::udim_plane().unwrap(), "builtin:udim_plane", None, 256).unwrap();
    execute(&mut session, "textureSet.tile.resolution", &serde_json::json!({"tile": 1002, "resolution": 512})).unwrap();
    let mut h = harness_with_session(session);
    let expected = execute(&mut h.state_mut().session, "export.plan", &serde_json::json!({"ts": 0})).unwrap();

    toggle(&mut h, 2);
    let size = overrides(&h).size.unwrap();
    let actual = execute(&mut h.state_mut().session, "export.plan", &serde_json::json!({"ts": 0, "size": size})).unwrap();

    assert_eq!(size, 512);
    assert_eq!(actual, expected);
    assert!(h.get_all_by_role(egui::Role::ComboBox).any(|node| node.value().as_deref() == Some("512x512 (Texture Set size)")));
}

#[test]
fn a_set_cannot_override_to_the_templates_the_reference_leaves_out() {
    let mut h = harness();
    toggle(&mut h, 0);
    h.get_all_by_role(egui::Role::ComboBox).find(|c| c.value().as_deref() == Some("Document channels + Normal + AO (No Alpha)")).unwrap().click();
    h.run_steps(4);
    assert!(h.query_by_label("2D View").is_some());
    assert!(h.query_by_label("glTF PBR Metal Roughness").is_none());
    assert!(h.query_by_label("Sketchfab").is_none());
}

#[test]
fn export_writes_each_set_with_its_overrides_and_cancel_drops_them() {
    let mut h = harness();
    let dir = folder("size");
    h.state_mut().ui.export.dir = dir.display().to_string();
    h.state_mut().ui.export.sets.insert(0, SetExport { size: Some(128), ..SetExport::default() });
    h.run_steps(3);
    click(&mut h, "Export");

    // The export writes a texture set per frame
    for _ in 0..64 {
        if h.state().ui.export.job.is_none() {
            break;
        }

        h.run_steps(1);
    }
    h.run_steps(2);
    let finished = h.state().ui.export.console.iter().any(|l| matches!(l, ConsoleLine::Done(t) if t == "Texture export complete"));
    assert!(h.state().ui.export.job.is_none() && finished, "the export finished");
    let sets: Vec<String> = h.state().session.doc.project.texture_sets.iter().map(|t| format!("_{}_", t.name)).collect();
    let files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
    let of = |set: &str| files.iter().filter(|f| f.file_name().unwrap().to_string_lossy().contains(set)).collect::<Vec<_>>();
    assert!(!of(&sets[0]).is_empty());
    for f in of(&sets[0]) {
        assert_eq!(png_width(f), 128, "{}", f.display());
    }

    // The other sets keep their own size
    for set in &sets[1..] {
        assert!(!of(set).is_empty(), "{set} was written");
        for f in of(set) {
            assert_eq!(png_width(f), 256, "{}", f.display());
        }
    }
    let _ = std::fs::remove_dir_all(&dir);

    // The window stays open after an export; Save settings keeps the overrides
    click(&mut h, "Save settings");
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    h.state_mut().ui.export.sets.insert(0, SetExport { size: Some(512), ..SetExport::default() });
    h.run_steps(3);
    click(&mut h, "Cancel");
    assert_eq!(overrides(&h).size, Some(128), "Cancel goes back to the overrides the window opened with");
}

#[test]
fn overrides_stay_with_their_texture_set_and_their_project() {
    let mut h = harness();
    let names: Vec<String> = h.state().session.doc.project.texture_sets.iter().map(|t| t.name.clone()).collect();
    assert!(names.len() >= 2);
    let e = &mut h.state_mut().ui.export;
    e.sets.insert(1, SetExport { size: Some(128), ..SetExport::default() });
    e.skip = vec![1];
    click(&mut h, "Save settings");

    // The two texture sets trade names: the override and the tick follow the name
    for (ts, name) in [(0, "swap"), (1, names[0].as_str()), (0, names[1].as_str())] {
        texturecraft_engine::execute(&mut h.state_mut().session, "textureSet.rename", &serde_json::json!({"ts": ts, "name": name})).unwrap();
    }
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    assert_eq!(overrides(&h).size, Some(128), "set 0 now carries the name that had the override");
    assert_eq!(h.state().ui.export.skip, vec![0]);
    click(&mut h, "Save settings");

    // Another project starts without them
    h.state_mut().session = texturecraft_engine::sample_session(256, 64).unwrap();
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    assert!(h.state().ui.export.sets.is_empty() && h.state().ui.export.skip.is_empty());
}

#[test]
fn a_file_type_override_starts_from_the_type_of_the_template() {
    let mut h = harness();
    let library = folder("library");
    std::fs::create_dir_all(&library).unwrap();
    h.state_mut().session.load_export_presets(library.clone());
    let maps = serde_json::json!([{"file": "$textureSet_rough", "format": "Exr", "bit_depth": 32, "channels": [["L", {"Channel": {"channel": "Roughness"}}]]}]);
    h.state_mut().run("export.preset.save", serde_json::json!({"preset": {"name": "One EXR", "maps": maps}})).unwrap();
    h.state_mut().ui.export.preset = "One EXR".into();
    h.run_steps(4);
    assert!(h.state().ui.export.format.is_empty(), "Based on output template");
    toggle(&mut h, 1);
    assert_eq!(overrides(&h).file_type, Some(FileType { format: "exr".into(), bit_depth: 32, dithering: false }), "not png");
    let _ = std::fs::remove_dir_all(&library);
}

#[test]
fn cancel_keeps_each_tick_with_its_texture_set_after_they_trade_names() {
    let mut h = harness();
    let names: Vec<String> = h.state().session.doc.project.texture_sets.iter().map(|t| t.name.clone()).collect();
    h.state_mut().ui.export.skip = vec![1];
    click(&mut h, "Save settings");
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);

    // While the window is open the two texture sets trade names: the tick follows the name
    for (ts, name) in [(0, "swap"), (1, names[0].as_str()), (0, names[1].as_str())] {
        texturecraft_engine::execute(&mut h.state_mut().session, "textureSet.rename", &serde_json::json!({"ts": ts, "name": name})).unwrap();
    }
    h.run_steps(4);
    assert_eq!(h.state().ui.export.skip, vec![0]);
    click(&mut h, "Cancel");
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    assert_eq!(h.state().ui.export.skip, vec![0], "Cancel and reopening keep the tick off the set named {}", names[1]);
}

#[test]
fn reset_all_then_cancel_restores_the_ticks_and_overrides() {
    let mut h = harness();
    let e = &mut h.state_mut().ui.export;
    e.skip = vec![1];
    e.sets.insert(1, SetExport { size: Some(128), ..SetExport::default() });
    click(&mut h, "Save settings");
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    click(&mut h, "Reset all");
    assert!(h.state().ui.export.skip.is_empty() && h.state().ui.export.sets.is_empty(), "Reset all clears them");
    click(&mut h, "Cancel");
    assert_eq!(h.state().ui.export.skip, vec![1]);
    assert_eq!(h.state().ui.export.sets.get(&1).and_then(|o| o.size), Some(128), "Cancel brings the override back");
}

#[test]
fn ticks_saved_before_settings_named_their_project_are_kept() {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);

    // Older settings: a tick off, no owner
    let e = &mut h.state_mut().ui.export;
    (e.skip, e.owner, e.owner_id) = (vec![1], Vec::new(), None);
    e.sets.insert(1, SetExport { size: Some(128), ..SetExport::default() });
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    assert_eq!(h.state().ui.export.skip, vec![1]);
    assert_eq!(h.state().ui.export.sets.get(&1).and_then(|o| o.size), Some(128));
}

#[test]
fn an_empty_file_type_override_keeps_the_template_types_under_a_global_one() {
    let mut h = harness();
    let preset = h.state().ui.export.preset.clone();
    let plan = texturecraft_engine::execute(&mut h.state_mut().session, "export.plan", &serde_json::json!({"preset": preset, "ts": 0})).unwrap();
    let deepest = plan.as_array().unwrap().iter().filter_map(|file| file["bitDepth"].as_u64()).max().unwrap();
    assert!(deepest > 8, "the default template has a map deeper than 8 bits");

    // The override kept the template's types (a mixed template); then a global 8-bit png is chosen
    let keep = FileType { format: String::new(), bit_depth: 0, dithering: false };
    h.state_mut().ui.export.sets.insert(0, SetExport { file_type: Some(keep), ..SetExport::default() });
    let e = &mut h.state_mut().ui.export;
    (e.format, e.bit_depth) = ("png".into(), 8);
    h.run_steps(4);

    // On the deep map's own row the bits cell shows the template's depth: it differs from the row of an 8-bit map,
    // which a global 8-bit png would have made equal
    let files = plan.as_array().unwrap();
    let map_of = |deep: bool| {
        files
            .iter()
            .find(|file| (file["bitDepth"].as_u64().unwrap() == 8) != deep)
            .map(|file| file["map"].as_u64().unwrap() as usize)
            .expect("a map of that depth")
    };
    let bits_of = |h: &Harness<'_, TextureCraftApp>, map: usize| {
        let prefix = format!("Enable override for map {} (", map + 1);
        let line = h
            .get_all_by_role(egui::Role::Button)
            .find(|node| node.accesskit_node().label().is_some_and(|name| name.starts_with(&prefix)))
            .expect("the map's pencil")
            .rect()
            .center()
            .y;
        h.query_all_by_label_contains("bit")
            .filter(|node| (node.rect().center().y - line).abs() < 2.0)
            .filter_map(|node| node.accesskit_node().label())
            .next()
            .expect("the row's bits cell")
    };
    assert_ne!(bits_of(&h, map_of(true)), bits_of(&h, map_of(false)), "the set still writes the template's depth on the deep map");
}

fn tiled_session() -> texturecraft_engine::Session {
    texturecraft_engine::Session::new_project("Tiles", texturecraft_engine::geom::primitives::udim_plane(), "builtin:udim_plane", None, 256).unwrap()
}

#[test]
fn malformed_tile_selections_never_write_a_full_export() {
    let mut session = tiled_session();
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("unscoped");
    for mut params in [serde_json::json!({"tiles": [1001]}), serde_json::json!({"ts": {"sets": 0}}), serde_json::json!({"ts": {"tiles": [1001]}})] {
        params["dir"] = serde_json::json!(dir);
        assert!(texturecraft_engine::execute(&mut session, "file.exportTextures", &params).is_err());
        assert!(!dir.exists());
    }
}

#[test]
fn export_tile_numbers_filter_both_the_plan_and_written_files() {
    use serde_json::json;
    use texturecraft_engine::execute;

    let mut session = tiled_session();
    let dir = folder("tiles");
    let params = json!({"dir": dir, "ts": {"sets": 0, "tiles": [1002]}, "size": 128});
    let plan = execute(&mut session, "export.plan", &params).unwrap();
    let files = plan.as_array().unwrap();
    assert!(!files.is_empty());
    assert!(files.iter().all(|file| file["tile"] == 1002));
    execute(&mut session, "file.exportTextures", &params).unwrap();
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), files.len());
    for file in files {
        assert!(dir.join(file["file"].as_str().unwrap()).is_file());
    }
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(execute(&mut session, "export.plan", &json!({"ts": {"sets": "all", "tiles": []}})).unwrap(), json!([]));
    assert!(execute(&mut session, "export.plan", &json!({"ts": {"sets": 0, "tiles": [1001, -1]}})).is_err());
    let psd = execute(&mut session, "export.plan", &json!({"format": "psd", "ts": {"sets": [0], "tiles": [1001]}})).unwrap();
    assert_eq!(psd.as_array().unwrap().len(), 1);
    assert_eq!(psd[0]["tile"], 1001);
}

#[test]
fn tile_checks_drive_the_export_count_list_and_saved_selection() {
    use texturecraft_engine::{Session, execute};

    let mut session = tiled_session();
    execute(&mut session, "textureSet.tile.resolution", &serde_json::json!({"tile": 1002, "resolution": 512})).unwrap();
    let plan = execute(&mut session, "export.plan", &serde_json::json!({"ts": {"sets": 0, "tiles": [1001]}})).unwrap();
    let files = plan.as_array().unwrap();
    let mut h = harness_with_session(session);
    click(&mut h, "UV tiles menu");
    click(&mut h, "Uncheck all");
    assert!(h.query_by_label("0 textures selected for export").is_some());
    click(&mut h, "UV tiles menu");
    click(&mut h, "Invert all");
    let label = "UV tile 1002 (512x512)";
    h.get_by_role_and_label(egui::Role::CheckBox, label).click();
    h.run_steps(4);
    let count = format!("{} textures selected for export", files.len());
    assert!(h.query_by_label(&count).is_some());
    h.state_mut().ui.export.tab = 2;
    h.run_steps(4);
    assert!(h.query_by_label(&count).is_some());
    for file in files {
        assert!(h.query_by_role_and_label(egui::Role::TreeItem, file["file"].as_str().unwrap()).is_some());
    }
    click(&mut h, "Save settings");
    let bytes = h.state().session.to_project_bytes().unwrap();
    let mut reopened = harness_with_session(Session::from_project_bytes(&bytes).unwrap());
    assert!(reopened.query_by_label(&count).is_some());
    click(&mut reopened, "Include all");
    assert!(reopened.query_by_label(&format!("{} textures selected for export", files.len() * 2)).is_some());
}

#[test]
fn a_project_supplied_folder_never_becomes_an_app_default() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness();
    let preferred = dir.path().join("chosen").display().to_string();
    h.state_mut().ui.export.dir = preferred.clone();
    let mut project = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut settings = serde_json::to_value(&h.state().ui.export).unwrap();
    settings["dir"] = serde_json::json!(dir.path());
    project.doc.project.export_settings = Some(settings);
    h.state_mut().session = project;
    h.run_steps(4);
    assert_ne!(h.state().ui.export.dir, dir.path().display().to_string());
    click(&mut h, "Use project folder");
    assert_eq!(h.state().ui.export.dir, dir.path().display().to_string());
    let preferences = serde_json::to_value(&h.state().ui).unwrap();

    h.state_mut().session = texturecraft_engine::sample_session(256, 64).unwrap();
    h.run_steps(4);

    assert_eq!(h.state().ui.export.dir, preferred);
    assert_eq!(preferences["export"]["dir"], preferred);
}

#[test]
fn a_project_folder_is_preserved_without_becoming_the_export_destination() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("not-mounted-yet");
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut settings = serde_json::to_value(texturecraft_ui_egui::state::ExportUi::default()).unwrap();
    settings["dir"] = serde_json::json!(&folder);
    texturecraft_engine::execute(&mut session, "export.settings", &serde_json::json!({"settings": settings})).unwrap();
    let mut h = harness_with_session(session);
    click(&mut h, "Global settings");
    assert_eq!(h.state().ui.export.dir, texturecraft_ui_egui::state::ExportUi::default().dir);
    h.state_mut().ui.export.size = 512;
    click(&mut h, "Save settings");
    let saved = h.state().session.doc.project.export_settings.as_ref().unwrap();
    assert_eq!(saved["dir"], serde_json::json!(&folder));

    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    click(&mut h, "Use project folder");
    assert!(craft::ui::runtime::toast::snapshot(&h.ctx).into_iter().any(|(_, card)| card.toast.title.as_ref().unwrap_or(&card.toast.message).as_str()
        == "The project folder is unavailable. Choose an output folder or use the default."
        && card.toast.politeness == craft::ui::contract::Politeness::Assertive));

    std::fs::create_dir(&folder).unwrap();
    assert_ne!(h.state().ui.export.dir, folder.display().to_string());
    h.get_by_role_and_label(egui::Role::Button, "Use project folder").focus();
    h.run_steps(2);
    h.key_press(egui::Key::Space);
    h.run_steps(4);
    assert_eq!(h.state().ui.export.dir, folder.display().to_string());
    assert!(
        craft::ui::runtime::toast::snapshot(&h.ctx)
            .into_iter()
            .any(|(_, card)| card.toast.title.as_ref().unwrap_or(&card.toast.message).as_str() == "The project folder is now the output directory."
                && card.toast.politeness == craft::ui::contract::Politeness::Polite)
    );
    assert!(serde_json::to_value(&h.state().ui).unwrap()["export_folders"].as_object().is_none_or(|entries| entries.is_empty()));
}

#[test]
fn approval_of_a_project_folder_is_local_to_the_project_file_and_directory() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("first.tcraft").display().to_string();
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    session.path = Some(file.clone());
    let mut settings = serde_json::to_value(texturecraft_ui_egui::state::ExportUi::default()).unwrap();
    settings["dir"] = serde_json::json!(dir.path());
    session.doc.project.export_settings = Some(settings.clone());
    let mut h = harness_with_session(session);
    click(&mut h, "Global settings");
    assert_ne!(h.state().ui.export.dir, dir.path().display().to_string());
    click(&mut h, "Use project folder");
    let preferences = serde_json::to_value(&h.state().ui).unwrap();
    let mut restarted = harness();
    restarted.state_mut().ui = serde_json::from_value(preferences).unwrap();
    let load = |path: String, settings: &serde_json::Value| {
        let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
        session.path = Some(path);
        session.doc.project.export_settings = Some(settings.clone());
        session
    };

    restarted.state_mut().session = load(file.clone(), &settings);
    restarted.state_mut().ui.windows.export = true;
    restarted.run_steps(4);
    assert_eq!(restarted.state().ui.export.dir, dir.path().display().to_string());

    restarted.state_mut().session = load(dir.path().join("other.tcraft").display().to_string(), &settings);
    restarted.run_steps(4);
    assert_ne!(restarted.state().ui.export.dir, dir.path().display().to_string());
    let changed = dir.path().join("changed");
    std::fs::create_dir(&changed).unwrap();
    settings["dir"] = serde_json::json!(&changed);
    restarted.state_mut().session = load(file, &settings);
    restarted.run_steps(4);
    assert_ne!(restarted.state().ui.export.dir, changed.display().to_string());
}

#[test]
fn project_sidecars_and_file_options_do_not_replace_global_preferences() {
    let mut h = harness();
    let local = &mut h.state_mut().ui.export;
    local.size = 512;
    local.format = "png".into();
    local.padding = "none".into();
    let mut settings = serde_json::to_value(local).unwrap();
    settings["size"] = serde_json::json!(1024);
    settings["format"] = serde_json::json!("targa");
    settings["padding"] = serde_json::json!("infinite");
    settings["materialx"] = serde_json::json!(true);
    settings["shader_parameters"] = serde_json::json!(true);
    settings["usd_asset"] = serde_json::json!(true);
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    session.doc.project.export_settings = Some(settings);
    h.state_mut().session = session;
    h.run_steps(4);
    let active = &h.state().ui.export;
    assert!(active.materialx && active.shader_parameters && active.usd_asset);
    let saved = &serde_json::to_value(&h.state().ui).unwrap()["export"];
    assert_eq!(saved["size"], 512);
    assert_eq!(saved["materialx"], false);
    assert_eq!(saved["shader_parameters"], false);
    assert_eq!(saved["usd_asset"], false);

    h.state_mut().session = texturecraft_engine::sample_session(256, 64).unwrap();
    h.run_steps(4);
    let restored = &h.state().ui.export;
    assert!(!restored.materialx && !restored.shader_parameters && !restored.usd_asset);
    assert_eq!(restored.size, 512);
    assert_eq!(restored.padding, "none");
    assert_eq!(restored.format, "png");
}

#[test]
fn reopening_the_same_project_rechecks_only_the_active_folder() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("textures");
    std::fs::create_dir(&output).unwrap();
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut settings = serde_json::to_value(texturecraft_ui_egui::state::ExportUi::default()).unwrap();
    settings["dir"] = serde_json::json!(&output);
    session.doc.project.export_settings = Some(settings);
    let mut h = harness_with_session(session);
    click(&mut h, "Global settings");
    click(&mut h, "Use project folder");
    assert_eq!(h.state().ui.export.dir, output.display().to_string());
    click(&mut h, "Save settings");

    std::fs::remove_dir(&output).unwrap();
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);

    assert_eq!(h.state().ui.export.dir, texturecraft_ui_egui::state::ExportUi::default().dir);
    assert_eq!(h.state().ui.export.proposed_dir, Some(output.display().to_string()));
    assert!(!output.exists());
}

#[test]
fn an_unavailable_approved_folder_stays_in_the_saved_project() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("textures");
    std::fs::create_dir(&output).unwrap();
    let mut h = harness();
    let load = || {
        let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
        session.path = Some(dir.path().join("model.tcraft").display().to_string());
        let mut settings = serde_json::to_value(texturecraft_ui_egui::state::ExportUi::default()).unwrap();
        settings["dir"] = serde_json::json!(&output);
        session.doc.project.export_settings = Some(settings);
        session
    };

    h.state_mut().session = load();
    h.run_steps(4);
    click(&mut h, "Use project folder");
    assert_eq!(h.state().ui.export.dir, output.display().to_string());
    std::fs::remove_dir(&output).unwrap();
    h.state_mut().session = load();
    h.run_steps(4);
    assert_eq!(h.state().ui.export.dir, texturecraft_ui_egui::state::ExportUi::default().dir);
    h.state_mut().ui.export.size = 512;
    click(&mut h, "Save settings");
    let saved = h.state().session.doc.project.export_settings.as_ref().unwrap();
    assert_eq!(saved["dir"], serde_json::json!(&output));
}

#[test]
fn saving_the_first_project_copy_keeps_the_local_template_for_other_projects() {
    let mut h = harness();
    let mut preset = h.state().session.export_preset("Separate maps").unwrap();
    preset.name = "Studio".into();
    h.state_mut().session.export_presets.list.push(preset.clone());
    h.state_mut().ui.export.preset = preset.name.clone();
    click(&mut h, "Save settings");

    assert_ne!(h.state().ui.export.preset, preset.name);
    assert_eq!(serde_json::to_value(&h.state().ui).unwrap()["export"]["preset"], preset.name);
    let mut other = texturecraft_engine::sample_session(256, 64).unwrap();
    other.export_presets.list.push(preset.clone());
    h.state_mut().session = other;
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    assert_eq!(h.state().ui.export.preset, preset.name);
    assert!(h.state().ui.export.project_templates.is_empty());
}

#[test]
fn an_unrelated_ui_patch_keeps_the_open_export_draft() {
    let mut h = harness();
    h.state_mut().ui.export.size = 1024;
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut settings = serde_json::to_value(&h.state().ui.export).unwrap();
    settings["size"] = serde_json::json!(4096);
    session.doc.project.export_settings = Some(settings);
    h.state_mut().session = session;
    h.run_steps(4);
    assert_eq!(h.state().ui.export.size, 4096);
    h.state_mut().ui.export.size = 2048;

    let ctx = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.set", &serde_json::json!({"swap_views": true}));
    assert_eq!(reply["ok"], true);
    assert!(h.state().ui.swap_views);
    assert_eq!(h.state().ui.export.size, 2048);
    assert_eq!(h.state().ui.export.opened_with.as_ref().unwrap().size, 4096);
    assert_eq!(serde_json::to_value(&h.state().ui).unwrap()["export"]["size"], 1024);
}

#[test]
fn a_local_preset_rename_follows_preferences_while_a_project_setup_is_active() {
    let mut h = harness();
    let mut preset = h.state().session.export_preset("Separate maps").unwrap();
    preset.name = "Studio".into();
    h.state_mut().ui.export.preset = preset.name.clone();
    let mut project = texturecraft_engine::sample_session(256, 64).unwrap();
    project.export_presets.list.push(preset);
    project.doc.project.export_settings = Some(serde_json::to_value(texturecraft_ui_egui::state::ExportUi::default()).unwrap());
    h.state_mut().session = project;
    h.run_steps(4);
    h.state_mut().ui.export.tab = 1;
    h.run_steps(4);
    click(&mut h, "Studio");
    h.key_press(egui::Key::F2);
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("Studio Renamed".into()));
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert!(h.state().session.has_user_export_preset("Studio Renamed"));
    assert_eq!(serde_json::to_value(&h.state().ui).unwrap()["export"]["preset"], "Studio Renamed");

    click(&mut h, "Cancel");
    assert_eq!(serde_json::to_value(&h.state().ui).unwrap()["export"]["preset"], "Studio Renamed");
}

#[test]
fn saving_an_open_window_preserves_newer_client_settings() {
    let mut h = harness();
    let mut newer = serde_json::to_value(&h.state().ui.export).unwrap();
    newer["size"] = serde_json::json!(512);
    texturecraft_engine::execute(&mut h.state_mut().session, "export.settings", &serde_json::json!({"settings": newer})).unwrap();
    h.state_mut().ui.export.padding = "none".into();

    click(&mut h, "Save settings");

    assert!(craft::ui::runtime::toast::snapshot(&h.ctx).into_iter().any(|(_, card)| card.toast.title.as_ref().unwrap_or(&card.toast.message).as_str()
        == "The project's export settings changed. Cancel and reopen Export textures to load them."
        && card.toast.politeness == craft::ui::contract::Politeness::Assertive));
    assert_eq!(h.state().session.doc.project.export_settings.as_ref(), Some(&newer));
    assert!(h.state().ui.windows.export);
    click(&mut h, "Cancel");
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    assert_eq!(h.state().ui.export.size, 512);

    click(&mut h, "Reset all");
    let reset_size = h.state().ui.export.size;
    click(&mut h, "Save settings");
    assert!(!h.state().ui.windows.export);
    assert_eq!(h.state().session.doc.project.export_settings.as_ref().unwrap()["size"], reset_size);
}

#[test]
fn a_matching_local_template_can_change_without_replacing_the_project_copy() {
    let mut h = harness();
    let mut preset = h.state().session.export_preset("Separate maps").unwrap();
    preset.name = "Studio".into();
    preset.maps.truncate(1);
    preset.maps[0].format = texturecraft_engine::formats::FileFormat::Png;
    preset.maps[0].file = "$textureSet_project".into();
    h.state_mut().session.export_presets.list.push(preset.clone());
    h.state_mut().ui.export.preset = preset.name.clone();
    click(&mut h, "Save settings");
    let bytes = h.state().session.to_project_bytes().unwrap();
    let mut h = harness_with_library(texturecraft_engine::Session::from_project_bytes(&bytes).unwrap(), Some(preset.clone()));

    let local = h.state_mut().session.export_presets.list.iter_mut().find(|p| p.name == preset.name).unwrap();
    local.maps[0].file = "$textureSet_local".into();
    h.state_mut().ui.export.tab = 2;
    h.run_steps(4);

    let set = &h.state().session.doc.project.texture_sets[0].name;
    assert!(h.query_by_role_and_label(egui::Role::TreeItem, &format!("{set}_project.png")).is_some());
    click(&mut h, "Save settings");
    let saved = h.state().session.doc.project.export_settings.as_ref().unwrap();
    assert_eq!(saved["templates"][saved["preset"].as_str().unwrap()], serde_json::json!(preset));
}

#[test]
fn saved_export_settings_follow_each_project_and_fall_back_when_the_folder_disappears() {
    use texturecraft_engine::Session;

    let mut h = harness();
    let dir = folder("settings");
    std::fs::create_dir_all(&dir).unwrap();
    let settings = &mut h.state_mut().ui.export;
    settings.dir = dir.display().to_string();
    settings.preset = "glTF PBR Metal Roughness".into();
    settings.format = "targa".into();
    settings.size = 1024;
    settings.padding = "none".into();
    settings.skip = vec![1];
    settings.sets.insert(0, SetExport { size: Some(128), ..Default::default() });
    click(&mut h, "Save settings");
    let first = h.state().session.to_project_bytes().unwrap();

    h.state_mut().session = texturecraft_engine::sample_session(256, 64).unwrap();
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    assert_eq!(h.state().ui.export.size, 1024, "a project without settings starts from the last global values");
    assert!(h.state().ui.export.skip.is_empty());
    h.state_mut().ui.export.size = 512;
    click(&mut h, "Save settings");
    let second = h.state().session.to_project_bytes().unwrap();

    h.state_mut().session = Session::from_project_bytes(&first).unwrap();
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    let settings = &h.state().ui.export;
    assert_eq!(settings.size, 1024);
    assert_eq!(settings.dir, dir.display().to_string());
    assert_eq!(settings.skip, vec![1]);
    assert_eq!(overrides(&h).size, Some(128));
    assert_eq!(settings.preset, "glTF PBR Metal Roughness");
    assert_eq!(settings.format, "targa");
    assert_eq!(settings.padding, "none");
    std::fs::remove_dir_all(&dir).unwrap();

    let fresh = harness_with_session(Session::from_project_bytes(&first).unwrap());
    assert_eq!(fresh.state().ui.export.dir, texturecraft_ui_egui::state::ExportUi::default().dir);
    assert_eq!(fresh.state().ui.export.skip, vec![1]);
    let other = harness_with_session(Session::from_project_bytes(&second).unwrap());
    assert_eq!(other.state().ui.export.size, 512);
    assert!(other.state().ui.export.skip.is_empty());
}

#[test]
fn psd_exports_show_the_file_color_space_and_layer_names() {
    let mut h = harness();
    h.state_mut().ui.export.format = "psd".into();
    h.run_steps(4);
    assert!(h.query_by_label("All PSD maps are layers in one file.").is_some());
    let plan = texturecraft_engine::execute(&mut h.state_mut().session, "export.plan", &serde_json::json!({"ts": 0, "format": "psd"})).unwrap();
    let layers = plan[0]["layers"].as_array().unwrap().iter().map(|layer| layer["name"].as_str().unwrap()).collect::<Vec<_>>().join(", ");
    assert!(!layers.is_empty());
    let space = plan[0]["colorSpace"].as_str().unwrap();
    assert!(space.contains("sRGB"));
    h.state_mut().ui.export.tab = 2;
    h.run_steps(4);
    assert!(h.query_all_by_label(&layers).next().is_some());
    assert!(h.query_all_by_label(space).next().is_some());
}

#[test]
fn the_project_keeps_custom_export_maps_without_replacing_a_local_template() {
    let mut h = harness();
    let mut template = h.state().session.export_preset("Separate maps").unwrap();
    template.name = "Studio".into();
    template.maps.truncate(1);
    template.maps[0].format = texturecraft_engine::formats::FileFormat::Png;
    template.maps[0].file = "$textureSet_project".into();
    h.state_mut().session.export_presets.list.push(template.clone());
    h.state_mut().ui.export.preset = template.name.clone();
    click(&mut h, "Save settings");
    let bytes = h.state().session.to_project_bytes().unwrap();

    let session = texturecraft_engine::Session::from_project_bytes(&bytes).unwrap();
    template.maps[0].file = "$textureSet_local".into();
    let mut h = harness_with_library(session, Some(template.clone()));
    h.state_mut().ui.export.tab = 2;
    h.run_steps(4);
    let set = &h.state().session.doc.project.texture_sets[0].name;
    assert!(h.query_by_role_and_label(egui::Role::TreeItem, &format!("{set}_project.png")).is_some());
    assert_eq!(h.state().session.export_preset("Studio").unwrap(), template);
}

#[test]
fn an_incomplete_setup_drops_the_previous_projects_embedded_template() {
    use serde_json::json;
    use texturecraft_engine::{Session, execute};
    use texturecraft_ui_egui::state::ExportUi;

    let mut h = harness();
    let mut template = h.state().session.export_preset("Separate maps").unwrap();
    template.name = "Studio".into();
    h.state_mut().ui.export.preset = template.name.clone();
    h.state_mut().session.export_presets.list.push(template);
    click(&mut h, "Save settings");
    let bytes = h.state().session.to_project_bytes().unwrap();

    let mut h = harness_with_session(Session::from_project_bytes(&bytes).unwrap());
    assert!(h.state().ui.export.project_templates.contains_key("Studio"));
    assert_eq!(h.state().ui.export.preset, "Studio");

    let mut same = harness_with_session(Session::from_project_bytes(&bytes).unwrap());
    execute(&mut same.state_mut().session, "export.settings", &json!({"settings": {}})).unwrap();
    click(&mut same, "Cancel");
    same.state_mut().ui.windows.export = true;
    same.run_steps(4);
    assert!(same.state().ui.export.project_templates.is_empty());
    assert_eq!(same.state().ui.export.preset, ExportUi::default().preset);

    let mut other = texturecraft_engine::sample_session(256, 64).unwrap();
    execute(&mut other, "export.settings", &json!({"settings": {}})).unwrap();
    h.state_mut().session = other;
    h.run_steps(4);

    assert!(h.state().ui.export.project_templates.is_empty());
    assert_eq!(h.state().ui.export.preset, ExportUi::default().preset);
}

#[test]
fn a_partial_export_keeps_the_same_file_names_when_the_udim_suffix_is_truncated() {
    use serde_json::json;
    use texturecraft_engine::execute;

    let mut session = tiled_session();
    let mut template = session.export_preset("Separate maps").unwrap();
    template.maps.truncate(1);

    // At the stem limit the automatically appended tile number no longer fits
    template.maps[0].file = "a".repeat(200);
    let all = execute(&mut session, "export.plan", &json!({"preset": template})).unwrap();
    assert_eq!(all.as_array().unwrap().len(), 2);
    let single = execute(&mut session, "export.plan", &json!({"preset": template, "ts": {"sets": 0, "tiles": [1002]}})).unwrap();
    assert_eq!(single.as_array().unwrap().len(), 1);
    assert_eq!(single[0]["file"], all[1]["file"]);
}
