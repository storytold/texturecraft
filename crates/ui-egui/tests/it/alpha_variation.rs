//! The Alpha tab's Variation band: Along stroke sets the brush's order, the seed shows for random orders only, and the card lists each alpha as a slot

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_engine::paint::BrushAlpha;
use texturecraft_engine::paint::alpha_variation::{VariationAlpha, VariationOrder};
use texturecraft_ui_egui::TextureCraftApp;

use crate::fill_support::click_node;

const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 960.0);
const STARTUP_FRAMES: usize = 4;
const SETTLE_FRAMES: usize = 3;

fn app_on_alpha_tab() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness.get_by_role_and_label(Role::Tab, "Alpha").click();
    harness.run_steps(SETTLE_FRAMES);
    harness
}

/// Scrolls the Variation band's rows into view (the Parameters band right below them)
fn show_variation(harness: &mut Harness<'_, TextureCraftApp>) {
    harness.get_by_role_and_label(Role::Button, "Parameters").scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
}

/// The Along stroke dropdown's orders: the dropdown is named by the order chosen
const ORDERS: [&str; 5] = ["Single", "Random per stroke", "Random per stamp", "In order per stroke", "In order per stamp"];

fn choose_order(harness: &mut Harness<'_, TextureCraftApp>, order: &str) {
    show_variation(harness);
    let shown = ORDERS.into_iter().find(|shown| harness.query_by_role_and_label(Role::ComboBox, shown).is_some());
    click_node(harness, Role::ComboBox, shown.unwrap_or_else(|| panic!("no Along stroke dropdown")));
    click_node(harness, Role::ListBoxOption, order);
}

fn shows(harness: &Harness<'_, TextureCraftApp>, label: &str) -> bool {
    harness.query_all(egui_kittest::kittest::by().label_contains(label)).next().is_some()
}

#[test]
fn along_stroke_sets_the_order_and_the_card_lists_the_alphas() {
    let mut harness = app_on_alpha_tab();
    show_variation(&mut harness);
    assert!(!shows(&harness, "Add alpha"), "Single lists no alphas");

    choose_order(&mut harness, "Random per stamp");
    assert_eq!(harness.state().session.tool.brush.alpha_variation.order, VariationOrder::RandomPerStamp);
    assert!(shows(&harness, "Seed"), "a random order has a seed");
    assert!(shows(&harness, "Add alpha"));

    choose_order(&mut harness, "In order per stroke");
    assert!(!shows(&harness, "Seed"), "an ordered list has no seed");

    let listed = vec![VariationAlpha::Shape(BrushAlpha::Star), VariationAlpha::Shape(BrushAlpha::Square)];
    harness.state_mut().session.tool.brush.alpha_variation.alphas = listed;
    show_variation(&mut harness);
    // The card's title is painted text; each listed alpha is a slot that opens the picker
    for name in ["Star", "Square"] {
        assert!(harness.query_by_role_and_label(Role::ComboBox, name).is_some(), "the card lists {name}");
    }
}

/// The slot's swatch of a library alpha with changed settings
fn configured_swatch(harness: &Harness<'_, TextureCraftApp>) -> Option<egui::TextureId> {
    let manager = harness.ctx.tex_manager();
    let manager = manager.read();
    manager.allocated().find(|(_, meta)| meta.name == "active_brush_alpha").map(|(id, _)| *id)
}

#[test]
fn a_listed_library_alpha_leaves_the_slots_configured_swatch_alone() {
    let mut harness = app_on_alpha_tab();
    let session = &mut harness.state_mut().session;
    texturecraft_engine::execute(session, "tool.brush", &serde_json::json!({"alpha": {"library": "letter_f"}})).unwrap();
    texturecraft_engine::execute(session, "tool.brush", &serde_json::json!({"alphaLibraryParams": {"thickness": 1.5}})).unwrap();
    let variation = serde_json::json!({"order": "inOrderPerStamp", "alphas": [{"library": "letter_f"}]});
    texturecraft_engine::execute(session, "tool.brush", &serde_json::json!({"alphaVariation": variation})).unwrap();
    show_variation(&mut harness);

    let first = configured_swatch(&harness);
    harness.run_steps(SETTLE_FRAMES);

    assert!(first.is_some(), "the slot shows the configured swatch");
    assert_eq!(configured_swatch(&harness), first, "the swatch is not rendered again while the list shows");
}
