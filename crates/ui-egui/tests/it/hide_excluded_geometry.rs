//! Hide/ignore excluded geometry: the top-bar button and Alt+H hide the mesh parts the selected
//! layer's geometry mask excludes, and the button waits for a project.

use egui::{Event, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::{Value, json};
use texturecraft_engine::{Session, execute};
use texturecraft_ui_egui::TextureCraftApp;

const LABEL: &str = "Hide/ignore excluded geometry";

fn harness(session: Session) -> Harness<'static, TextureCraftApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    h.run_steps(4);
    h
}

/// Two parts of one texture set, Near in front of Far, and a layer that shows on Far only
fn near_in_front_of_far() -> Session {
    let obj = "o Near\nv 0 0 0.5\nv 1 0 0.5\nv 0 1 0.5\nvt 0 0\nvt 0.5 0\nvt 0 0.5\nf 1/1 2/2 3/3\n\
               o Far\nv 0 0 -0.5\nv 1 0 -0.5\nv 0 1 -0.5\nvt 0.5 0.5\nvt 1 0.5\nvt 0.5 1\nf 4/4 5/5 6/6\n";
    let mut session = Session::from_mesh_bytes("parts.obj", obj.as_bytes(), 128, "parts").unwrap();
    let layer = execute(&mut session, "layer.add.paint", &Value::Null).unwrap()["layer"].clone();
    execute(&mut session, "layer.set", &json!({"layer": layer, "geometryMask": ["Far"]})).unwrap();
    session
}

#[test]
fn alt_h_and_the_top_bar_button_hide_the_part_the_mask_excludes() {
    let mut h = harness(near_in_front_of_far());
    assert!(h.state().session.hidden_parts().is_empty(), "off at start");

    h.event(Event::Key { key: Key::H, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::ALT });
    h.run_steps(2);
    assert_eq!(h.state().session.hidden_parts().into_iter().collect::<Vec<_>>(), vec![0], "Alt+H hides Near, so Far shows behind it");

    h.get_by_role_and_label(Role::Button, LABEL).click();
    h.run_steps(2);
    assert!(h.state().session.hidden_parts().is_empty(), "the button shows Near again");

    let closed = harness(Session::closed().unwrap());
    assert!(closed.get_by_role_and_label(Role::Button, LABEL).accesskit_node().is_disabled(), "no project, nothing to hide");
}
