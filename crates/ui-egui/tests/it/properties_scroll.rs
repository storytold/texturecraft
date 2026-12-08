//! The docked Properties panel keeps its scroll place per layer: selecting another layer and coming back lands where
//! it was, and a layer never shown starts at the top

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use texturecraft_engine::{Tool, execute};
use texturecraft_ui_egui::TextureCraftApp;

use crate::{BAKE_RESOLUTION, REDRAW_FRAMES, STARTUP_FRAMES, TEXTURE_RESOLUTION, click_at, click_widget};

/// Short enough that a fill's Properties scrolls
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 1000.0);

/// The app with two UV fills ("Fill A", "Fill B") and a folder ("Group C", a short panel without jump tabs), Fill A
/// selected
fn harness() -> Harness<'static, TextureCraftApp> {
    let mut session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    execute(&mut session, "layer.add.group", &json!({"name": "Group C"})).unwrap();
    for name in ["Fill B", "Fill A"] {
        let layer = execute(&mut session, "layer.add.fill", &json!({})).unwrap()["layer"].as_u64().unwrap();
        execute(&mut session, "layer.rename", &json!({"layer": layer, "name": name})).unwrap();
        execute(&mut session, "layer.fill.projection", &json!({"layer": layer, "projection": "uv"})).unwrap();
    }

    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));

    // The labels below are English; a first run would speak the system's language
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// Selects the Layers panel row named `name` with a pointer click, as a user does
fn select_row(harness: &mut Harness<'_, TextureCraftApp>, name: &str) {
    let at = harness.get_by_label(name).rect().center();
    click_at(harness, at);
    harness.run_steps(REDRAW_FRAMES);
}

/// Whether the docked jump tab `name` is the lit one: its section is the one in view
fn tab_lit(harness: &Harness<'_, TextureCraftApp>, name: &str) -> bool {
    harness.get_by_role_and_label(Role::Tab, name).accesskit_node().is_selected() == Some(true)
}

#[test]
fn coming_back_to_a_layer_lands_where_its_properties_were_scrolled() {
    lands_where_each_layer_was_scrolled(harness());
}

/// Polygon fill cannot fill a fill layer, so the layer's own sheet shows, and it keeps its own place as with any tool
#[test]
fn a_greyed_polygon_fill_tool_keeps_each_layers_own_place() {
    let mut harness = harness();
    harness.state_mut().session.tool.tool = Tool::PolygonFill;
    harness.run_steps(REDRAW_FRAMES);
    lands_where_each_layer_was_scrolled(harness);
}

/// Scrolls Fill A down to MATERIAL through its jump tab, then checks a folder in between keeps it there and Fill B
/// keeps its own place, the top
fn lands_where_each_layer_was_scrolled(mut harness: Harness<'_, TextureCraftApp>) {
    select_row(&mut harness, "Fill A");
    assert!(tab_lit(&harness, "Fill"), "a fill never shown starts at the top");

    click_widget(&mut harness, Role::Tab, "Material");
    harness.run_steps(REDRAW_FRAMES);
    assert!(tab_lit(&harness, "Material"), "the jump scrolled down to MATERIAL");
    assert!(!tab_lit(&harness, "Fill"));

    select_row(&mut harness, "Group C");
    assert!(harness.query_by_role_and_label(Role::Tab, "Material").is_none(), "a folder shows no fill tabs");

    select_row(&mut harness, "Fill A");
    assert!(tab_lit(&harness, "Material"), "Fill A is back where it was scrolled");
    assert!(!tab_lit(&harness, "Fill"));

    select_row(&mut harness, "Fill B");
    assert!(tab_lit(&harness, "Fill"), "another fill keeps its own place: the top");
    assert!(!tab_lit(&harness, "Material"));
}
