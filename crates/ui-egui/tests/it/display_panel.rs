//! Display Settings picks its tone mapping from a dropdown and leaves the AO intensity to Shader Settings

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_ui_egui::TextureCraftApp;

const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 960.0);

/// Small texture and bake sizes keep the sample session fast; the panel doesn't depend on them
const TEXTURE_RESOLUTION: u32 = 256;
const BAKE_RESOLUTION: u32 = 64;

/// Frames for the first layout and fonts to settle
const STARTUP_FRAMES: usize = 4;

#[test]
fn display_picks_the_tone_mapping_from_a_dropdown() {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    // The labels below are English; a first run would speak the system's language
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    // Display Settings sits in the icon column: Window ▸ Views shows it in its flyout
    let ctx = harness.ctx.clone();
    texturecraft_ui_egui::menus::invoke(harness.state_mut(), &ctx, "ui.view.display");
    harness.run_steps(STARTUP_FRAMES);

    let tone_mapping = harness.get_by_role_and_label(Role::ComboBox, "Tone mapping");
    assert_eq!(tone_mapping.accesskit_node().value().as_deref(), Some("ACES filmic"), "the tone mapping is a dropdown showing ACES filmic");
    assert!(harness.query_by_label("Ambient occlusion intensity").is_none(), "the AO intensity is in Shader Settings");
}

fn has_visible_label(harness: &Harness<'_, TextureCraftApp>, text: &str) -> bool {
    harness.query_all_by_role(Role::Label).any(|node| node.accesskit_node().label().as_deref() == Some(text))
}

fn paints_single_line(shape: &egui::Shape, clip: egui::Rect, caption: &str) -> bool {
    match shape {
        egui::Shape::Text(text) => text.galley.text() == caption && text.galley.rows.len() == 1 && clip.contains_rect(text.visual_bounding_rect()),
        egui::Shape::Vec(shapes) => shapes.iter().any(|shape| paints_single_line(shape, clip, caption)),
        _ => false,
    }
}

#[test]
fn display_dropdowns_and_wireframe_swatch_keep_their_visible_labels() {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    let ctx = harness.ctx.clone();
    texturecraft_ui_egui::menus::invoke(harness.state_mut(), &ctx, "ui.view.display");
    harness.run_steps(STARTUP_FRAMES);

    harness.get_by_role_and_label(Role::Tab, "Environment settings").click();
    harness.run_steps(20);
    for label in ["Environment Map", "Environment Alignment", "Computation mode"] {
        assert!(has_visible_label(&harness, label), "{label} is shown beside its control");
    }
    assert!(!has_visible_label(&harness, "Environment map color space"), "the Auto selector has no separate visible caption");
    assert!(harness.query_by_role_and_label(Role::ComboBox, "Environment map color space").is_some());
    let map = harness.get_by_role_and_label(Role::ComboBox, "Environment Map").rect();
    let alignment = harness.get_by_role_and_label(Role::ComboBox, "Environment Alignment").rect();
    assert!((map.left() - alignment.left()).abs() <= 2.0, "environment controls start in the same column");

    harness.get_by_role_and_label(Role::Tab, "Camera settings").click();
    harness.run_steps(20);
    for label in ["Preset", "Tone mapping"] {
        assert!(has_visible_label(&harness, label), "{label} is shown beside its control");
    }
    let preset = harness.get_by_role_and_label(Role::ComboBox, "Preset").rect();
    let tone = harness.get_by_role_and_label(Role::ComboBox, "Tone mapping").rect();
    assert!((preset.left() - tone.left()).abs() <= 2.0, "camera controls start in the same column");

    harness.get_by_role_and_label(Role::Tab, "Visualization settings").click();
    harness.run_steps(20);
    assert!(has_visible_label(&harness, "Wireframe color"), "the disabled wireframe swatch retains its label");

    harness.get_by_role_and_label(Role::Tab, "Render settings").click();
    harness.run_steps(20);
    const TAA_CAPTION: &str = "Temporal anti-aliasing (refines the 3D view while it is still)";
    assert!(
        harness.output().shapes.iter().any(|clipped| paints_single_line(&clipped.shape, clipped.clip_rect, TAA_CAPTION)),
        "the whole temporal anti-aliasing caption paints on one line in the default Display Settings flyout",
    );
    let taa = harness.get_by_role_and_label(Role::CheckBox, TAA_CAPTION);
    let before = harness.state().session.doc.project.display.taa;
    taa.click();
    harness.run_steps(3);
    assert_ne!(harness.state().session.doc.project.display.taa, before, "the full caption still toggles Temporal anti-aliasing");
}

/// A group's rows stand in from its heading
#[test]
fn rows_of_a_group_are_set_in() {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    let ctx = harness.ctx.clone();
    texturecraft_ui_egui::menus::invoke(harness.state_mut(), &ctx, "ui.view.display");
    harness.run_steps(STARTUP_FRAMES);

    let heading = harness.get_by_role_and_label(Role::Heading, "Environment").rect();
    let row = harness.get_by_role_and_label(Role::CheckBox, "Override environment map color space").rect();
    assert!(row.left() > heading.left(), "the row {row:?} starts further in than its heading {heading:?}");
}
