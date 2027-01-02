//! The 2D view of a UV tile project (the tile info toggle exists only there and flips the saved flag)
//! and the Display Settings Visualization controls that inspect it

use egui::Role;
use egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::Session;
use texturecraft_engine::geom::primitives;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::ViewLayout;

const BUTTON: &str = "UV tile info";
const SETTLE_FRAMES: usize = 3;

fn app_with(session: Session) -> Harness<'static, TextureCraftApp> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1000.0))
        .with_pixels_per_point(1.0)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().ui.layout = ViewLayout::Only3D;
    harness.run_steps(4);

    // The 3D view then fills the rect the 2D view fills
    harness.state_mut().ui.layout = ViewLayout::Only2D;
    harness.run_steps(4);
    harness
}

fn tiled_app() -> Harness<'static, TextureCraftApp> {
    app_with(Session::new_project("Tiles", primitives::udim_plane().unwrap(), "builtin:udim_plane", None, 128).unwrap())
}

/// Whether the toggle reports itself on
fn toggled_on(harness: &Harness<'_, TextureCraftApp>) -> bool {
    harness.get_by_role_and_label(Role::Button, BUTTON).accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn the_tile_info_button_exists_only_in_uv_tile_projects_and_toggles_the_numbers() {
    let plain = app_with(texturecraft_engine::sample_session(256, 64).unwrap());
    assert!(plain.query_by_role_and_label(Role::Button, BUTTON).is_none(), "no UV tiles, no button");

    let mut harness = tiled_app();
    assert!(harness.state().ui.uv_tile_info && toggled_on(&harness), "numbers and label on to start with");
    harness.get_by_role_and_label(Role::Button, BUTTON).click();
    harness.run_steps(SETTLE_FRAMES);
    assert!(!harness.state().ui.uv_tile_info && !toggled_on(&harness), "hidden after the click");
    harness.get_by_role_and_label(Role::Button, BUTTON).click();
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.state().ui.uv_tile_info && toggled_on(&harness), "shown again");
}

/// The app with Display Settings open from the rail
fn display_settings_app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(4);
    harness
        .get_all_by_role(Role::Button)
        .find(|b| b.accesskit_node().label().is_some_and(|l| l == "Display Settings" || l.starts_with("Display Settings (")))
        .unwrap()
        .click();
    harness.run_steps(SETTLE_FRAMES);
    harness.get_by_role_and_label(Role::Tab, "Visualization settings").click();
    harness.run_steps(25);
    harness
}

#[test]
fn the_wireframe_opacity_slider_starts_at_40_and_the_color_is_editable() {
    let mut harness = display_settings_app();
    harness.get_by_role_and_label(Role::Slider, "Wireframe opacity").scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
    assert_eq!(harness.state().ui.wireframe_opacity, 40.0);
    let button = harness.get_all_by_label("Wireframe color").find(|node| node.accesskit_node().role() == Role::ColorWell).unwrap();
    assert!(!button.accesskit_node().is_disabled());
    button.click();
    harness.run_steps(4);
    assert!(harness.query_by_label("Hex color").is_some());
}

#[test]
fn inspection_follows_the_channel_and_grid_in_the_view() {
    use texturecraft_engine::{ViewMode, core::Channel};
    let mut h = display_settings_app();
    h.get_by_label("Show grid").scroll_to_me();
    h.run_steps(SETTLE_FRAMES);
    h.get_by_label("Show grid").click();
    h.run_steps(SETTLE_FRAMES);
    assert!(h.state().session.doc.project.display.inspection.grid);
    assert!(h.query_by_label_contains("Grid step:").is_some());
    assert!(h.get_by_label("Color by sign").accesskit_node().is_disabled());
    h.state_mut().session.view = ViewMode::Channel(Channel::Height);
    h.run_steps(SETTLE_FRAMES);
    assert!(!h.get_by_label("Color by sign").accesskit_node().is_disabled());
    h.get_by_label("Color by sign").scroll_to_me();
    h.run_steps(SETTLE_FRAMES);
    h.get_all_by_label("Channel component").find(|n| n.accesskit_node().role() == Role::ComboBox).unwrap().click();
    h.run_steps(SETTLE_FRAMES);
    assert!(h.query_by_label("Red").is_none());
    h.get_by_label("Alpha (opacity)").click();
    h.run_steps(SETTLE_FRAMES);
    assert!(h.query_by_label("Height / Alpha (opacity)").is_some());
    assert!(h.get_by_label("Color by sign").accesskit_node().is_disabled());
}

#[test]
fn display_settings_offers_the_unlit_switch_on_by_default() {
    use texturecraft_engine::{ViewMode, core::Channel};
    let label = "Display solo view without lighting (unlit)";
    let mut h = display_settings_app();
    assert!(h.state().session.doc.project.display.solo_unlit);
    assert!(h.get_by_label(label).accesskit_node().is_disabled(), "the switch is for channel views");
    h.state_mut().session.view = ViewMode::Channel(Channel::BaseColor);
    h.run_steps(SETTLE_FRAMES);
    h.get_by_label(label).scroll_to_me();
    h.run_steps(SETTLE_FRAMES);
    h.get_by_label(label).click();
    h.run_steps(SETTLE_FRAMES);
    assert!(!h.state().session.doc.project.display.solo_unlit, "the switch turns the lighting on for channel views");
}
