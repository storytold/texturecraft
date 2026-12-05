//! Hide/ignore excluded geometry: the top-bar button and Alt+H hide the mesh parts the selected
//! layer's geometry mask excludes, and the button waits for a project.

use egui::{Event, Key, Modifiers, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::{Value, json};
use texturecraft_engine::core::Channel;
use texturecraft_engine::{Session, ViewMode, execute};
use texturecraft_ui_egui::TextureCraftApp;

const LABEL: &str = "Hide/ignore excluded geometry";

fn harness(session: Session, render: bool) -> Harness<'static, TextureCraftApp> {
    let builder = Harness::builder().with_size(egui::vec2(1600.0, 960.0));
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.with_context_setup(texturecraft_ui_egui::framework::install_headless).build_eframe(|cc| TextureCraftApp::new(cc, session));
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
    let mut h = harness(near_in_front_of_far(), false);
    assert!(h.state().session.hidden_parts().is_empty(), "off at start");

    h.event(Event::Key { key: Key::H, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::ALT });
    h.run_steps(2);
    assert_eq!(h.state().session.hidden_parts().into_iter().collect::<Vec<_>>(), vec![0], "Alt+H hides Near, so Far shows behind it");

    h.get_by_role_and_label(Role::Button, LABEL).click();
    h.run_steps(2);
    assert!(h.state().session.hidden_parts().is_empty(), "the button shows Near again");

    let closed = harness(Session::closed().unwrap(), false);
    assert!(closed.get_by_role_and_label(Role::Button, LABEL).accesskit_node().is_disabled(), "no project, nothing to hide");
}

#[test]
#[ignore = "requires a GPU adapter"]
fn alt_h_reveals_far_in_the_rendered_viewport_and_the_button_restores_near() {
    let mut session = near_in_front_of_far();
    for (part, color) in [("Near", [1.0, 0.0, 0.0]), ("Far", [0.0, 1.0, 0.0])] {
        let layer = execute(&mut session, "layer.add.fill", &json!({"color": color})).unwrap()["layer"].clone();
        execute(&mut session, "layer.set", &json!({"layer": layer, "geometryMask": [part]})).unwrap();
    }
    (session.camera.yaw, session.camera.pitch, session.camera.ortho) = (0.0, 0.0, true);
    let (low, high) = session.mesh.bounds();
    session.camera.frame(low, high);
    session.view = ViewMode::Channel(Channel::BaseColor);
    session.update();

    let mut h = harness(session, true);
    eprintln!("Rendering adapter: {}", h.state().gpu.as_ref().unwrap().adapter);
    let colors = |h: &mut Harness<'_, TextureCraftApp>, stage: &str, ready: &dyn Fn(usize, usize) -> bool| {
        // A rendered frame advances GPU work. UI steps alone do not submit the mesh and
        // wait for its compositor pipelines.
        let start = std::time::Instant::now();
        loop {
            h.step();
            h.render().unwrap();
            let (_, _, png) = texturecraft_ui_egui::control::screenshot(h.state(), texturecraft_ui_egui::viewport::VIEW_3D).unwrap();
            let image = image::load_from_memory(&png).unwrap().to_rgb8();
            let red = image.pixels().filter(|pixel| pixel[0] > pixel[1].saturating_add(32) && pixel[0] > pixel[2].saturating_add(32)).count();
            let green = image.pixels().filter(|pixel| pixel[1] > pixel[0].saturating_add(32) && pixel[1] > pixel[2].saturating_add(32)).count();
            if ready(red, green) {
                return (red, green);
            }
            assert!(start.elapsed() < std::time::Duration::from_secs(8), "{stage}: last frame shows {red} red and {green} green pixels");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };

    let (near, _) = colors(&mut h, "red Near", &|red, _| red > 100);
    h.event(Event::Key { key: Key::H, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::ALT });
    let (_, far) = colors(&mut h, "green Far after Alt+H", &|red, green| red < near / 10 && green > 100);

    h.get_by_role_and_label(Role::Button, LABEL).click();
    colors(&mut h, "red Near again after the button press", &|red, green| red > near / 2 && green < far / 10);
}
