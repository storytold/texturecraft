//! A fill's Symmetry section: its switch shows the rows of each kind, a UV fill says why it has none, and the radial count stays whole

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use texturecraft_engine::core::{FillSymmetry, LayerId, SymmetryKind};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::{Dock, Panel};

use crate::fill_support::{click_label, click_node, fill_app, fill_of};
use crate::filter_support::{along, click_at, drag, undo_depth};
use crate::{PROPERTIES_WINDOW, SETTLE_FRAMES};

/// The app with a new fill layer (projected as `projection`) selected, its Symmetry tab clicked, and its layer id
fn app_with_fill(projection: &str) -> (Harness<'static, TextureCraftApp>, u64) {
    let (harness, LayerId(layer)) = fill_app(json!({}), Some(projection), Some("Symmetry"), PROPERTIES_WINDOW);
    (harness, layer)
}

/// The fill layer's symmetry as the document holds it
fn symmetry(harness: &Harness<'_, TextureCraftApp>, layer: u64) -> FillSymmetry {
    fill_of(harness, LayerId(layer)).sampling.symmetry
}

/// The app with a planar fill's radial symmetry on (six copies over a full turn) and its radial rows showing
fn app_with_radial() -> (Harness<'static, TextureCraftApp>, u64) {
    let (mut harness, layer) = app_with_fill("planar");
    harness.state_mut().run("layer.fill.projection", json!({"layer": layer, "symmetry": true, "symmetryType": "radial"}));
    harness.run_steps(SETTLE_FRAMES);
    (harness, layer)
}

/// The Count track's start: the fewest copies
const COUNT_TRACK_FEWEST: f32 = *FillSymmetry::COUNTS.start() as f32;

/// The Count track's end; a typed count reaches further
const COUNT_TRACK_MOST: f32 = 16.0;

/// Where the Count track shows `count` copies
fn count_at(harness: &Harness<'_, TextureCraftApp>, count: f32) -> egui::Pos2 {
    let track = harness.get_by_role_and_label(Role::Slider, "Count").rect();
    along(track, (count - COUNT_TRACK_FEWEST) / (COUNT_TRACK_MOST - COUNT_TRACK_FEWEST))
}

/// A real pointer click on the Symmetry section's gate: the switch at the end of its caption, which the section names after what it does ("Enable")
fn click_symmetry_switch(harness: &mut Harness<'_, TextureCraftApp>) {
    let at = harness.get_by_role_and_label(Role::Group, "Symmetry").get_by_role_and_label(Role::Switch, "Enable").rect().center();
    click_at(harness, at);
    harness.run_steps(SETTLE_FRAMES);
}

#[test]
fn fill_guide_resets_only_the_requested_values_in_one_step() {
    let (mut h, layer) = app_with_radial();
    h.state_mut().run(
        "layer.fill.projection",
        json!({
            "layer": layer, "symmetryAxis": "y", "flipCopy": [true, false],
            "axisPosition": [0.2, 0.3, -0.5], "symmetryCount": 11, "angleSpan": 140
        }),
    );
    h.run_steps(SETTLE_FRAMES);
    let initial = symmetry(&h, layer);
    let depth = undo_depth(&h);
    click_node(&mut h, Role::Button, "Reset count and angle span");
    let reset = FillSymmetry { count: 6, span: 360.0, ..initial };
    assert_eq!(symmetry(&h, layer), reset);
    assert_eq!(undo_depth(&h), depth + 1);

    h.get_by_role_and_label(Role::Button, "Reset axis position").focus();
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(SETTLE_FRAMES);
    assert_eq!(symmetry(&h, layer), FillSymmetry { position: [0.0; 3], ..reset });
    assert_eq!(undo_depth(&h), depth + 2);
    click_node(&mut h, Role::Button, "Reset axis position");
    assert_eq!(undo_depth(&h), depth + 2);
    crate::filter_support::undo(&mut h);
    assert_eq!(symmetry(&h, layer), reset);
    crate::filter_support::undo(&mut h);
    assert_eq!(symmetry(&h, layer), initial);
}

#[test]
fn fill_guide_is_a_display_preference_independent_of_brush_symmetry() {
    let (mut h, layer) = app_with_radial();
    let before = symmetry(&h, layer);
    let brush = h.state().ui.symmetry;
    let depth = undo_depth(&h);
    assert!(h.query_by_role_and_label(Role::ColorWell, "Guide color").is_none());
    click_node(&mut h, Role::CheckBox, "Show fill symmetry in 3D");
    h.get_by_role_and_label(Role::ColorWell, "Guide color");
    let saved = serde_json::to_value(&h.state().ui).unwrap();
    assert_eq!(saved["show_fill_symmetry"], true);
    assert_eq!(h.state().ui.symmetry, brush);
    assert_eq!(symmetry(&h, layer), before);
    assert_eq!(undo_depth(&h), depth);
}

fn arm_guide_pick(h: &mut Harness<'_, TextureCraftApp>) {
    let bar = h.get_by_role_and_label(Role::ColorWell, "Guide color").rect();
    let pick = h.get_all_by_role_and_label(Role::Button, "Pick color").find(|node| bar.y_range().contains(node.rect().center().y)).unwrap().rect();
    click_at(h, pick.center());
    h.run_steps(SETTLE_FRAMES);
    assert!(h.state().screen_pick.armed().is_some());
}

#[test]
fn guide_pick_stays_armed_when_properties_is_outside_the_hidden_dock() {
    let (mut h, _) = app_with_radial();
    h.state_mut().ui.toolbar_docks = false;
    h.run_steps(SETTLE_FRAMES);

    click_node(&mut h, Role::CheckBox, "Show fill symmetry in 3D");
    arm_guide_pick(&mut h);
}

#[test]
fn fill_guide_hiding_the_color_bar_cancels_its_pick() {
    let (mut h, _) = app_with_radial();
    click_node(&mut h, Role::CheckBox, "Show fill symmetry in 3D");
    arm_guide_pick(&mut h);
    click_node(&mut h, Role::CheckBox, "Show fill symmetry in 3D");
    assert!(h.state().screen_pick.armed().is_none(), "a hidden guide must not consume the next viewport click");
}

#[test]
fn fill_guide_dismissing_properties_releases_the_next_click_without_hiding_the_overlay() {
    for action in ["ui.hideUi", "ui.view.properties"] {
        let (mut h, _) = app_with_radial();
        click_node(&mut h, Role::CheckBox, "Show fill symmetry in 3D");
        arm_guide_pick(&mut h);
        let ctx = h.ctx.clone();
        let color = h.state().ui.fill_symmetry_color;
        texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, action);
        h.run_steps(1);
        assert!(h.state().screen_pick.armed().is_none() && !h.state().screen_pick.busy(), "{action} must release both waits");
        assert!(h.state().ui.show_fill_symmetry);
        let at = h.state().viewport_rect.center();
        click_at(&mut h, at);
        texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, action);
        h.run_steps(SETTLE_FRAMES);
        assert_eq!(h.state().ui.fill_symmetry_color, color);
    }
}

#[test]
fn fill_guide_popup_owns_its_pick_with_the_docked_properties_closed() {
    let (mut h, _) = app_with_radial();
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, "ui.view.properties");
    h.run_steps(SETTLE_FRAMES);
    let bounds = h.state().viewport_rect;
    h.state_mut().properties_popup = texturecraft_ui_egui::properties_popup::PropertiesPopup { open: true, at: bounds.center(), bounds };
    h.run_steps(SETTLE_FRAMES);
    click_node(&mut h, Role::Tab, "Symmetry");
    click_node(&mut h, Role::CheckBox, "Show fill symmetry in 3D");
    arm_guide_pick(&mut h);
    h.state_mut().properties_popup.open = false;
    h.run_steps(1);
    assert!(h.state().screen_pick.armed().is_none());
    assert!(h.state().ui.show_fill_symmetry);
}

#[test]
fn fill_guide_flyout_stays_for_a_pick_on_the_model_and_releases_it_when_closed() {
    let (mut h, _) = app_with_radial();

    // Properties trades places with a rail panel, so it opens as a flyout from the icon column
    let saved = serde_json::to_string(&h.state().ui.dock).unwrap();
    let swapped = saved.replace("\"Properties\"", "\"Swap\"").replace("\"Shader\"", "\"Properties\"").replace("\"Swap\"", "\"Shader\"");
    h.state_mut().ui.dock = Dock::from_value(serde_json::from_str(&swapped).unwrap());
    h.run_steps(SETTLE_FRAMES);
    crate::show_rail_panel(&mut h, "ui.view.properties", Panel::Properties);
    click_node(&mut h, Role::Tab, "Symmetry");
    click_node(&mut h, Role::CheckBox, "Show fill symmetry in 3D");
    arm_guide_pick(&mut h);

    // The press on the model is the pick's: it does not dismiss the flyout the pick came from
    let color = h.state().ui.fill_symmetry_color;
    let model = h.state().viewport_rect.center();
    click_at(&mut h, model);
    h.run_steps(SETTLE_FRAMES);
    assert!(h.state().screen_pick.armed().is_none(), "the click on the model picks");
    assert_eq!(h.state().ui.flyout, Some(Panel::Properties));
    assert_ne!(h.state().ui.fill_symmetry_color, color, "the guide takes the sampled colour");

    arm_guide_pick(&mut h);
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, "ui.view.properties");
    h.run_steps(1);
    assert!(h.state().screen_pick.armed().is_none() && !h.state().screen_pick.busy(), "a closed flyout releases the pick");
}

#[test]
fn a_flyout_collapses_again_after_the_project_closed_under_a_held_pick_press() {
    let (mut h, _) = app_with_radial();
    click_node(&mut h, Role::CheckBox, "Show fill symmetry in 3D");
    arm_guide_pick(&mut h);

    let model = h.state().viewport_rect.center();
    h.drag_at(model);
    h.run_steps(SETTLE_FRAMES);
    assert!(h.state().screen_pick.armed().is_none(), "the press on the model picks");
    h.state_mut().run("file.close", json!({}));
    h.run_steps(SETTLE_FRAMES);
    assert!(!h.state().session.project_open);
    h.drop_at(model);
    h.run_steps(SETTLE_FRAMES);

    crate::show_rail_panel(&mut h, "ui.view.shader", Panel::Shader);
    click_at(&mut h, model);
    h.run_steps(SETTLE_FRAMES);
    assert_eq!(h.state().ui.flyout, None, "a press outside the flyout collapses it");
}

#[test]
fn the_symmetry_switch_shows_its_rows_and_each_row_changes_the_symmetry() {
    let (mut harness, layer) = app_with_fill("planar");
    let slider = |harness: &Harness<'_, TextureCraftApp>, label: &str| harness.query_by_role_and_label(Role::Slider, label).is_some();

    assert!(harness.query_by_role_and_label(Role::ComboBox, "Type").is_none(), "off, the section is the caption alone");

    click_symmetry_switch(&mut harness);

    assert!(symmetry(&harness, layer).on);
    assert!(harness.query_by_role_and_label(Role::ComboBox, "Type").is_some(), "on, the settings show");
    assert!(slider(&harness, "Axis position X"), "a mirror across X moves along X");
    assert!(!slider(&harness, "Count"), "a mirror has no radial rows");

    harness.state_mut().run("layer.fill.projection", json!({"layer": layer, "symmetryType": "radial", "symmetryAxis": 1}));
    harness.run_steps(SETTLE_FRAMES);

    for label in ["Count", "Angle span", "Axis position X", "Axis position Z"] {
        assert!(slider(&harness, label), "radial round Y: {label}");
    }

    assert!(!slider(&harness, "Axis position Y"), "the turning axis does not move along itself");

    click_symmetry_switch(&mut harness);

    assert!(!symmetry(&harness, layer).on);
    assert_eq!(symmetry(&harness, layer).kind, SymmetryKind::Radial, "switched off, the settings stay");
}

#[test]
fn a_uv_fill_says_why_in_place_of_the_symmetry_switch() {
    let (mut harness, layer) = app_with_fill("uv");

    assert!(harness.query_by_role_and_label(Role::Switch, "Symmetry").is_none(), "no switch to click");

    click_label(&mut harness, "Not available with UV projection");

    assert!(!symmetry(&harness, layer).on, "a UV projection has no symmetry to switch on");
    assert!(harness.query_by_label("Type").is_none(), "its settings stay hidden, not greyed");
}

/// A click on the Count track that rounds to the count it has changes nothing and adds no undo step; a drag to the next whole count is one step
#[test]
fn a_count_click_that_keeps_the_count_adds_no_undo_step_and_a_drag_to_the_next_adds_one() {
    let (mut harness, layer) = app_with_radial();
    let steps = undo_depth(&harness);

    let inside = count_at(&harness, 6.2);
    click_at(&mut harness, inside);

    assert_eq!(symmetry(&harness, layer).count, 6);
    assert_eq!(undo_depth(&harness), steps, "a count that stays six is no edit");

    let (from, to) = (count_at(&harness, 6.0), count_at(&harness, 7.3));
    drag(&mut harness, from, to);

    assert_eq!(symmetry(&harness, layer).count, 7);
    assert_eq!(undo_depth(&harness), steps + 1, "the drag's frames merge into one step");
}

/// A typed count reaches past the track's end, up to the engine's most copies, as the symmetry popup's Count does
#[test]
fn a_typed_count_reaches_past_the_track_to_the_engines_most() {
    let (mut harness, layer) = app_with_radial();

    click_node(&mut harness, Role::SpinButton, "Count");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("40".into()));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(SETTLE_FRAMES);

    assert_eq!(symmetry(&harness, layer).count, 40);
}
