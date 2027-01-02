//! The Log panel as in the reference: "[Source] message" lines, multi-selection, and the
//! right-click menu with Copy, Clear (GENERAL) and Clear all / Clear selected (ASSETS)

use egui::accesskit::Role;
use egui::{Event, Modifiers, OutputCommand};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::Panel;

fn app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    {
        let log = &mut h.state_mut().session.log;
        log.clear();
        log.info("Exporter", "first");
        log.warn("Exporter", "second");
        log.error("Python", "third");
        log.error("Library agent", "asset one");
        log.warn("Library agent", "asset two");
    }
    h.run_steps(5);
    crate::show_rail_panel(&mut h, "ui.view.log", Panel::Log);
    h
}

fn line<'h>(h: &'h Harness<'_, TextureCraftApp>, text: &'h str) -> egui_kittest::Node<'h> {
    crate::log_rows(h, text).into_iter().min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap_or_else(|| panic!("{text}"))
}

fn key_click(h: &mut Harness<'_, TextureCraftApp>, text: &str, modifiers: Modifiers) {
    let at = line(h, text).rect().center();
    h.hover_at(at);
    h.step();
    h.event_modifiers(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers }, modifiers);
    h.step();
    h.event_modifiers(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers }, modifiers);
    h.run_steps(3);
}

fn open_log_menu_below_tabs(h: &mut Harness<'_, TextureCraftApp>) {
    let tab = h.get_by_label("ASSETS").rect();
    let empty = egui::pos2(tab.left() + 40.0, tab.bottom() + 150.0);
    h.hover_at(empty);
    h.step();
    h.event(Event::PointerButton { pos: empty, button: egui::PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: empty, button: egui::PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
}

#[test]
fn lines_read_source_and_message_without_a_time_stamp() {
    let h = app();
    assert!(!crate::log_rows(&h, "[Exporter] first").is_empty());
    assert!(!crate::log_rows(&h, "[Python] third").is_empty());
    assert!(crate::log_rows(&h, "[Library agent] asset one").is_empty(), "asset lines wait under ASSETS");
}

#[test]
fn log_channels_share_the_width_above_the_framed_entries() {
    fn has_log_frame(shape: &egui::Shape, tabs: egui::Rect, entry: egui::Pos2) -> bool {
        match shape {
            egui::Shape::Rect(frame) => {
                frame.stroke.color == egui::Color32::from_rgb(0x3a, 0x41, 0x4e)
                    && (frame.stroke.width - 1.0).abs() < 0.1
                    && (frame.rect.left() - tabs.left()).abs() <= 2.0
                    && (frame.rect.right() - tabs.right()).abs() <= 2.0
                    && frame.rect.top() >= tabs.bottom() - 2.0
                    && frame.rect.contains(entry)
            }
            egui::Shape::Vec(shapes) => shapes.iter().any(|shape| has_log_frame(shape, tabs, entry)),
            egui::Shape::PaintChunk(shapes) => shapes.iter().any(|clipped| has_log_frame(&clipped.shape, tabs, entry)),
            _ => false,
        }
    }

    let mut h = app();
    h.state_mut().ui.prefs.brightness = texturecraft_ui_egui::theme::Brightness::MediumDark;
    h.run_steps(3);
    let general = h.get_by_role_and_label(egui::Role::RadioButton, "GENERAL").rect();
    let assets = h.get_by_role_and_label(egui::Role::RadioButton, "ASSETS").rect();
    assert!(general.left() >= 0.0 && assets.right() <= h.ctx.content_rect().right());
    assert!((general.width() - assets.width()).abs() < 1.0, "{general:?} {assets:?}");
    assert!(general.right() <= assets.left());
    let tabs = general.union(assets);
    let entry = line(&h, "[Exporter] first").rect().center();
    assert!(
        h.output().shapes.iter().any(|clipped| clipped.clip_rect.contains(entry) && has_log_frame(&clipped.shape, tabs, entry)),
        "the Log field border spans the same width as the tabs and surrounds its entries"
    );
}

#[test]
fn empty_assets_keeps_the_warning_filter_and_the_blank_space_menu() {
    fn has_warning_divider(shape: &egui::Shape, button: egui::Rect, tab: egui::Rect) -> bool {
        match shape {
            egui::Shape::LineSegment { points: [start, end], stroke } => {
                (start.y - end.y).abs() < 0.5
                    && (button.bottom() - 1.0..=button.bottom() + button.height()).contains(&start.y)
                    && start.x <= button.center().x
                    && end.x >= tab.center().x
                    && stroke.width > 0.0
                    && stroke.color != egui::Color32::TRANSPARENT
            }
            egui::Shape::Vec(shapes) => shapes.iter().any(|shape| has_warning_divider(shape, button, tab)),
            egui::Shape::PaintChunk(shapes) => shapes.iter().any(|clipped| has_warning_divider(&clipped.shape, button, tab)),
            _ => false,
        }
    }

    let mut h = app();
    h.state_mut().session.log.retain(|entry| !entry.is_asset());
    h.get_by_role_and_label(egui::Role::RadioButton, "ASSETS").click();
    h.run_steps(3);

    let warnings = h.get_by_role_and_label(Role::Button, "Warnings");
    assert!(warnings.accesskit_node().is_disabled(), "the warning filter remains visible and unavailable");
    let assets = h.get_by_role_and_label(Role::RadioButton, "ASSETS").rect();
    assert!(
        h.output().shapes.iter().any(|clipped| has_warning_divider(&clipped.shape, warnings.rect(), assets)),
        "a rule separates the warning filter from the empty Assets list"
    );
    for label in ["No asset log messages", "No events.", "No general log messages"] {
        assert!(h.query_by_label(label).is_none(), "empty Assets should not show {label:?}");
    }

    open_log_menu_below_tabs(&mut h);
    for label in ["Copy", "Clear all", "Clear selected"] {
        assert!(h.query_by_role_and_label(Role::MenuItem, label).is_some(), "the blank Assets area keeps {label}");
    }
}

#[test]
fn long_log_lines_have_a_horizontal_scrollbar_and_keep_the_full_accessible_text() {
    let mut h = app();
    let message = "long ".repeat(300);
    h.state_mut().session.log.clear();
    h.state_mut().session.log.info("Exporter", message.as_str());
    h.run_steps(4);

    assert!(h.query_by_role_and_label(egui::Role::ScrollBar, "Log horizontal scrollbar").is_some());
    assert!(h.query_all_by_label_contains(&message).next().is_some(), "the full row remains available to assistive technology");
}

#[test]
fn log_copy_takes_precedence_over_a_rebound_shortcut() {
    let mut h = app();
    h.state_mut().run("layer.add.fill", serde_json::json!({})).unwrap();
    h.state_mut().ui.keymap.insert("layer.copy".into(), "".into());
    h.state_mut().ui.keymap.insert("layer.duplicate".into(), "Ctrl+C".into());
    let layer_count = h.state().session.doc.project.layers.len();
    key_click(&mut h, "[Exporter] first", Modifiers::NONE);

    h.event(Event::Copy);
    h.step();

    assert!(h.output().platform_output.commands.contains(&OutputCommand::CopyText("[Exporter] first".into())));
    assert_eq!(h.state().session.doc.project.layers.len(), layer_count, "copying a log line cannot duplicate a layer");
}

#[test]
fn a_new_project_starts_with_no_line_selected() {
    let mut h = app();
    key_click(&mut h, "[Exporter] first", Modifiers::NONE);
    assert_eq!(h.state().ui.log_selection.items.len(), 1);
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "command.run", &serde_json::json!({"id": "project.new", "params": {}}));
    h.run_steps(3);
    assert!(h.state().ui.log_selection.items.is_empty());
}

#[test]
fn mesh_reimport_clears_log_selection_within_the_same_project() {
    let dir = super::temp_dir::TempDir::new("log-mesh-reimport");
    let path = dir.join("quad.obj");
    std::fs::write(&path, "v 0 0 0\nv 1 0 0\nv 1 1 0\nf 1 2 3\n").unwrap();
    let mut h = app();
    h.state_mut().run("file.new", serde_json::json!({"mesh": path, "resolution": 128})).unwrap();
    h.state_mut().session.log.info("Exporter", "before reimport");
    h.run_steps(3);
    key_click(&mut h, "[Exporter] before reimport", Modifiers::NONE);
    assert_eq!(h.state().ui.log_selection.items.len(), 1);
    let project = h.state().session.project_id;

    h.state_mut().run("file.reimportMesh", serde_json::json!({"path": path})).unwrap();
    h.run_steps(3);

    assert_eq!(h.state().session.project_id, project);
    assert!(h.state().ui.log_selection.items.is_empty());
}

#[test]
fn renderer_settings_stays_open_when_opened_in_rendering_mode() {
    let mut h = app();
    h.state_mut().ui.mode = texturecraft_ui_egui::state::Mode::Rendering;
    h.run_steps(3);
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, "ui.view.renderer");
    h.run_steps(5);
    assert!(h.state().ui.dock.is_open(Panel::Renderer));
    // The Tracer field: a group named for its label
    assert!(h.query_by_role_and_label(Role::Group, "Tracer").is_some());
}

#[test]
fn the_general_menu_has_copy_and_clear_on_a_line_and_on_empty_space() {
    let mut h = app();
    let at = line(&h, "[Exporter] second").rect().center();
    h.hover_at(at);
    h.step();
    line(&h, "[Exporter] second").click_secondary();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::MenuItem, "Copy").is_some());
    assert!(h.query_by_role_and_label(Role::MenuItem, "Clear").is_some());
    assert!(h.query_by_role_and_label(Role::MenuItem, "Clear all").is_none());
    assert_eq!(h.state().ui.log_selection.items.len(), 1, "a right-click selects the line under it");

    h.get_by_role_and_label(Role::MenuItem, "Clear").click();
    h.run_steps(3);
    let log = &h.state().session.log;
    assert_eq!(log.len(), 2, "Clear drops the GENERAL lines and keeps the asset lines: {log:?}");
    assert!(log.iter().all(|entry| entry.is_asset()));

    // The empty space under the lines opens the same menu
    open_log_menu_below_tabs(&mut h);
    assert!(
        h.query_by_role_and_label(Role::MenuItem, "Copy").is_some() && h.query_by_role_and_label(Role::MenuItem, "Clear").is_some(),
        "the empty space has the line menu"
    );
}

#[test]
fn the_assets_menu_clears_all_or_only_the_selected_lines() {
    let mut h = app();
    h.get_by_label("ASSETS").click();
    h.run_steps(3);
    key_click(&mut h, "[Library agent] asset one", Modifiers::NONE);
    line(&h, "[Library agent] asset one").click_secondary();
    h.run_steps(3);
    assert!(h.query_by_label("Clear all").is_some());
    h.get_by_label("Clear selected").click();
    h.run_steps(3);
    let remaining: Vec<String> = h.state().session.log.iter().filter(|entry| entry.is_asset()).map(|entry| entry.message.clone()).collect();
    assert_eq!(remaining, vec!["asset two".to_string()]);

    line(&h, "[Library agent] asset two").click_secondary();
    h.run_steps(3);
    h.get_by_label("Clear all").click();
    h.run_steps(3);
    assert!(h.state().session.log.iter().all(|entry| !entry.is_asset()));
    assert_eq!(h.state().session.log.len(), 3, "the GENERAL lines stay");
}
