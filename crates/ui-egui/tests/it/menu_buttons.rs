//! The panels' menu buttons show a chevron beside their icon, which tells them from the buttons that act at once

use egui::accesskit::Role;
use egui::{Rect, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::state::Mode;

use crate::{BAKE_RESOLUTION, SETTLE_FRAMES, STARTUP_FRAMES, TEXTURE_RESOLUTION, click_widget};

const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 1000.0);

/// A window whose Texture Sets panel is narrow
const SMALL_WINDOW: egui::Vec2 = egui::vec2(1280.0, 800.0);

/// How far a chevron's middle may lie above or below its button's middle, in points
const CHEVRON_OFFSET: f32 = 2.0;

/// How many times wider than its text a dropdown is at least, once it fills its row
const ROW_FIELD_RATIO: f32 = 1.5;

/// The app in a window of `size`
fn app(size: egui::Vec2) -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// Whether `button` paints a line of its own in its right half at mid height, where the chevron stands beside the icon
fn has_a_chevron(harness: &Harness<'_, TextureCraftApp>, button: &str) -> bool {
    fn paints_it(shape: &Shape, button: Rect) -> bool {
        match shape {
            Shape::Path(path) => {
                let line = path.visual_bounding_rect();
                button.contains_rect(line) && line.center().x > button.center().x && (line.center().y - button.center().y).abs() < CHEVRON_OFFSET
            }
            Shape::Vec(shapes) => shapes.iter().any(|shape| paints_it(shape, button)),
            Shape::PaintChunk(shapes) => shapes.iter().any(|clipped| paints_it(&clipped.shape, button)),
            _ => false,
        }
    }

    let button = harness.get_by_role_and_label(Role::Button, button).rect();
    harness.output().shapes.iter().any(|clipped| paints_it(&clipped.shape, button))
}

#[test]
fn menu_buttons_show_a_chevron_beside_their_icon() {
    let mut harness = app(WINDOW_SIZE);

    assert!(!has_a_chevron(&harness, "Remove layer"), "a button that acts at once shows its icon alone");
    for menu in ["Add effect", "Add mask", "Show or hide texture sets", "Texture set list settings"] {
        assert!(has_a_chevron(&harness, menu), "{menu} has a chevron beside its icon");
    }

    harness.state_mut().ui.mode = Mode::Baking;
    harness.run_steps(SETTLE_FRAMES);
    assert!(has_a_chevron(&harness, "Texture sets to bake"), "the baking list's menu has one too");
}

#[test]
fn a_menu_takes_no_room_beside_its_button() {
    let harness = app(WINDOW_SIZE);
    let channel = harness.get_by_role_and_label(Role::ComboBox, "Channel").rect();
    let [effect, mask] = ["Add effect", "Add mask"].map(|label| harness.get_by_role_and_label(Role::Button, label).rect());

    let (before, after) = (effect.left() - channel.right(), mask.left() - effect.right());
    assert!((before - after).abs() < 1.0, "the toolbar's controls stand evenly apart: {before} before Add effect, {after} after it");
}

/// The fills painted over the whole of `widget` and no further than its edges
fn fills(harness: &Harness<'_, TextureCraftApp>, widget: Rect) -> Vec<egui::Color32> {
    fn collect(shape: &Shape, widget: Rect, found: &mut Vec<egui::Color32>) {
        match shape {
            Shape::Rect(rect) if rect.fill.a() > 0 && rect.rect.expand(1.0).contains_rect(widget) && widget.expand(1.0).contains_rect(rect.rect) => {
                found.push(rect.fill);
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, widget, found)),
            Shape::PaintChunk(shapes) => shapes.iter().for_each(|clipped| collect(&clipped.shape, widget, found)),
            _ => {}
        }
    }

    let mut found = Vec::new();
    harness.output().shapes.iter().for_each(|clipped| collect(&clipped.shape, widget, &mut found));
    found
}

#[test]
fn the_button_of_an_open_menu_takes_no_warm_tint() {
    for label in ["Add effect", "Texture set list settings"] {
        let mut harness = app(WINDOW_SIZE);
        click_widget(&mut harness, Role::Button, label);
        let fills = fills(&harness, harness.get_by_role_and_label(Role::Button, label).rect());

        // The tab is painted over whatever the button showed before its menu opened
        let shown = fills.last().unwrap_or_else(|| panic!("{label}: the button of an open menu is filled"));
        assert_eq!(shown.a(), u8::MAX, "{label}: the tab hides what is under it: {fills:?}");
        assert!(shown.r() <= shown.b(), "{label}: in the panels' own cool grey, not a pressed control's red: {fills:?}");
    }
}

/// Whether `text` is painted whole, not cut short
fn painted_whole(harness: &Harness<'_, TextureCraftApp>, text: &str) -> bool {
    fn found(shape: &Shape, text: &str) -> bool {
        match shape {
            Shape::Text(shown) => shown.galley.text() == text && !shown.galley.elided,
            Shape::Vec(shapes) => shapes.iter().any(|shape| found(shape, text)),
            Shape::PaintChunk(shapes) => shapes.iter().any(|clipped| found(&clipped.shape, text)),
            _ => false,
        }
    }

    harness.output().shapes.iter().any(|clipped| found(&clipped.shape, text))
}

#[test]
fn a_texture_sets_size_and_shader_read_as_plain_text() {
    let harness = app(SMALL_WINDOW);

    for field in ["Size of Base", "Shader of Base"] {
        let rect = harness.get_by_role_and_label(Role::ComboBox, field).rect();
        assert!(fills(&harness, rect).is_empty(), "{field} stands on the row, in no box");
    }
    assert!(painted_whole(&harness, "Main shader"), "the row shows its shader's whole name");
}

#[test]
fn the_view_mode_fills_its_row_in_display_settings() {
    let mut harness = app(WINDOW_SIZE);
    let ctx = harness.ctx.clone();
    texturecraft_ui_egui::menus::invoke(harness.state_mut(), &ctx, "ui.view.display");
    harness.run_steps(SETTLE_FRAMES);

    let mut fields: Vec<Rect> = harness.get_all_by_role_and_label(Role::ComboBox, "View mode").map(|field| field.rect()).collect();
    fields.sort_by(|a, b| a.left().total_cmp(&b.left()));
    let [header, .., panel] = fields[..] else { panic!("a view header and Display Settings each show the view mode: {fields:?}") };
    assert!(panel.width() > ROW_FIELD_RATIO * header.width(), "the panel's field {panel:?} takes its row, the header's {header:?} only its text's width");
}
