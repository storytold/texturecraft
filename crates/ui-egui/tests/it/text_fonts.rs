//! The Text section's Font list: a long list of installed fonts can be searched (#1423)

use egui::{Event, Key, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _, by};
use texturecraft_ui_egui::TextureCraftApp;

use crate::{BAKE_RESOLUTION, STARTUP_FRAMES, TEXTURE_RESOLUTION, click_at};

/// Font families installed in the test, more than the open list has room for
const FAMILIES: usize = 120;

/// Tall enough that the whole Alpha tab, Text section included, fits in Properties
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 2400.0);

/// Frames for the Alpha tab's animated scroll to settle
const SCROLL_FRAMES: usize = 60;

/// Frames for a popup to open or a query to narrow its list
const POPUP_FRAMES: usize = 12;

fn family(index: usize) -> String {
    format!("Family {index:03}")
}

/// The app on the Alpha tab, with the Text section open and many installed fonts
fn app_with_fonts() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().ui.text.fonts = (0..FAMILIES).map(|index| (family(index), Vec::new())).collect();
    harness.run_steps(STARTUP_FRAMES);
    harness.get_by_role_and_label(Role::Tab, "Alpha").click();
    harness.run_steps(SCROLL_FRAMES);
    click_visible(&mut harness, Role::Button, "Text");
    harness
}

/// Clicks the drawn widget with `role` and `label`
fn click_visible(harness: &mut Harness<'_, TextureCraftApp>, role: Role, label: &str) {
    let rect = harness.query_all_by_role_and_label(role, label).map(|node| node.rect()).find(|rect| rect.height() > 0.0);
    let rect = rect.unwrap_or_else(|| panic!("no drawn {label}"));
    click_at(harness, rect.center());
    harness.run_steps(POPUP_FRAMES);
}

/// The font families whose rows the open list draws
fn shown_families(harness: &Harness<'_, TextureCraftApp>) -> Vec<String> {
    let mut shown: Vec<String> =
        harness.query_all(by().label_contains("Family ")).filter(|node| node.rect().height() > 0.0).filter_map(|node| node.accesskit_node().label()).collect();
    shown.sort();
    shown.dedup();
    shown
}

#[test]
fn typing_in_the_open_font_list_narrows_it_to_the_match_and_the_keys_pick_it() {
    let mut harness = app_with_fonts();
    click_visible(&mut harness, Role::ComboBox, "Font");
    let wanted = family(FAMILIES - 3);
    assert!(!shown_families(&harness).contains(&wanted), "{wanted} starts out of view");

    harness.event(Event::Text(wanted.clone()));
    harness.run_steps(POPUP_FRAMES);
    assert_eq!(shown_families(&harness), vec![wanted.clone()], "the query leaves only its match");

    // While a query narrows the list nothing leads, so Down reaches the first match and Enter picks it
    for key in [Key::ArrowDown, Key::Enter] {
        harness.key_press(key);
        harness.run_steps(POPUP_FRAMES);
    }
    assert_eq!(harness.state().ui.text.font, wanted, "Down and Enter pick the match");
}
