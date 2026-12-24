//! The panels take the app's own Brightness, whatever light or dark mode the system is in (#1422)

use std::collections::BTreeSet;

use egui::{Shape, Theme};
use egui_kittest::Harness;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::theme::Brightness;

use crate::{BAKE_RESOLUTION, STARTUP_FRAMES, TEXTURE_RESOLUTION};

/// The shortest side of a fill that backs a panel, not a button or a row
const PANEL_SIDE: f32 = 100.0;

/// The app in `brightness`, started while the system is in `system` mode: egui resolves its theme to the system's
/// mode from the first frame, as a desktop window's egui does
fn window(brightness: Brightness, system: Theme) -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_theme(system)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().ui.prefs.brightness = brightness;
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// The opaque fills of the panel-sized rectangles the last frame painted
fn panel_fills(harness: &Harness<'_, TextureCraftApp>) -> BTreeSet<[u8; 4]> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) if rect.fill.is_opaque() && rect.rect.intersect(clipped.clip_rect).size().min_elem() >= PANEL_SIDE => Some(rect.fill.to_array()),
            _ => None,
        })
        .collect()
}

#[test]
fn panels_look_the_same_in_a_light_and_a_dark_system() {
    for brightness in [Brightness::MediumDark, Brightness::Light] {
        let light = panel_fills(&window(brightness, Theme::Light));
        let dark = panel_fills(&window(brightness, Theme::Dark));

        assert!(!dark.is_empty(), "the panels paint their fills");
        assert_eq!(light, dark, "{brightness:?}: the panel fills follow the system's mode");
    }
}
