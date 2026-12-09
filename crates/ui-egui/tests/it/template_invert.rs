//! Export dialog › Output templates: each output channel can be inverted from its swatch's
//! right-click menu, and the inversion is saved in the template.

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use serde_json::json;
use texturecraft_engine::core::Channel;
use texturecraft_engine::formats::{Dest, ExportPreset, FileFormat, MapSpec, SourceRef};
use texturecraft_ui_egui::TextureCraftApp;

const TEMPLATE: &str = "Packed test";

mod library;

use library::Library;

fn harness() -> (Harness<'static, TextureCraftApp>, Library) {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();

    // The user's template library is a folder; use a temporary one, not the real one
    let dir = std::env::temp_dir().join(format!("texturecraft-template-invert-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    h.state_mut().session.load_export_presets(dir.clone());
    h.run_steps(4);
    (h, Library(dir))
}

/// Right-click the swatch `swatch` and click the Invert of its menu (the properties panel has Invert controls of its own)
fn toggle_invert(h: &mut Harness<'_, TextureCraftApp>, swatch: &str) {
    let node = h.get_all_by_label(swatch).next().unwrap_or_else(|| panic!("no {swatch} swatch"));
    let at = node.rect().center();
    node.click_secondary();
    h.run_steps(4);

    eprintln!(
        "DIAG invert_toggle_changes_the_saved_template: swatch at {at:?} menu={:?} inverts={:?}",
        h.query_all_by_label("Channel options").map(|n| (n.accesskit_node().role(), n.rect())).collect::<Vec<_>>(),
        h.query_all_by_label("Invert").map(|n| (n.accesskit_node().role(), n.rect())).collect::<Vec<_>>()
    );
    let invert = h.get_all_by_label("Invert").min_by(|a, b| a.rect().center().distance(at).total_cmp(&b.rect().center().distance(at))).unwrap();
    let target = invert.rect().center();
    let (x, y) = (f64::from(target.x), f64::from(target.y));
    eprintln!(
        "DIAG invert_toggle_changes_the_saved_template: nodes under the Invert click {target:?}: {:?} focused={:?}",
        h.query_all_by(|node| node.bounding_box().is_some_and(|b| b.x0 <= x && x <= b.x1 && b.y0 <= y && y <= b.y1))
            .map(|n| (n.accesskit_node().role(), n.accesskit_node().label()))
            .collect::<Vec<_>>(),
        h.query_all_by(|node| node.is_focused()).map(|n| (n.accesskit_node().role(), n.accesskit_node().label())).collect::<Vec<_>>()
    );
    invert.click();
    h.run_steps(4);
    eprintln!(
        "DIAG invert_toggle_changes_the_saved_template: after click draft inverted={:?} menu open={} preset={}",
        h.state().ui.export.draft.as_ref().map(|draft| draft.maps[0].inverted.clone()),
        h.query_all_by_label("Channel options").next().is_some(),
        h.state().ui.export.preset
    );
}

fn template() -> ExportPreset {
    let ch = |channel| SourceRef::Channel { channel, component: 0 };
    ExportPreset {
        name: TEMPLATE.into(),
        maps: vec![MapSpec {
            file: "$mesh_$textureSet_Packed".into(),
            format: FileFormat::Png,
            bit_depth: 8,
            channels: vec![(Dest::R, ch(Channel::Roughness)), (Dest::G, ch(Channel::Metallic)), (Dest::B, SourceRef::Constant(0.5))],
            inverted: Vec::new(),
        }],
    }
}

#[test]
fn invert_toggle_changes_the_saved_template() {
    let (mut h, _library) = harness();
    let app = h.state_mut();
    app.run("export.preset.save", json!({ "preset": serde_json::to_value(template()).unwrap() })).expect("save template");
    app.ui.export.preset = TEMPLATE.into();
    app.ui.export.tab = 1;
    app.ui.windows.export = true;
    h.run_steps(4);

    let saved = |h: &Harness<'_, TextureCraftApp>| h.state().session.export_preset(TEMPLATE).unwrap().maps[0].inverted.clone();
    assert!(saved(&h).is_empty());

    // Three maps in R, G and B: one swatch per channel
    for swatch in ["R: Roughness, gray value", "G: Metallic, gray value", "B: Constant 0.50"] {
        assert!(h.query_all_by_label(swatch).next().is_some(), "{swatch}");
    }
    toggle_invert(&mut h, "G: Metallic, gray value");
    assert_eq!(saved(&h), vec![Dest::G], "the second channel (G) is inverted");
    // The inverted state is the swatch's description: its name stays the same
    toggle_invert(&mut h, "G: Metallic, gray value");
    assert!(saved(&h).is_empty(), "a second click turns it off");
}
