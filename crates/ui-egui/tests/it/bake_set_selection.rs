use egui::{Event, Key, Modifiers, PointerButton, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::Session;
use texturecraft_engine::core::{BakeSettings, BakedMap};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::Panel;
use texturecraft_ui_egui::state::Mode;

const OBJS: &str = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\n\
usemtl Leather\nf 1/1 2/2 3/3\nusemtl Metal\nf 1/1 2/2 3/3\nusemtl Glass\nf 1/1 2/2 3/3\nusemtl Rubber\nf 1/1 2/2 3/3\n";

fn four_sets() -> Harness<'static, TextureCraftApp> {
    let mut session = Session::from_mesh_bytes("bake-sets.obj", OBJS.as_bytes(), 128, "Bake sets").unwrap();
    assert_eq!(session.set_count(), 4);
    for (index, set) in session.doc.project.texture_sets.iter_mut().enumerate() {
        set.bake.common.is_enabled = index % 2 == 0;
        set.bake.common.apply_diffusion = index == 2;
        set.bake.maps.select(if index == 2 { &[BakedMap::AmbientOcclusion][..] } else { &[][..] }.iter().copied());
        set.bake.maps.ao.parameters.rays.rays = [16, 24, 32, 48][index];
        set.bake.maps.ao.parameters.ground_plane.offset = index as f32 * 0.1;
    }
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1500.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|context| TextureCraftApp::new(context, session));
    // Exercise settings without starting a background viewport preview
    harness.state_mut().ui.prefs.live_preview_baking = false;
    harness.state_mut().ui.mode = Mode::Baking;
    harness.run_steps(4);
    harness.state_mut().ui.dock.focus(Panel::MeshMapBakers);
    harness.run_steps(3);
    harness
}

fn name(harness: &Harness<'_, TextureCraftApp>, index: usize) -> String {
    harness.state().session.doc.project.texture_sets[index].name.clone()
}

fn select(harness: &mut Harness<'_, TextureCraftApp>, index: usize, modifiers: Modifiers) {
    let position = harness.get_by_role_and_label(Role::Button, &name(harness, index)).rect().center();
    harness.event(Event::ModifiersChanged(modifiers));
    harness.hover_at(position);
    for pressed in [true, false] {
        harness.event(Event::PointerButton { pos: position, button: PointerButton::Primary, pressed, modifiers });
        harness.run_steps(2);
    }
    harness.event(Event::ModifiersChanged(Modifiers::NONE));
    harness.run_steps(3);
}

fn click(harness: &mut Harness<'_, TextureCraftApp>, role: Role, name: &str) {
    harness.get_by_role_and_label(role, name).click();
    harness.run_steps(3);
}

fn settings(harness: &Harness<'_, TextureCraftApp>) -> Vec<BakeSettings> {
    harness.state().session.doc.project.texture_sets.iter().map(|set| set.bake.clone()).collect()
}

#[test]
fn shift_click_checks_a_mixed_map_and_check_all_changes_only_the_range() {
    let mut harness = four_sets();
    let before = settings(&harness);
    select(&mut harness, 0, Modifiers::NONE);
    select(&mut harness, 2, Modifiers::SHIFT);

    for index in 0..4 {
        let label = name(&harness, index);
        let row = harness.get_by_role_and_label(Role::Button, &label);
        assert_eq!(row.accesskit_node().is_selected(), Some(index < 3));
    }
    let map = harness.get_by_role_and_label(Role::CheckBox, "Ambient Occlusion");
    assert_eq!(map.accesskit_node().toggled(), Some(egui::accesskit::Toggled::Mixed));
    assert_eq!(settings(&harness), before, "selecting rows does not change Include in Bake or any other setting");

    click(&mut harness, Role::CheckBox, "Ambient Occlusion");
    let mut expected = before.clone();
    for set in &mut expected[..3] {
        set.maps.ao.is_enabled = true;
    }
    assert_eq!(settings(&harness), expected);

    click(&mut harness, Role::CheckBox, "Check All");
    for set in &mut expected[..3] {
        set.maps.select(BakedMap::ALL);
    }
    assert_eq!(settings(&harness), expected);
}

#[test]
fn the_keyboard_range_assigns_mixed_common_settings_in_one_undo_step() {
    let mut harness = four_sets();
    select(&mut harness, 0, Modifiers::NONE);
    assert!(harness.get_by_role_and_label(Role::Button, &name(&harness, 0)).is_focused());
    for index in 1..=2 {
        harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowDown);
        harness.run_steps(3);
        assert!(
            harness.get_by_role_and_label(Role::Button, &name(&harness, index)).is_focused(),
            "texture set {index}, active set {}",
            harness.state().session.ts()
        );
    }

    harness.state_mut().ui.dock.focus(Panel::CommonSettings);
    harness.run_steps(3);
    let before = settings(&harness);
    let history = harness.state().session.history_labels().len();
    click(&mut harness, Role::CheckBox, "Apply Diffusion");

    let mut expected = before.clone();
    for set in &mut expected[..3] {
        set.common.apply_diffusion = true;
    }
    assert_eq!(settings(&harness), expected, "even a sync partner outside the range keeps its own settings");
    assert_eq!(harness.state().session.history_labels().len(), history + 1);
    harness.state_mut().session.undo().unwrap();
    assert_eq!(settings(&harness), before);
}

#[test]
fn a_map_parameter_can_take_the_active_value_and_restore_defaults_only_in_the_range() {
    let mut harness = four_sets();
    select(&mut harness, 0, Modifiers::NONE);
    select(&mut harness, 2, Modifiers::SHIFT);
    click(&mut harness, Role::Button, "Ambient Occlusion");
    let before = settings(&harness);
    let mut expected = before.clone();

    click(&mut harness, Role::Label, "Secondary Rays value");
    harness.key_press(Key::Enter);
    harness.run_steps(3);

    for set in &mut expected[..3] {
        set.maps.ao.parameters.rays.rays = before[2].maps.ao.parameters.rays.rays;
    }
    assert_eq!(settings(&harness), expected);

    click(&mut harness, Role::Button, "Restore Defaults");
    for set in &mut expected[..3] {
        set.maps.ao.parameters = Default::default();
    }
    assert_eq!(settings(&harness), expected);
}

#[test]
fn enabling_relative_ray_distance_preserves_the_distances_that_fit() {
    let mut harness = four_sets();
    for (set, (distance, relative)) in
        harness.state_mut().session.doc.project.texture_sets.iter_mut().zip([(3.0, false), (0.25, false), (0.5, true), (2.0, false)])
    {
        set.bake.maps.ao.parameters.rays.max_distance = distance;
        set.bake.maps.ao.parameters.rays.relative_to_bounding_box = relative;
    }
    select(&mut harness, 0, Modifiers::NONE);
    select(&mut harness, 2, Modifiers::SHIFT);
    click(&mut harness, Role::Button, "Ambient Occlusion");
    let mut expected = settings(&harness);

    click(&mut harness, Role::CheckBox, "Relative to Bounding Box");

    for set in &mut expected[..3] {
        let rays = &mut set.maps.ao.parameters.rays;
        rays.relative_to_bounding_box = true;
        rays.max_distance = rays.max_distance.min(1.0);
    }
    assert_eq!(settings(&harness), expected);
}

#[test]
fn disabling_relative_curvature_radius_preserves_the_radii_that_fit() {
    let mut harness = four_sets();
    for (set, radius) in harness.state_mut().session.doc.project.texture_sets.iter_mut().zip([0.3, 5.0, 3.0, 2.0]) {
        set.bake.maps.curvature.parameters.mesh.sampling_radius = radius;
    }
    select(&mut harness, 0, Modifiers::NONE);
    select(&mut harness, 2, Modifiers::SHIFT);
    click(&mut harness, Role::Button, "Curvature");
    let mut expected = settings(&harness);

    click(&mut harness, Role::CheckBox, "Relative to Bounding Box");

    for set in &mut expected[..3] {
        let mesh = &mut set.maps.curvature.parameters.mesh;
        mesh.relative_to_bounding_box = false;
        mesh.sampling_radius = mesh.sampling_radius.min(1.0);
    }
    assert_eq!(settings(&harness), expected);
}
