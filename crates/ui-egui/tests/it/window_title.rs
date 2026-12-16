//! The system window's title and the title strip name the open project and mark unsaved changes

use egui::{ViewportCommand, ViewportId};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::os_window;

/// One frame, then the title the frame gave the system window (`None`: unchanged)
fn step_title(h: &mut Harness<'_, TextureCraftApp>) -> Option<String> {
    h.step();
    let commands = h.output().viewport_output.get(&ViewportId::ROOT).map(|viewport| viewport.commands.clone()).unwrap_or_default();
    commands.into_iter().find_map(|command| match command {
        ViewportCommand::Title(title) => Some(title),
        _ => None,
    })
}

/// The labels of the drawn nodes that contain `text`
fn labels_with(h: &Harness<'_, TextureCraftApp>, text: &str) -> Vec<String> {
    h.query_all_by_label_contains(text).filter_map(|node| node.accesskit_node().label()).collect()
}

#[test]
fn title_names_project_and_unsaved_mark() {
    let app = os_window::name();
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));

    // Never saved: "Untitled" in the strip (the harness drew the frames that sent the first title while it was built)
    h.run_steps(2);
    assert!(!labels_with(&h, "Untitled").is_empty(), "the strip shows the name");

    // An edit adds the mark in both places
    h.state_mut().session.modified = true;
    let edited = step_title(&mut h).expect("an edit renames the window");
    assert!(edited.starts_with("Untitled") && edited.contains('*') && edited.ends_with(app), "{edited}");
    h.step();
    assert!(labels_with(&h, "Untitled").iter().any(|label| label.contains('*')), "the strip marks the change");

    // Saved under a name: the name, the mark gone, and the title stays until something changes
    let path = std::env::temp_dir().join("Quokka Bricks.tcraft").to_string_lossy().into_owned();
    {
        let session = &mut h.state_mut().session;
        session.path = Some(path);
        session.doc.project.name = "Quokka Bricks".into();
        session.modified = false;
    }
    let saved = step_title(&mut h).expect("a save renames the window");
    assert!(saved.starts_with("Quokka Bricks") && saved.ends_with(app) && !saved.contains('*'), "{saved}");
    assert_eq!(step_title(&mut h), None, "an unchanged title is not sent again");
    h.step();
    let strip = labels_with(&h, "Quokka Bricks");
    assert!(!strip.is_empty() && strip.iter().all(|label| !label.contains('*')), "{strip:?}");

    // No project: the app's name alone
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, "file.close");
    let mut closed = None;
    for _ in 0..4 {
        closed = step_title(&mut h).or(closed);
    }
    assert_eq!(closed.as_deref(), Some(app));
    assert!(labels_with(&h, "Quokka Bricks").is_empty(), "the strip drops the name");
}
