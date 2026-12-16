use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::{Session, ViewMode, core::BakedMap, geom::primitives};

use crate::{TextureCraftApp, state::Mode};

fn panel(check_names: bool, show: fn(&mut TextureCraftApp, &mut egui::Ui)) -> Harness<'static, TextureCraftApp> {
    let session = Session::new_project("Size", primitives::plane(2.0, 1), "builtin:plane", None, 128).unwrap();
    let mut app = Harness::builder().with_context_setup(crate::framework::install_headless).build_eframe(|cc| TextureCraftApp::new(cc, session)).into_state();
    app.ui.prefs.language = "en".into();
    app.ui.mode = Mode::Rendering;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(460.0, 2000.0))
        // Display Settings and the viewport toolbar have existing unnamed numeric fields
        // Check the affected controls explicitly there and all names in Renderer Settings
        .with_accessibility_check(check_names)
        .with_step_dt(0.1)
        .with_context_setup(|ctx| {
            crate::framework::install_headless(ctx);
            crate::theme::install(ctx);
        })
        .build_ui_state(move |ui, app| show(app, ui), app);
    harness.run_steps(4);
    harness
}

fn drag_right(h: &mut Harness<'_, TextureCraftApp>, label: &str) {
    let caption = h.get_by_label(label).rect();
    let y = caption.bottom() + 10.0;
    h.drag_at(egui::pos2(caption.left() + 10.0, y));
    h.run_steps(2);
    h.hover_at(egui::pos2(caption.left() + 800.0, y));
    h.run_steps(2);
    h.drop_at(egui::pos2(caption.left() + 800.0, y));
    h.run_steps(2);
}

#[test]
fn rendering_leaves_the_paint_view_untouched_and_explains_inactive_controls() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut h = panel(false, super::body);
    for (role, label) in [
        (Role::ComboBox, "View mode"),
        (Role::CheckBox, "Cast shadows"),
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
    let blur = h.get_by_label("Environment Blur").rect().center();
    h.hover_at(blur);
    h.run_steps(10);
    assert!(h.query_by_label("The path tracer does not use this viewport setting").is_some());
    let before = h.state().session.doc.project.display.clone();
    drag_right(&mut h, "Environment Blur");
    drag_right(&mut h, "Wireframe opacity");
    assert_eq!(h.state().session.doc.project.display, before);
    assert_eq!(h.state().ui.wireframe_opacity, 40.0);
    h.state_mut().ui.mode = Mode::Painting;
    h.run_steps(3);
    assert!(!h.get_by_role_and_label(Role::ComboBox, "View mode").accesskit_node().is_disabled());
    drag_right(&mut h, "Environment Blur");
    assert_eq!(h.state().session.doc.project.display.env_blur, 1.0);
}

#[test]
fn rendering_lights_remain_editable_after_showing_a_mesh_map() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut h = panel(false, super::body);
    let map = ViewMode::MeshMap(BakedMap::AmbientOcclusion);
    h.state_mut().session.view = map;
    h.run_steps(3);
    assert!(!h.get_by_role_and_label(Role::Button, "Studio Soft").accesskit_node().is_disabled());
    drag_right(&mut h, "Environment Exposure (EV)");
    drag_right(&mut h, "Environment Rotation");
    let display = &h.state().session.doc.project.display;
    assert_eq!((display.env_exposure, display.env_rotation), (10.0, 360.0));
    assert_eq!(h.state().session.view, map);
}

#[test]
fn rendering_size_uses_the_current_model_in_world_units() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut h = panel(true, crate::render_mode::settings_body);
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
        let label = row.accesskit_node().value().unwrap();
        let shown = label.strip_prefix("Width (X) ").unwrap().parse::<f32>().unwrap();
        assert!((shown - width).abs() < width * 0.001, "{label} for {width}");
    }
}

#[test]
fn rendering_has_no_active_view_picker_behind_the_render() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut h = panel(false, |app, ui| {
        ui.set_max_height(300.0);
        app.ui.render.max_samples = 1;
        app.ui.layout = crate::state::ViewLayout::Only3D;
        crate::viewport::central(app, ui);
    });
    assert!(h.query_by_role_and_label(Role::ComboBox, "View mode").is_none());
    h.state_mut().ui.mode = Mode::Painting;
    h.run_steps(3);
    assert!(!h.get_by_role_and_label(Role::ComboBox, "View mode").accesskit_node().is_disabled());
}
