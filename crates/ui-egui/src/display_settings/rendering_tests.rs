use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::{Session, ViewMode, core::BakedMap, geom::primitives};

use crate::{TextureCraftApp, state::Mode};

fn panel(panel: Option<crate::docking::Panel>) -> Harness<'static, TextureCraftApp> {
    let session = Session::new_project("Size", primitives::plane(2.0, 1), "builtin:plane", None, 128).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 2000.0))
        .with_step_dt(0.1)
        .with_context_setup(crate::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    let app = harness.state_mut();
    app.ui.prefs.language = "en".into();
    app.ui.render.max_samples = 1;
    app.ui.mode = Mode::Rendering;
    harness.run_steps(4);
    if let Some(panel) = panel {
        crate::docking::open_panel(harness.state_mut(), panel);
        harness.run_steps(6);
    }
    harness
}

fn drag_right(h: &mut Harness<'_, TextureCraftApp>, label: &str) {
    let field = h.get_by_role_and_label(Role::Slider, label);
    if field.accesskit_node().is_disabled() {
        let pos = field.rect().lerp_inside(egui::vec2(0.75, 0.5));
        h.event(egui::Event::PointerMoved(pos));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(2);
        }
    } else {
        field.focus();
        h.run_steps(2);
        h.key_press(egui::Key::End);
        h.run_steps(3);
    }
}

#[test]
fn rendering_leaves_the_paint_view_untouched_and_explains_inactive_controls() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut h = panel(Some(crate::docking::Panel::Display));
    for (role, label) in [
        (Role::ComboBox, "View mode"),
        (Role::CheckBox, "Cast shadows"),
        (Role::ComboBox, "Computation mode"),
        (Role::SpinButton, "Shadows opacity"),
        (Role::CheckBox, "Show mesh wireframe"),
        (Role::CheckBox, "Temporal anti-aliasing (refines the 3D view while it is still)"),
        (Role::CheckBox, "Display solo view without lighting (unlit)"),
    ] {
        let control = h.get_by_role_and_label(role, label);
        assert!(control.accesskit_node().is_disabled(), "{label}");
        let at = control.rect().center();
        h.hover_at(at);
        h.run_steps(10);
        assert!(h.query_by_label("The path tracer does not use this viewport setting").is_some(), "{label}");
    }
    // A stacked SliderField puts its disabled reason on the number field, its first tab stop.
    let blur = h.get_by_role_and_label(Role::SpinButton, "Environment Blur");
    assert!(blur.accesskit_node().is_disabled());
    let at = blur.rect().center();
    h.hover_at(at);
    h.run_steps(10);
    assert!(h.query_by_label("The path tracer does not use this viewport setting").is_some());
    let before = h.state().session.doc.project.display.clone();
    for label in ["Environment Blur", "Shadows opacity", "Wireframe opacity"] {
        assert!(h.get_by_role_and_label(Role::Slider, label).accesskit_node().is_disabled(), "{label}");
        drag_right(&mut h, label);
    }
    assert_eq!(h.state().session.doc.project.display, before);
    assert_eq!(h.state().ui.wireframe_opacity, 40.0);
    h.state_mut().ui.mode = Mode::Painting;
    h.run_steps(3);
    crate::docking::open_panel(h.state_mut(), crate::docking::Panel::Display);
    h.run_steps(5);
    drag_right(&mut h, "Environment Blur");
    assert_eq!(h.state().session.doc.project.display.env_blur, 1.0);
}

#[test]
fn rendering_lights_remain_editable_after_showing_a_mesh_map() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut h = panel(Some(crate::docking::Panel::Display));
    let map = ViewMode::MeshMap(BakedMap::AmbientOcclusion);
    h.state_mut().session.view = map;
    h.run_steps(3);
    let picker = h.get_by_role_and_label(Role::ComboBox, "Environment Map");
    assert_eq!(picker.value().as_deref(), Some("Studio Soft"));
    assert!(!picker.accesskit_node().is_disabled());
    drag_right(&mut h, "Environment Exposure (EV)");
    drag_right(&mut h, "Environment Rotation");
    let display = &h.state().session.doc.project.display;
    assert_eq!((display.env_exposure, display.env_rotation), (10.0, 360.0));
    assert_eq!(h.state().session.view, map);
}

#[test]
fn rendering_size_uses_the_current_model_in_world_units() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut h = panel(Some(crate::docking::Panel::Renderer));
    h.get_by_label("Model size (world units)");
    h.get_by_label("Width (X) 2.000");
    h.get_by_label("Height (Y) 0.000");
    h.get_by_label("Depth (Z) 2.000");
    let mut mesh = primitives::plane(2.0, 1);
    for p in &mut mesh.positions {
        p.x = p.x * 2.0 + 5.0;
        p.y = p.z * 1.5;
    }
    h.state_mut().session.mesh = std::sync::Arc::new(mesh);
    h.run_steps(2);
    h.get_by_label("Width (X) 4.000");
    h.get_by_label("Height (Y) 3.000");
    h.get_by_label("Depth (Z) 2.000");

    for width in [0.0014, 0.01234, 0.09987, 0.0004567] {
        h.state_mut().session.mesh = std::sync::Arc::new(primitives::plane(width, 1));
        h.run_steps(2);
        let row = h.get_by_label_contains("Width (X)");
        let label = row.accesskit_node().label().or_else(|| row.accesskit_node().value()).unwrap();
        let shown = label.strip_prefix("Width (X) ").unwrap().parse::<f32>().unwrap();
        assert!((shown - width).abs() < width * 0.001, "{label} for {width}");
    }
}

#[test]
fn rendering_has_no_active_view_picker_behind_the_render() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut h = panel(None);
    assert!(h.query_by_role_and_label(Role::ComboBox, "View mode").is_none());
    h.state_mut().ui.mode = Mode::Painting;
    h.run_steps(3);
    // Each visible painting view has its own header. All of them must be usable again.
    let pickers = h.get_all_by_role_and_label(Role::ComboBox, "View mode");
    for picker in pickers {
        assert!(!picker.accesskit_node().is_disabled());
    }
}
