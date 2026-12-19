//! Window ▸ Reset panel layout puts back only the panels; Reset UI asks before it resets the view too.

use craft::ui::dialog::StandardPrompt;
use craft::ui::shell::chrome_state;
use egui::{Key, Role, ViewportId};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::Panel;
use texturecraft_ui_egui::state::{Mode, ViewLayout};

/// A 2D view zoom no reset gives
const CHANGED_ZOOM: f64 = 2.5;

/// An app with the Assets panel closed, a changed view split, zoom, wireframe and mode.
fn changed_app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);

    let ui = &mut h.state_mut().ui;
    ui.dock.close(Panel::Assets);
    ui.layout = ViewLayout::Only3D;
    ui.uv_view.zoom = CHANGED_ZOOM;
    ui.mesh_wireframe = true;
    ui.mode = Mode::Rendering;
    h.run_steps(2);
    h
}

/// An app on a fresh interface, as many frames in as [`changed_app`] and a reset leave theirs: the 2D pass keeps the
/// view it shows, so a fresh interface's 2D view is the fitted one the pane drew.
fn fresh_app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.run_steps(4);
    h
}

fn invoke(h: &mut Harness<'_, TextureCraftApp>, id: &str) {
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, id);
    h.run_steps(2);
}

/// The result of a control request.
fn call(h: &mut Harness<'_, TextureCraftApp>, method: &str, params: &Value) -> Value {
    let ctx = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, method, params);
    h.run_steps(2);
    assert_eq!(reply["ok"], true, "{method}: {reply}");
    reply["result"].clone()
}

/// The control protocol's ids of the open dialogs, the top one last.
fn dialog_ids(h: &mut Harness<'_, TextureCraftApp>) -> Vec<Value> {
    let inspected = call(h, "ui.inspect", &json!({}));
    inspected["dialogs"].as_array().unwrap().iter().map(|dialog| dialog["id"].clone()).collect()
}

fn prompt_open(h: &Harness<'_, TextureCraftApp>) -> bool {
    h.state().framework_dialogs.is_open::<StandardPrompt>()
}

fn view_kept(h: &Harness<'_, TextureCraftApp>) -> bool {
    let ui = &h.state().ui;
    ui.layout == ViewLayout::Only3D && ui.uv_view.zoom == CHANGED_ZOOM && ui.mesh_wireframe && ui.mode == Mode::Rendering
}

fn everything_reset(h: &Harness<'_, TextureCraftApp>) {
    let ui = &h.state().ui;
    assert!(ui.dock.is_open(Panel::Assets));
    assert_eq!((ui.layout, ui.mesh_wireframe, ui.mode), (ViewLayout::Split, false, Mode::Painting));
    assert_ne!(ui.uv_view.zoom, CHANGED_ZOOM);
    assert_eq!(ui.uv_view, fresh_app().state().ui.uv_view, "the 2D view is the one a fresh interface shows");
    assert_eq!(ui.prefs.language, texturecraft_ui_egui::i18n::SYSTEM_LANGUAGE);
}

#[test]
fn reset_panel_layout_restores_the_panels_and_keeps_the_view() {
    let mut h = changed_app();
    assert!(!h.state().ui.dock.is_open(Panel::Assets));
    invoke(&mut h, "ui.resetPanelLayout");
    assert!(h.state().ui.dock.is_open(Panel::Assets), "the closed panel is back");
    assert!(view_kept(&h), "view split, zoom, wireframe and mode stay");
    assert!(!prompt_open(&h), "no question for the panel reset");
}

#[test]
fn reset_ui_ok_resets_everything_as_before() {
    let mut h = changed_app();

    invoke(&mut h, "ui.resetUi");
    h.get_by_role_and_label(Role::Button, "Reset").click();
    h.run_steps(2);

    assert!(!prompt_open(&h));
    everything_reset(&h);
}

#[test]
fn the_menu_invoke_command_asks_first_like_a_click() {
    let mut h = changed_app();
    let ctx = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.menu.invoke", &serde_json::json!({"id": "ui.resetUi"}));
    h.run_steps(2);
    assert!(reply.get("error").is_none(), "{reply}");
    assert!(prompt_open(&h), "the question is open");
    assert!(!h.state().ui.dock.is_open(Panel::Assets), "nothing is reset before the answer");
    assert!(view_kept(&h));
}

#[test]
fn the_ui_reset_control_command_resets_without_asking() {
    let mut h = changed_app();
    let ctx = h.ctx.clone();

    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, "ui.reset", &serde_json::Value::Null);
    h.run_steps(2);

    assert!(reply.get("error").is_none(), "{reply}");
    assert!(!prompt_open(&h), "no question for a script");
    everything_reset(&h);
}

#[test]
fn escape_cancels_the_question_even_when_a_shortcut_binds_it() {
    let mut h = changed_app();
    h.state_mut().ui.keymap.insert("window.toggle_panels".into(), "Escape".into());
    h.run_steps(2);
    invoke(&mut h, "ui.resetUi");
    assert!(prompt_open(&h));
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(!prompt_open(&h), "Escape closed the question");
    let chrome = chrome_state(&h.ctx, ViewportId::ROOT);
    assert!(!chrome.chrome_hidden && !chrome.panels_hidden, "and did not run the command bound to it");
    assert!(view_kept(&h) && !h.state().ui.dock.is_open(Panel::Assets));
}

#[test]
fn reset_ui_asks_while_another_question_is_open() {
    let mut h = changed_app();
    h.state_mut().framework_dialogs.open(StandardPrompt::custom("Another question".to_owned()).instance("other"));
    h.run_steps(2);
    let other = dialog_ids(&mut h);
    assert_eq!(other.len(), 1);

    // Asking twice opens one question
    call(&mut h, "ui.menu.invoke", &json!({"id": "ui.resetUi"}));
    call(&mut h, "ui.menu.invoke", &json!({"id": "ui.resetUi"}));
    let both = dialog_ids(&mut h);
    assert_eq!(both.len(), 2, "Reset UI asks beside the other question");
    assert!(view_kept(&h), "nothing is reset before the answer");

    let question = both.into_iter().find(|id| !other.contains(id)).unwrap();
    call(&mut h, "ui.dialog.confirm", &json!({"dialog": question}));
    everything_reset(&h);
    assert_eq!(dialog_ids(&mut h), other, "the other question stays open");
}

/// Opens the Window menu and moves the keyboard to its Reset UI row.
fn focus_reset_ui_row(h: &mut Harness<'_, TextureCraftApp>) {
    const MOST_ROWS: usize = 60;

    h.get_by_role_and_label(Role::MenuItem, "Window").click();
    h.run_steps(3);
    for _ in 0..MOST_ROWS {
        if h.get_by_label_contains("Reset UI").accesskit_node().is_focused() {
            return;
        }
        h.key_press(Key::ArrowDown);
        h.run_steps(1);
    }
    panic!("the keyboard never reached Reset UI");
}

#[test]
fn the_enter_that_picks_reset_ui_does_not_answer_it() {
    let mut h = changed_app();
    focus_reset_ui_row(&mut h);

    let enter = |pressed, repeat| egui::Event::Key { key: Key::Enter, physical_key: None, pressed, repeat, modifiers: egui::Modifiers::NONE };
    h.event(enter(true, false));
    h.run_steps(1);
    for _ in 0..10 {
        h.event(enter(true, true));
        h.run_steps(1);
    }
    h.event(enter(false, false));
    h.run_steps(2);

    assert!(prompt_open(&h), "the question waits for its own answer");
    assert!(view_kept(&h));
}

#[test]
fn a_double_click_on_reset_ui_does_not_answer_it() {
    let mut h = changed_app();
    h.get_by_role_and_label(Role::MenuItem, "Window").click();
    h.run_steps(3);
    let at = h.get_by_label_contains("Reset UI").rect().center();

    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(egui::Event::PointerMoved(at));
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(1);
        }
    }
    h.run_steps(2);

    assert!(prompt_open(&h), "the question waits for its own answer");
    assert!(view_kept(&h));
}
