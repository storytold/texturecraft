//! Display Settings, Shader Settings, the symmetry popover and the Channels dialog keep the quiet look they had before the
//! move onto the shared components: page titles in capitals, groups that fold by a chevron, and small check boxes

use egui::{Color32, Pos2, Rect, Role, Shape, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use texturecraft_ui_egui::TextureCraftApp;
use texturecraft_ui_egui::docking::Panel;

use crate::{BAKE_RESOLUTION, SETTLE_FRAMES, STARTUP_FRAMES, TEXTURE_RESOLUTION};

/// Room for Symmetry's settings button in the top bar and for Texture Set Settings' channels button
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1760.0, 1400.0);

/// Frames for a dialog to open and lay itself out
const DIALOG_FRAMES: usize = 5;

/// A point this far inside a strip or a margin of the Layers panel is well clear of its edges
const STRIP_DEPTH: f32 = 1.5;
/// This many layers of the sample stand clear of the Layers panel's lower edge
const ROWS_IN_VIEW: usize = 3;

/// How far a check box's face may be from a square
const SQUARE_SLACK: f32 = 0.5;

fn app() -> Harness<'static, TextureCraftApp> {
    let session = texturecraft_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(texturecraft_ui_egui::framework::install_headless)
        .build_eframe(|cc| TextureCraftApp::new(cc, session));

    // The labels below are English; a first run would speak the system's language
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// The last frame's shapes, folded groups flattened
fn painted(harness: &Harness<'_, TextureCraftApp>) -> Vec<Shape> {
    fn flatten(shape: &Shape, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(inner) => inner.iter().for_each(|shape| flatten(shape, out)),
            Shape::PaintChunk(inner) => inner.iter().for_each(|shape| flatten(&shape.shape, out)),
            shape => out.push(shape.clone()),
        }
    }

    let mut out = Vec::new();
    harness.output().shapes.iter().for_each(|clipped| flatten(&clipped.shape, &mut out));
    out
}

/// The side of the box the check box `label` paints, and its fill
fn face(harness: &Harness<'_, TextureCraftApp>, label: &str) -> (f32, Color32) {
    let row = harness.get_by_role_and_label(Role::CheckBox, label).rect().expand(1.0);
    let square = |rect: Rect| (rect.width() - rect.height()).abs() < SQUARE_SLACK;
    painted(harness)
        .iter()
        .find_map(|shape| match shape {
            Shape::Rect(rect) if square(rect.rect) && row.contains_rect(rect.rect) && rect.fill.a() > 0 => Some((rect.rect.height(), rect.fill)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{label} paints a box in {row:?}"))
}

/// Shows Texture Set Settings, whose check boxes keep the components' own look, and gives the side of one
fn standard_side(harness: &mut Harness<'_, TextureCraftApp>) -> f32 {
    let ctx = harness.ctx.clone();
    texturecraft_ui_egui::menus::invoke(harness.state_mut(), &ctx, "ui.view.textureSetSettings");
    harness.run_steps(SETTLE_FRAMES);
    face(harness, "UV tiles (UDIM)").0
}

/// Fails unless the check box `label` is smaller than one of the components' own look
fn assert_small(harness: &Harness<'_, TextureCraftApp>, label: &str, standard: f32) {
    let (side, _) = face(harness, label);
    assert!(side < standard, "{label}: the box of {side} is smaller than the standard {standard}");
}

/// Whether `text` is painted as written, letter case included
fn paints(harness: &Harness<'_, TextureCraftApp>, text: &str) -> bool {
    painted(harness).iter().any(|shape| matches!(shape, Shape::Text(found) if found.galley.text() == text))
}

/// Whether the foldable group `title` draws its arrow as a line, not as a filled triangle
fn folds_by_a_chevron(harness: &Harness<'_, TextureCraftApp>, title: &str) -> bool {
    let row = harness.get_by_role_and_label(Role::Button, title).rect().expand(1.0);
    let arrows: Vec<bool> = painted(harness)
        .iter()
        .filter_map(|shape| match shape {
            Shape::Path(path) if row.contains_rect(shape.visual_bounding_rect()) => Some(path.fill.a() == 0),
            _ => None,
        })
        .collect();
    !arrows.is_empty() && arrows.into_iter().all(|line| line)
}

/// The colour of the ground painted at `at`
fn ground(harness: &Harness<'_, TextureCraftApp>, at: Pos2) -> Option<Color32> {
    painted(harness).iter().rev().find_map(|shape| match shape {
        Shape::Rect(rect) if rect.fill.is_opaque() && rect.rect.contains(at) => Some(rect.fill),
        _ => None,
    })
}

/// The strips under the layers' rows show the panel, and so does the margin beside them
#[test]
fn the_layers_panel_has_one_ground_round_its_rows() {
    let harness = app();
    let rows: Vec<Rect> = harness.get_all_by_role(Role::TreeItem).take(ROWS_IN_VIEW).map(|row| row.rect()).collect();
    let at = |x: f32, y: f32| ground(&harness, pos2(x, y)).expect("a ground");
    let margin = rows.iter().map(|row| at(row.left() - STRIP_DEPTH, row.center().y));
    let strips = rows.iter().map(|row| at(row.center().x, row.bottom() - STRIP_DEPTH));
    let panel = at(rows[0].left() - STRIP_DEPTH, rows[0].center().y);

    assert!(margin.chain(strips).all(|shown| shown == panel), "one ground round the rows");
    assert!(rows.iter().any(|row| at(row.center().x, row.top() + STRIP_DEPTH) != panel), "which tells the rows apart");
}

#[test]
fn display_settings_titles_are_capitals_over_plain_groups_and_small_boxes() {
    let mut harness = app();
    let standard = standard_side(&mut harness);
    crate::show_rail_panel(&mut harness, "ui.view.display", Panel::Display);

    assert!(harness.query_by_role_and_label(Role::Heading, "Environment settings").is_some(), "the page title keeps its name as written");
    assert!(paints(&harness, "ENVIRONMENT SETTINGS"), "and is drawn in capitals");
    assert!(harness.query_by_role_and_label(Role::Button, "Environment").is_none(), "a plain group does not fold");
    assert_small(&harness, "Cast shadows", standard);
}

/// The ink the text `text` is painted in, where it is
fn ink(harness: &Harness<'_, TextureCraftApp>, text: &str) -> Option<Color32> {
    painted(harness).iter().find_map(|shape| match shape {
        Shape::Text(shown) if shown.galley.text() == text => {
            Some(shown.override_text_color.unwrap_or_else(|| match shown.galley.job.sections[0].format.color {
                Color32::PLACEHOLDER => shown.fallback_color,
                own => own,
            }))
        }
        _ => None,
    })
}

#[test]
fn headings_and_layer_names_stand_out_from_the_text_beside_them() {
    let mut harness = app();
    crate::show_rail_panel(&mut harness, "ui.view.display", Panel::Display);

    let row = ink(&harness, "Environment Rotation").expect("a row's label");
    assert_ne!(ink(&harness, "Environment").expect("a group's heading"), row);
    assert_ne!(ink(&harness, "ENVIRONMENT SETTINGS").expect("a page's heading"), row);

    let layers = &harness.state().session.doc.project.layers;
    assert_ne!(layers.values().find_map(|layer| ink(&harness, &layer.name)).expect("a layer's name"), row);
}

#[test]
fn shader_settings_groups_fold_by_a_chevron_and_hold_small_boxes() {
    let mut harness = app();
    let standard = standard_side(&mut harness);
    crate::show_rail_panel(&mut harness, "ui.view.shader", Panel::Shader);

    assert!(folds_by_a_chevron(&harness, "Transmission"), "Transmission folds by a chevron");
    assert_small(&harness, "Enable transmission", standard);
}

#[test]
fn the_symmetry_popover_has_small_boxes_and_leaves_by_escape_alone() {
    let mut harness = app();
    let standard = standard_side(&mut harness);
    crate::click_widget(&mut harness, Role::Button, "Symmetry settings");
    let axes = harness.state().session.tool.brush.symmetry;
    let history = harness.state().session.history_labels();
    for axis in ["X", "Y", "Z"] {
        assert_small(&harness, axis, standard);
    }

    harness.key_press(egui::Key::Escape);
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.query_by_role_and_label(Role::CheckBox, "X").is_none(), "Escape closes the popover");
    assert_eq!(harness.state().session.tool.brush.symmetry, axes, "and leaves the symmetry alone");
    assert_eq!(harness.state().session.history_labels(), history, "with no undo step");
}

#[test]
fn the_channels_dialogs_boxes_are_small_and_show_their_state() {
    let mut harness = app();
    let standard = standard_side(&mut harness);
    harness.get_by_role_and_label(Role::Button, "Add or remove channels").click();
    harness.run_steps(DIALOG_FRAMES);

    assert_small(&harness, "Base weight", standard);
    let (_, empty) = face(&harness, "Base weight");
    crate::click_widget(&mut harness, Role::CheckBox, "Base weight");
    let (_, ticked) = face(&harness, "Base weight");
    assert_ne!(ticked, empty, "a ticked box reads apart from an empty one");
}
