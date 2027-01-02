//! The 2D view of a UV tile project: the tile info toggle exists only there and flips the saved flag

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

fn selected_tile() -> Harness<'static, TextureCraftApp> {
    let mut h = tiled_app();
    let row = h.get_by_role_and_label(Role::TreeItem, "UV tile 1001").rect();
    crate::filter_support::click_at(&mut h, egui::pos2(row.left() + row.width() * 0.25, row.center().y));
    h.run_steps(4);
    h
}

#[test]
fn tile_details_accept_an_unfocused_accessibility_replacement() {
    let mut h = selected_tile();
    let before = h.state().session.history_labels().len();
    let (target_node, target_tree) = h.get_by_role_and_label(Role::TextInput, "Tile name").accesskit_node().locate();
    h.input_mut().events.push(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::SetValue,
        target_node,
        target_tree,
        data: Some(egui::accesskit::ActionData::Value("Arm".into())),
    }));
    h.run_steps(3);

    let set = h.state_mut().run("textureSet.inspect", serde_json::Value::Null).unwrap();
    assert_eq!(set["tiles"][0]["name"], "Arm");
    assert_eq!(h.state().session.history_labels().len(), before + 1);
}

#[test]
fn tile_details_keep_the_description_when_pasting_into_name() {
    let mut h = selected_tile();
    let before = h.state().session.history_labels().len();
    h.get_by_role_and_label(Role::TextInput, "Tile description").click();
    h.run_steps(2);
    h.event(egui::Event::Text("Left sleeve".into()));
    h.run_steps(2);
    let pos = h.get_by_role_and_label(Role::TextInput, "Tile name").rect().center();
    h.hover_at(pos);
    h.run_steps(2);
    h.event(egui::Event::MiddleClickPaste { pos, text: "Arm".into() });
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);

    let set = h.state_mut().run("textureSet.inspect", serde_json::Value::Null).unwrap();
    assert_eq!(set["tiles"][0]["description"], "Left sleeve");
    assert_eq!(set["tiles"][0]["name"], "Arm");
    assert_eq!(h.state().session.history_labels().len(), before + 2);
}

#[test]
fn tile_details_edit_and_cancel_on_the_selected_tile() {
    let mut h = selected_tile();
    let before = h.state().session.history_labels().len();
    for (field, text, key) in
        [("Tile name", "Sleeve", egui::Key::Enter), ("Tile description", "Draft", egui::Key::Escape), ("Tile description", "Left arm", egui::Key::Enter)]
    {
        h.get_by_role_and_label(Role::TextInput, field).click();
        h.run_steps(2);
        h.event(egui::Event::Text(text.into()));
        h.run_steps(2);
        h.key_press(key);
        h.run_steps(3);
    }
    assert_eq!(h.state().session.history_labels().len(), before + 2);
    assert!(h.query_by_role_and_label(Role::TreeItem, "1001  Sleeve").is_some());
    let set = h.state_mut().run("textureSet.inspect", serde_json::Value::Null).unwrap();
    assert_eq!(set["tiles"][0]["description"], "Left arm");
    assert!(set["tiles"][1].get("name").is_none());
}

#[test]
fn tile_details_mark_and_clear_an_override_matching_the_set_size() {
    const REMOVE: &str = "Remove resolution override";
    let mut h = tiled_app();
    h.set_size(egui::vec2(1600.0, 1500.0));
    h.state_mut().session.doc.project.texture_sets[0].tile_resolutions.insert(1002, 128);
    h.run_steps(3);
    let before = h.state().session.history_labels().len();
    h.get_by_label("UV tile 1002 resolution").click();
    h.run_steps(3);
    // The select reveals the current size on opening. Bring the reset row into view before measuring its right edge.
    h.get_by_role_and_label(Role::ListBoxOption, REMOVE).scroll_to_me();
    h.run_steps(SETTLE_FRAMES);
    let option = h.get_by_role_and_label(Role::ListBoxOption, REMOVE).rect();
    assert!(option.width() > 128.0, "the entire label needs a click target: {option:?}");
    crate::filter_support::click_at(&mut h, egui::pos2(option.right() - 6.0, option.center().y));
    h.run_steps(3);
    assert!(h.state().session.doc.project.texture_sets[0].tile_resolutions.is_empty(), "right-edge click on {option:?} should clear the override");
    assert_eq!(h.state().session.history_labels().len(), before + 1);
    h.state_mut().session.undo().unwrap();
    assert_eq!(h.state().session.doc.project.texture_sets[0].tile_resolutions[&1002], 128);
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
