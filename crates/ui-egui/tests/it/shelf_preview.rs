//! The hover preview's line about the tile's dots: shown for an asset that varies at random, and only for one, on the side away from the tile

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_engine::core::ProceduralKind;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::shelf_favorite::ShelfFavorite;

/// The Textures type's position in the shelf's type row (its table is crate-private)
const TEXTURES_TYPE: usize = 6;
/// Frame length in seconds, so a few frames pass the tooltip's delay
const STEP_SECONDS: f32 = 0.25;
const LINE: &str = "Changes with the random seed";

fn shelf() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_step_dt(STEP_SECONDS)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.shelf_tab = TEXTURES_TYPE;
    harness.run_steps(4);
    harness
}

/// Whether hovering tile `label` shows the random line
fn line_on_hover(label: &str) -> bool {
    let mut harness = shelf();
    harness.get_all_by_label(label).next().unwrap_or_else(|| panic!("no tile {label}")).hover();
    harness.run_steps(6);
    assert!(harness.query_all_by_label(label).count() > 1, "the hover preview of {label} is open");
    harness.query_by_label(LINE).is_some()
}

#[test]
fn random_line_shown_exactly_for_random_assets() {
    // Clouds follow the seed; a checker board is the same under every seed
    assert!(line_on_hover("Clouds"), "a seeded procedural says it changes with the seed");
    assert!(!line_on_hover("Checker"), "a fixed procedural has no such line");
}

#[test]
fn the_line_goes_over_the_picture_when_the_preview_opens_above_the_tile() {
    let mut opened_above = false;

    // Favorites list first: more of them push Clouds down until its preview no longer fits under it
    for favorites in (3..ProceduralKind::ALL.len()).step_by(3) {
        let mut harness = shelf();
        harness.state_mut().ui.shelf_favorites = ProceduralKind::ALL
            .iter()
            .map(|kind| kind.label())
            .filter(|label| *label != "Clouds")
            .take(favorites)
            .map(|id| ShelfFavorite { kind: "procedural".into(), id: id.into() })
            .collect();
        harness.run_steps(3);
        let tile = harness.get_all_by_label("Clouds").next().expect("the Clouds tile").rect();
        if tile.bottom() > harness.state().viewport_rect.bottom() {
            break;
        }

        harness.get_all_by_label("Clouds").next().expect("the Clouds tile").hover();
        harness.run_steps(6);
        let name = harness.get_all_by_label("Clouds").map(|node| node.rect()).find(|rect| *rect != tile).expect("the hover preview's name");
        let line = harness.get_by_label(LINE).rect();
        if name.bottom() < tile.top() {
            opened_above = true;
            assert!(line.bottom() <= name.top(), "above the tile the line is over the picture: line {line:?}, name {name:?}");
        } else {
            assert!(line.top() >= name.bottom(), "below the tile the line is under the name: line {line:?}, name {name:?}");
        }
    }
    assert!(opened_above, "some favorites push Clouds low enough for its preview to open above it");
}
