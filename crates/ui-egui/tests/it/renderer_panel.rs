//! Rendering mode opens its own controls and can leave the entire picture unobstructed

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::{Session, geom::primitives};
use texturecraft_ui_egui::{TextureCraftApp, docking::Panel, menus, state::Mode};

fn enter_rendering() -> Harness<'static, TextureCraftApp> {
    let session = Session::new_project("Panel", primitives::plane(2.0, 1), "builtin:plane", None, 128).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.state_mut().ui.render.max_samples = 1;
    h.state_mut().ui.render.bounces = 1;
    h.run_steps(3);
    let ctx = h.ctx.clone();
    menus::invoke(h.state_mut(), &ctx, "ui.mode.render");
    h.run_steps(5);
    h
}

#[test]
fn the_mode_opens_renderer_settings_and_returning_to_paint_closes_them() {
    let mut h = enter_rendering();
    assert!(h.state().ui.dock.is_visible(Panel::Renderer));
    for label in ["Samples", "Bounces"] {
        h.get_by_role_and_label(Role::SpinButton, label);
    }
    h.get_by_role_and_label(Role::Button, "Save render...");
    h.get_by_label("Back to painting").click();
    h.run_steps(4);
    assert_eq!(h.state().ui.mode, Mode::Painting);
    assert!(!h.state().ui.dock.is_open(Panel::Renderer));
}

#[test]
fn returning_to_rendering_reopens_its_panel_in_the_right_layout() {
    let mut h = enter_rendering();
    let ctx = h.ctx.clone();
    menus::invoke(h.state_mut(), &ctx, "ui.view.renderer");
    h.run_steps(3);
    assert!(!h.state().ui.dock.is_open(Panel::Renderer));
    menus::invoke(h.state_mut(), &ctx, "ui.mode.paint");
    h.run_steps(3);
    assert!(!h.state().ui.dock.is_open(Panel::Renderer));
    menus::invoke(h.state_mut(), &ctx, "ui.mode.render");
    h.run_steps(3);
    assert!(h.state().ui.dock.is_visible(Panel::Renderer));
    h.get_by_label("Show render card");
}

#[test]
fn the_render_card_can_stay_hidden_while_the_panel_edits_the_tracer() {
    let mut h = enter_rendering();
    let settings = h.state().ui.render;
    h.get_by_label("Hide render card").focus();
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.query_by_label("RENDERING").is_none());
    assert_eq!(h.state().ui.render, settings);
    let ctx = h.ctx.clone();
    menus::invoke(h.state_mut(), &ctx, "ui.view.renderer");
    h.run_steps(3);
    assert!(!h.state().ui.dock.is_open(Panel::Renderer));
    assert!(h.query_by_role_and_label(Role::Button, "Save render...").is_none());
    assert!(h.query_by_label("RENDERING").is_none());
    menus::invoke(h.state_mut(), &ctx, "ui.view.renderer");
    h.run_steps(4);
    assert!(h.query_by_label("RENDERING").is_none());
    let denoise = h.get_by_role_and_label(Role::CheckBox, "Denoise");
    assert!(!denoise.accesskit_node().is_disabled());
    denoise.click();
    h.run_steps(3);
    assert_ne!(h.state().ui.render.denoise, settings.denoise);
    h.get_by_label("Show render card").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Group, "RENDERING");
}
