//! Shader Settings shows each of its settings once: the height strength lives in the texture set settings

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::Panel;

const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 960.0);

/// Small texture and bake sizes keep the sample session fast; the panel doesn't depend on them
const TEXTURE_RESOLUTION: u32 = 256;
const BAKE_RESOLUTION: u32 = 64;

/// Frames for the first layout and fonts to settle
const STARTUP_FRAMES: usize = 4;

#[test]
fn shader_settings_leave_the_height_strength_to_the_texture_set_settings() {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));

    // The labels below are English; a first run would speak the system's language
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    // Shader Settings is a panel of the dock's icon column: Window ▸ Views shows it in the column's flyout
    crate::show_rail_panel(&mut harness, "ui.view.shader", Panel::Shader);

    // A slider field's group and its number field carry the field's name, so a setting is any node of that name
    assert!(harness.query_all_by_label("AO Intensity").next().is_some(), "the Shader Settings panel is shown");

    // Only Shader Settings can show the slider while Texture Set Settings is hidden
    assert!(!harness.state().ui.dock.is_visible(Panel::TextureSetSettings), "Texture Set Settings is behind Layers");
    assert!(harness.query_all_by_label("Height to normal strength").next().is_none());
}

/// The Shader Settings flyout on its Displacement & tessellation tab
fn displacement_tab() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    crate::show_rail_panel(&mut harness, "ui.view.shader", Panel::Shader);
    harness.get_by_role_and_label(egui::Role::Tab, "Displacement & tessellation").click();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// The tab's Restore defaults button: the last one on screen
fn restore<'h>(harness: &'h Harness<'_, TextureCraftApp>) -> egui_kittest::Node<'h> {
    harness.get_all_by_role_and_label(egui::Role::Button, "Restore defaults").last().expect("the tab has a Restore defaults button")
}

#[test]
fn restore_defaults_puts_the_subdivision_back_to_automatic() {
    let mut harness = displacement_tab();
    assert_eq!(harness.state().session.doc.project.display.subdivision, None, "projects start Automatic");
    assert!(restore(&harness).accesskit_node().is_disabled(), "nothing to restore yet");

    harness.state_mut().run("display.set", serde_json::json!({"subdivision": 3}));
    harness.run_steps(STARTUP_FRAMES);
    assert!(!restore(&harness).accesskit_node().is_disabled(), "a count is a change from the defaults");

    restore(&harness).click();
    harness.run_steps(STARTUP_FRAMES);
    assert_eq!(harness.state().session.doc.project.display.subdivision, None);
}

#[test]
fn the_panel_says_when_the_triangle_limit_cuts_the_count_back() {
    let mut harness = displacement_tab();
    let triangles = harness.state().session.mesh.triangle_count();
    harness.state_mut().run("display.set", serde_json::json!({"subdivision": 6}));
    harness.run_steps(STARTUP_FRAMES);
    let limited = texturecraft_render::level_for_request(triangles, Some(6)).1;
    assert!(limited, "the sample mesh has {triangles} triangles: too many for count 6");
    assert!(harness.query_all_by_label_contains("Limited to").next().is_some(), "the panel names the limit");

    harness.state_mut().run("display.set", serde_json::json!({"subdivision": 0}));
    harness.run_steps(STARTUP_FRAMES);
    assert!(harness.query_all_by_label_contains("Limited to").next().is_none(), "no note while the count is within the limit");
}
