//! The Alpha section's slot: its picker sets the brush alpha, × goes back to the Round shape, and Roundness shows only for the Round shape

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use texturecraft_engine::paint::{BrushAlpha, BrushSettings, alphas};
use texturecraft_ui_egui::TextureCraftApp;

use crate::{BAKE_RESOLUTION, STARTUP_FRAMES, TEXTURE_RESOLUTION, click_widget};

/// Window the Alpha section tests run in
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 960.0);

/// Frames after a click in the slot, more than the crate's SETTLE_FRAMES to leave the alpha picker's popup time to open or close
const SLOT_CLICK_FRAMES: usize = 6;

/// Frames for the jump tab's animated scroll to settle
const SCROLL_FRAMES: usize = 60;

/// How far into a group title a press lands, in points: where the arrow that folds a group would stand
const TITLE_INSET: f32 = 6.0;

/// The app showing the Alpha section of Properties, with `brush`
fn app_with_brush(brush: BrushSettings) -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.state_mut().session.tool.brush = brush;
    harness.run_steps(STARTUP_FRAMES);
    harness.get_by_role_and_label(Role::Tab, "Alpha").click();
    harness.run_steps(SCROLL_FRAMES);
    harness
}

fn click(harness: &mut Harness<'_, TextureCraftApp>, role: Role, label: &str) {
    click_widget(harness, role, label);
    harness.run_steps(SLOT_CLICK_FRAMES);
}

/// The slot's face: its name is the picker's, the shown alpha is its value
const SLOT: &str = "Alpha source";

/// The alpha the slot shows
fn slot_value(harness: &Harness<'_, TextureCraftApp>) -> Option<String> {
    harness.get_by_role_and_label(Role::ComboBox, SLOT).accesskit_node().value()
}

/// The × of the slot: the Clear button on its row
fn click_clear(harness: &mut Harness<'_, TextureCraftApp>) {
    let row = harness.get_by_role_and_label(Role::ComboBox, SLOT).rect();
    let clear = harness
        .query_all_by_role_and_label(Role::Button, "Clear")
        .find(|node| node.rect().y_range().intersects(row.y_range()))
        .unwrap_or_else(|| panic!("no Clear on the slot"))
        .rect();
    super::click_at(harness, clear.center());
    harness.run_steps(SLOT_CLICK_FRAMES);
}

/// Clicks the built-in shape `label`: the Shapes come first, above a library alpha of the same name. The grid builds
/// only the tiles in view, so the picker's search, which has the focus as it opens, brings the tile up first
fn click_shape(harness: &mut Harness<'_, TextureCraftApp>, label: &str) {
    harness.event(egui::Event::Text(label.to_owned()));
    harness.run_steps(SLOT_CLICK_FRAMES);
    let tile = harness
        .query_all_by_role_and_label(Role::ListItem, label)
        .map(|node| node.rect())
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .unwrap_or_else(|| panic!("no {label} tile"));
    super::click_at(harness, tile.center());
    harness.run_steps(SLOT_CLICK_FRAMES);
}

#[test]
fn the_slot_picks_a_shape_and_its_clear_goes_back_to_round() {
    let mut harness = app_with_brush(BrushSettings::default());
    let row = harness.get_by_role_and_label(Role::ComboBox, SLOT).rect();
    assert_eq!(slot_value(&harness).as_deref(), Some("Round"));
    assert!(
        !harness.query_all_by_role_and_label(Role::Button, "Clear").any(|node| node.rect().y_range().intersects(row.y_range())),
        "the Round shape has nothing to clear back to"
    );

    click(&mut harness, Role::ComboBox, SLOT);
    click_shape(&mut harness, "Star");
    assert_eq!(harness.state().session.tool.brush.alpha, BrushAlpha::Star);
    assert_eq!(slot_value(&harness).as_deref(), Some("Star"), "the slot shows the picked shape");
    let star_row = harness.get_by_role_and_label(Role::ComboBox, SLOT).rect();
    assert!(
        harness.query_all_by_role_and_label(Role::Button, "Clear").any(|node| node.rect().y_range().intersects(star_row.y_range())),
        "a shape off Round offers its clear part"
    );

    click_clear(&mut harness);
    assert_eq!(harness.state().session.tool.brush.alpha, BrushAlpha::Round);
}

#[test]
fn the_picker_fits_three_rows_of_tiles() {
    let mut harness = app_with_brush(BrushSettings::default());
    harness.set_size(crate::PROPERTIES_WINDOW);
    harness.run_steps(SCROLL_FRAMES);
    click(&mut harness, Role::ComboBox, SLOT);

    let list = harness.get_by_role_and_label(Role::ListBox, SLOT).rect();
    let mut tops: Vec<f32> =
        harness.query_all_by_role(Role::ListItem).map(|tile| tile.rect()).filter(|tile| list.contains(tile.center())).map(|tile| tile.top()).collect();
    tops.sort_by(f32::total_cmp);
    tops.dedup();
    let row = tops.windows(2).map(|pair| pair[1] - pair[0]).min_by(f32::total_cmp).expect("two rows of tiles");
    assert!(list.height() > 3.0 * row, "the list {list:?} fits three rows of {row}");
}

#[test]
fn the_picker_offers_the_library_alphas() {
    // Any library alpha
    let alpha = &alphas::library()[0];
    let mut harness = app_with_brush(BrushSettings::default());

    click(&mut harness, Role::ComboBox, SLOT);
    harness.event(egui::Event::Text(alpha.label.clone()));
    harness.run_steps(SLOT_CLICK_FRAMES);
    click(&mut harness, Role::ListItem, &alpha.label);

    let brush = &harness.state().session.tool.brush;
    assert_eq!(brush.alpha_library.as_deref(), Some(alpha.id.as_str()));
    assert_eq!(slot_value(&harness).as_deref(), Some(alpha.label.as_str()), "the slot shows the library alpha");
}

#[test]
fn roundness_shows_only_for_the_round_shape() {
    let roundness = |harness: &Harness<'_, TextureCraftApp>| harness.query_all_by_role_and_label(Role::Slider, "Roundness").count();

    let round = app_with_brush(BrushSettings::default());
    assert_eq!(roundness(&round), 1, "the Round shape has a roundness");

    for name in ["Hardness", "Roundness", "Size X", "Size Y"] {
        for role in [Role::Slider, Role::SpinButton] {
            let rect = round.get_by_role_and_label(role, name).rect();
            assert!(rect.right() < WINDOW_SIZE.x, "{name} {role:?} runs off the right of Properties: {rect:?}");
        }
    }

    let star = app_with_brush(BrushSettings { alpha: BrushAlpha::Star, ..BrushSettings::default() });
    assert_eq!(roundness(&star), 0, "other alphas have none");
    assert_eq!(star.query_all_by_role_and_label(Role::Slider, "Hardness").count(), 1, "the rest of the Parameters stay");
}

#[test]
fn the_picker_opens_above_its_slot_with_every_group_open() {
    let mut harness = app_with_brush(BrushSettings::default());
    harness.run_steps(SCROLL_FRAMES);
    let slot = harness.get_by_role_and_label(Role::ComboBox, SLOT).rect();
    click(&mut harness, Role::ComboBox, SLOT);

    let list = harness.get_by_role_and_label(Role::ListBox, SLOT).rect();
    assert!(slot.top() > harness.ctx.content_rect().center().y, "the slot {slot:?} has more room above it than below");
    assert!(list.bottom() <= slot.top(), "the list {list:?} opens over its slot {slot:?}");
    let title = harness.get_by_role_and_label(Role::Heading, "Shapes").rect();
    let title_start = title.left_center() + egui::vec2(TITLE_INSET, 0.0);
    harness.hover_at(title_start);
    let shapes = harness.query_all_by_role(Role::ListItem).count();
    crate::click_at(&mut harness, title_start);
    assert_eq!(harness.query_all_by_role(Role::ListItem).count(), shapes, "a press on a group's title folds nothing away");
}

#[test]
fn letters_typed_in_the_pickers_search_run_no_shortcut() {
    let mut harness = app_with_brush(BrushSettings::default());
    let tool = harness.state().session.tool.tool;
    click(&mut harness, Role::ComboBox, SLOT);

    harness.event(egui::Event::Text("2".into()));
    harness.key_press(egui::Key::Num2);
    harness.run_steps(SLOT_CLICK_FRAMES);
    assert_eq!(harness.state().session.tool.tool, tool, "the eraser's key types into the search");

    harness.key_press(egui::Key::Escape);
    harness.run_steps(SLOT_CLICK_FRAMES);
    harness.key_press(egui::Key::Num2);
    harness.run_steps(SLOT_CLICK_FRAMES);
    assert_ne!(harness.state().session.tool.tool, tool, "with the picker closed, the key picks the eraser");
}

/// Bounds of the last frame's non-text shapes in the same coordinates as the accessible tiles
fn painted_bounds(harness: &Harness<'_, TextureCraftApp>) -> Vec<egui::Rect> {
    let mut pending: Vec<_> = harness.output().shapes.iter().map(|item| (&item.shape, item.clip_rect, item.transform_after_tessellation)).collect();
    let mut out = Vec::new();
    while let Some((shape, clip, transform)) = pending.pop() {
        match shape {
            egui::Shape::Vec(children) => pending.extend(children.iter().map(|shape| (shape, clip, transform))),
            egui::Shape::PaintChunk(children) => pending.extend(
                children.iter().map(|child| (&child.shape, clip.intersect(transform * child.clip_rect), transform * child.transform_after_tessellation)),
            ),
            egui::Shape::Text(_) => {}
            shape => {
                let bounds = transform * shape.visual_bounding_rect();
                if clip.contains_rect(bounds) {
                    out.push(bounds);
                }
            }
        }
    }
    out
}

#[test]
fn the_import_tile_shows_its_plus() {
    let mut harness = app_with_brush(BrushSettings::default());
    click(&mut harness, Role::ComboBox, SLOT);
    harness.event(egui::Event::Text("Import".to_owned()));
    harness.run_steps(SLOT_CLICK_FRAMES);
    let tile = harness.get_by_role_and_label(Role::ListItem, "Import...").rect();

    // The frame and well span the tile, while the glyph is a small mark inside
    let glyph = painted_bounds(&harness).into_iter().any(|bounds| tile.contains_rect(bounds) && bounds.width() < tile.width() / 2.0 && bounds.area() > 0.0);
    assert!(glyph, "the Import... tile paints a + inside it, not an empty square");
}
