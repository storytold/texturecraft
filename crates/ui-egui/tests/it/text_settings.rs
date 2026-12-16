//! A text image's settings: typed words and a picked alignment each draw the image again in one undo step

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::core::{TextAlign, TextSettings};
use texturecraft_ui_egui::TextureCraftApp;

/// The Textures type's position in the shelf's type row (its table is crate-private)
const TEXTURES_TYPE: usize = 6;

#[test]
fn typed_words_and_a_picked_alignment_are_one_undo_step_each() {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = TEXTURES_TYPE;
    // The search keeps the text's tile in view among the procedurals
    harness.state_mut().ui.shelf_filter = "Text_Hi".into();
    let settings = TextSettings { font: Some("Hack".into()), ..TextSettings::new("Hi") };
    let name = harness.state_mut().session.add_text_resource("Hi", settings).unwrap();
    harness.run_steps(4);
    let width_before = harness.state().session.images[&name].width;
    let steps = harness.state().session.history_labels().len();

    harness.get_all_by_label(&name).next().unwrap_or_else(|| panic!("no tile {name}")).click_secondary();
    harness.run_steps(3);
    harness.get_by_label_contains("Edit text").click();
    harness.run_steps(3);

    harness.get_by_label("Words").click();
    harness.run_steps(2);
    for letter in " there".chars() {
        harness.event(egui::Event::Text(letter.to_string()));
        harness.run_steps(1);
    }
    assert_eq!(harness.state().session.history_labels().len(), steps, "nothing is drawn while the words are typed");
    harness.key_press(egui::Key::Tab);
    harness.run_steps(3);

    let session = &harness.state().session;
    assert_eq!(session.doc.project.text_resources[&name].text.len(), "Hi there".len());
    assert_eq!((session.history_labels().len(), session.undo_label()), (steps + 1, Some("Text: Words")), "the typed words are one step");
    assert!(session.images[&name].width > width_before, "the longer words are drawn wider");

    let right = harness.get_all_by_role(egui::Role::RadioButton).find(|option| option.accesskit_node().label().as_deref() == Some("Right"));
    right.unwrap_or_else(|| panic!("no Right alignment")).click();
    harness.run_steps(3);

    let session = &harness.state().session;
    assert_eq!(session.doc.project.text_resources[&name].align, TextAlign::Right);
    assert_eq!((session.history_labels().len(), session.undo_label()), (steps + 2, Some("Text: Alignment")), "the picked alignment is one step");
}

#[test]
fn the_window_and_the_rows_under_a_fill_slot_show_at_once() {
    let mut session = texturecraft_engine::sample_session(256, 64).unwrap();
    let name = session.add_text_resource("Hi", TextSettings::new("Hi")).unwrap();
    let layer = texturecraft_engine::execute(&mut session, "layer.add.fill", &serde_json::json!({})).unwrap()["layer"].clone();
    texturecraft_engine::execute(&mut session, "layer.fill.set", &serde_json::json!({"layer": layer, "channel": "basecolor", "image": name})).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().ui.shelf_tab = TEXTURES_TYPE;
    harness.state_mut().ui.shelf_filter = "Text_Hi".into();
    harness.run_steps(4);
    let material = harness.get_all_by_role(egui::Role::Tab).find(|tab| tab.accesskit_node().label().as_deref() == Some("Material"));
    material.unwrap_or_else(|| panic!("no Material tab")).click();
    harness.run_steps(3);

    harness.get_all_by_label(&name).next().unwrap_or_else(|| panic!("no tile {name}")).click_secondary();
    harness.run_steps(3);
    harness.get_by_label_contains("Edit text").click();
    harness.run_steps(4);

    assert_eq!(harness.query_all_by_label("Words").count(), 2, "the words show under the fill slot and in the window, each its own field");
}

#[test]
fn replacing_the_project_closes_the_text_window() {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = TEXTURES_TYPE;
    harness.state_mut().ui.shelf_filter = "Text_Hi".into();
    let settings = TextSettings { font: Some("Hack".into()), ..TextSettings::new("Hi") };
    let name = harness.state_mut().session.add_text_resource("Hi", settings.clone()).unwrap();
    harness.run_steps(4);
    harness.get_all_by_label(&name).next().unwrap_or_else(|| panic!("no tile {name}")).click_secondary();
    harness.run_steps(3);
    harness.get_by_label_contains("Edit text").click();
    harness.run_steps(3);
    assert!(harness.query_by_label_contains("Words").is_some(), "the window is open");

    harness.state_mut().run("project.sample", serde_json::Value::Null).expect("a new project");
    // The new project has text of the same name, which the old window must not edit
    let same_name = harness.state_mut().session.add_text_resource("Hi", settings).unwrap();
    harness.run_steps(4);

    assert_eq!(same_name, name);
    assert!(harness.query_by_label_contains("Words").is_none(), "the old project's text window is closed");
}

#[test]
fn the_window_takes_the_keyboard_and_escape_closes_it_keeping_the_typed_words() {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = TEXTURES_TYPE;
    harness.state_mut().ui.shelf_filter = "Text_Hi".into();
    let settings = TextSettings { font: Some("Hack".into()), ..TextSettings::new("Hi") };
    let name = harness.state_mut().session.add_text_resource("Hi", settings).unwrap();
    harness.run_steps(4);

    harness.get_all_by_label(&name).next().unwrap_or_else(|| panic!("no tile {name}")).click_secondary();
    harness.run_steps(3);
    harness.get_by_label_contains("Edit text").click();
    harness.run_steps(3);
    assert!(harness.get_by_label("Words").is_focused(), "the words have the keyboard when the window opens");

    harness.event(egui::Event::Text("!".into()));
    harness.run_steps(1);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);

    assert!(harness.query_by_label("Words").is_none(), "Escape closed the window");
    assert_eq!(harness.state().session.doc.project.text_resources[&name].text, "Hi!", "the words typed before Escape are drawn");
    assert!(harness.get_all_by_label(&name).any(|node| node.is_focused()), "the keyboard is back on the tile the window was opened from");
}
