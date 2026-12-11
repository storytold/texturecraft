//! Rendering mode's 3D view before its first image: it says the render is starting, until the image replaces it

use egui_kittest::Harness;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::Mode;

use crate::{BAKE_RESOLUTION, STARTUP_FRAMES, STEP_UNTIL_FRAMES, STEP_UNTIL_PAUSE, TEXTURE_RESOLUTION};

const STARTING: &str = "Starting render...";

/// Whether the last frame painted `text`
fn painted(harness: &Harness<'_, TextureCraftApp>, text: &str) -> bool {
    harness.output().shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(found) if found.galley.text() == text))
}

#[test]
fn the_render_view_says_it_is_starting_until_its_first_image() {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    assert!(!painted(&harness, STARTING), "painting mode shows the scene, not the render's placeholder");

    harness.state_mut().ui.mode = Mode::Rendering;
    harness.run_steps(1);
    assert!(painted(&harness, STARTING), "the render has no image on its first frame");

    // The headless app renders on the CPU; its first samples replace the placeholder
    let mut frames = 0;
    while painted(&harness, STARTING) {
        assert!(frames < STEP_UNTIL_FRAMES, "the render never showed its first image");
        std::thread::sleep(STEP_UNTIL_PAUSE);
        harness.run_steps(1);
        frames += 1;
    }
}
