//! Renaming a layer in the stack: a double click on its name opens the editor, Enter commits one
//! undoable rename, and the shortcuts (Undo) work again afterwards.

use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use texturecraft_ui_egui::TextureCraftApp;

fn harness() -> (Harness<'static, TextureCraftApp>, u64) {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.run_steps(4);
    let layer = h.state().session.selected_layer().unwrap().0;
    (h, layer)
}

fn name(h: &Harness<'_, TextureCraftApp>, layer: u64) -> String {
    h.state().session.doc.project.layers.values().find(|l| l.id.0 == layer).unwrap().name.clone()
}

/// Whether the rename editor shows `text`: a text input holding it.
fn editor_open(h: &Harness<'_, TextureCraftApp>, text: &str) -> bool {
    h.query_all_by(|n| n.role() == Role::TextInput && n.value().as_deref() == Some(text)).next().is_some()
}

/// Open the editor on `layer` by a double click on its name, select its text and type `text`.
fn start(h: &mut Harness<'_, TextureCraftApp>, layer: u64, text: &str) {
    let current = name(h, layer);
    // A double click on the name starts the list's in-place rename; the row's centre can fall on a thumbnail, whose
    // double click opens what it shows instead
    let row = super::layer_row(h, &current).rect();
    let at = h
        .query_all_by(|n| n.role() == Role::Cell && n.label().as_deref() == Some(current.as_str()))
        .map(|n| n.rect())
        .filter(|cell| row.contains(cell.center()))
        // The thumbnail's cell carries the row's name too; the name column is the wider
        .max_by(|a, b| a.width().total_cmp(&b.width()))
        .expect("the row shows its name in the name column")
        .center();
    let (x, y) = (f64::from(at.x), f64::from(at.y));
    let contains = |b: egui::accesskit::Rect| b.x0 <= x && x <= b.x1 && b.y0 <= y && y <= b.y1;
    let under: Vec<_> =
        h.query_all_by(|n| n.accesskit_node().bounding_box().is_some_and(&contains)).map(|n| (n.accesskit_node().role(), n.accesskit_node().label())).collect();
    eprintln!("DIAG {}: under the click {under:?} row {row:?}", std::thread::current().name().unwrap_or_default().rsplit("::").next().unwrap_or_default());
    // Each press in its own frame, as a pointer's double click arrives
    for _ in 0..2 {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(2);
    let test = std::thread::current().name().unwrap_or_default().rsplit("::").next().unwrap_or_default().to_owned();
    let inputs: Vec<_> =
        h.query_all_by(|n| n.role() == Role::TextInput).map(|n| (n.accesskit_node().value(), n.accesskit_node().is_focused(), n.rect())).collect();
    let focused: Vec<_> = h.query_all_by(|n| n.is_focused()).map(|n| (n.accesskit_node().role(), n.accesskit_node().label())).collect();
    eprintln!(
        "DIAG {test}: clicked {at:?} selected {:?} history {:?} inputs {inputs:?} focused {focused:?}",
        h.state().session.selected_layer(),
        h.state().session.history_labels().last()
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(egui::Event::Text(text.into()));
    h.run_steps(3);
    let inputs: Vec<_> = h.query_all_by(|n| n.role() == Role::TextInput).map(|n| (n.accesskit_node().value(), n.accesskit_node().is_focused())).collect();
    eprintln!("DIAG {test}: typed inputs {inputs:?}");
}

#[test]
fn enter_renames_and_undo_works_afterwards() {
    let (mut h, layer) = harness();
    let before = name(&h, layer);
    start(&mut h, layer, "Rust streaks");
    assert!(editor_open(&h, "Rust streaks"), "the row menu opened the editor");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(!editor_open(&h, "Rust streaks"), "Enter closes the editor");
    assert_eq!(name(&h, layer), "Rust streaks");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert_eq!(name(&h, layer), before, "Ctrl+Z undoes the rename");
}

/// Escape closes the editor and keeps the layer's name, with no undo step
#[test]
fn escape_cancels() {
    let (mut h, layer) = harness();
    let before = name(&h, layer);
    let modified = h.state().session.modified;
    start(&mut h, layer, "Never applied");
    assert!(editor_open(&h, "Never applied"), "the double click opened the editor");
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(!editor_open(&h, "Never applied"), "Escape closes the editor");
    assert_eq!(name(&h, layer), before, "and keeps the name");
    assert_eq!(h.state().session.modified, modified, "the cancelled rename is no edit");
}

/// A click elsewhere in the layer stack ends the editor and keeps the typed name
#[test]
fn a_click_elsewhere_renames() {
    let (mut h, layer) = harness();
    start(&mut h, layer, "Clicked away");
    assert!(editor_open(&h, "Clicked away"), "the double click opened the editor");
    let edit = h.get_by(|n| n.role() == Role::TextInput && n.value().as_deref() == Some("Clicked away")).rect();
    // Below the editor's row, in the layer stack
    let away = egui::pos2(edit.center().x, edit.bottom() + 120.0);
    h.drag_at(away);
    h.drop_at(away);
    h.run_steps(3);
    assert!(!editor_open(&h, "Clicked away"), "a click elsewhere closes the editor");
    assert_eq!(name(&h, layer), "Clicked away", "and renames the layer");
}
