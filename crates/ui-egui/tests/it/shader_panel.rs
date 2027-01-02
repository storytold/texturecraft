//! Shader Settings shows each of its settings once: the height strength lives in the texture set settings

use egui::Role;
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

#[test]
fn shader_settings_keep_section_headers_color_label_and_full_width_shader_bar() {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    crate::show_rail_panel(&mut harness, "ui.view.shader", Panel::Shader);

    let shader = harness.get_by_role_and_label(Role::Button, "open-pbr");
    assert!(shader.rect().width() > 240.0, "the sole shader is displayed in a full-width bar");
    assert!(shader.accesskit_node().is_disabled(), "the sole shader remains read-only");
    let instance_name = harness.get_by_role_and_label(Role::TextInput, "Instance name");
    assert!(
        (instance_name.rect().right() - shader.rect().right()).abs() <= 3.0,
        "the read-only instance name reaches the shader bar's right edge: {:?} against {:?}",
        instance_name.rect(),
        shader.rect()
    );
    assert!(instance_name.accesskit_node().is_disabled(), "the instance name remains read-only");
    assert!(harness.query_all_by_role(Role::Heading).any(|node| node.accesskit_node().label().as_deref() == Some("SHADER PARAMETERS")));
    assert!(harness.query_all_by_role(Role::Label).any(|node| node.accesskit_node().label().as_deref() == Some("Scatter color")));

    harness.get_by_role_and_label(Role::Tab, "Displacement & tessellation").click();
    harness.run_steps(20);
    assert!(harness.query_all_by_role(Role::Heading).any(|node| node.accesskit_node().label().as_deref() == Some("DISPLACEMENT & TESSELLATION")));
    assert!(harness.query_by_role_and_label(Role::CheckBox, "Parallax occlusion (height channel)").is_some());
}
