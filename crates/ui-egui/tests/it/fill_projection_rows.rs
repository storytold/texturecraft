//! A fill's Fill section shows the rows its projection has, keeps the tiling of an axis a size edit leaves alone, and its resets put back what each covers

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use texturecraft_engine::core::{Fill, Filtering, LayerId, Projection, Sampling, ShapeCrop};
use texturecraft_ui_egui::TextureCraftApp;

use crate::fill_support::{click_label, click_node, fill_app, fill_of};
use crate::filter_support::click_at;
use crate::tooltip_support::{painted_at, rest_until_tooltip};
use crate::{PROPERTIES_WINDOW, SETTLE_FRAMES};

/// The app with a new fill layer (projected as `projection`) selected in Properties, and its layer id
fn app_with_fill(projection: &str) -> (Harness<'static, TextureCraftApp>, u64) {
    let (harness, LayerId(layer)) = fill_app(json!({}), Some(projection), None, PROPERTIES_WINDOW);
    (harness, layer)
}

/// The fill layer's projection as the document holds it
fn projection(harness: &Harness<'_, TextureCraftApp>, layer: u64) -> Projection {
    fill(harness, layer).projection
}

/// The fill layer as the document holds it
fn fill(harness: &Harness<'_, TextureCraftApp>, layer: u64) -> Fill {
    fill_of(harness, LayerId(layer))
}

/// Whether the `role` named `label` shows
fn shows(harness: &Harness<'_, TextureCraftApp>, role: Role, label: &str) -> bool {
    harness.query_by_role_and_label(role, label).is_some()
}

#[test]
fn each_projection_shows_its_own_rows() {
    let (harness, _) = app_with_fill("planar");
    let planar = [
        (Role::Switch, "Depth culling"),
        (Role::Switch, "Backface culling"),
        (Role::Slider, "Angle"),
        (Role::ComboBox, "Shape crop"),
        (Role::SpinButton, "Offset X"),
        (Role::SpinButton, "Rotation Y"),
        (Role::SpinButton, "Scale Z"),
    ];
    for (role, label) in planar {
        assert!(shows(&harness, role, label), "planar: {label}");
    }

    assert!(!shows(&harness, Role::Button, "Reset frame"), "planar has no frame to reset");

    let (harness, _) = app_with_fill("warp");

    // A warp's 3D projection settings are its frame's: where its centre is, its turn and its size
    let warp = [
        (Role::Slider, "Depth"),
        (Role::Button, "Reset frame"),
        (Role::Switch, "Depth culling"),
        (Role::SpinButton, "Offset X"),
        (Role::SpinButton, "Rotation X"),
        (Role::SpinButton, "Scale X"),
    ];
    for (role, label) in warp {
        assert!(shows(&harness, role, label), "warp: {label}");
    }

    assert!(!shows(&harness, Role::Switch, "Backface culling"), "a warp has no backface culling");

    let (harness, _) = app_with_fill("cylindrical");
    let cylindrical = [(Role::Slider, "Angle"), (Role::Switch, "Backface culling"), (Role::ComboBox, "Shape crop"), (Role::SpinButton, "Offset X")];
    for (role, label) in cylindrical {
        assert!(shows(&harness, role, label), "cylindrical: {label}");
    }

    assert!(!shows(&harness, Role::Switch, "Depth culling"));

    let (harness, _) = app_with_fill("triplanar");
    assert!(shows(&harness, Role::Slider, "Hardness"), "tri-planar blends its sides by Hardness");
    assert!(!shows(&harness, Role::ComboBox, "UV Wrap"), "tri-planar has no tile to repeat");
    assert!(!shows(&harness, Role::Switch, "Backface culling"));

    let (mut harness, layer) = app_with_fill("uvTile");
    let picked = harness.get_by_role_and_label(Role::ComboBox, "Projection").accesskit_node().value();
    assert_eq!(picked.as_deref(), Some("Fill (Match per UV Tile)"));
    assert!(!shows(&harness, Role::Slider, "Rotation"), "per UV tile there is nothing to place");
    assert!(shows(&harness, Role::ComboBox, "Filtering"), "its images are still filtered");

    click_node(&mut harness, Role::ComboBox, "Filtering");
    click_node(&mut harness, Role::ListBoxOption, "Nearest");

    assert_eq!(fill(&harness, layer).sampling.filtering, Filtering::Nearest);
}

#[test]
fn the_triplanar_move_pad_paints_its_cube_at_preview_size() {
    let (mut harness, _) = app_with_fill("triplanar");
    harness.get_by_role_and_label(Role::Button, "Move on model").scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
    let pad = harness.get_by_role_and_label(Role::Button, "Move on model").rect();
    let slider = harness.get_by_role_and_label(Role::Slider, "Hardness").rect();
    assert!(slider.is_positive() && pad.height() > slider.height() * 1.5, "{pad:?} should give the preview more room than {slider:?}");
    assert!((pad.height() - pad.width()).abs() <= 2.0, "the move pad is a square: {pad:?}");

    let mut shapes: Vec<_> = harness.output().shapes.iter().map(|shape| &shape.shape).collect();
    let mut cells = 0;
    while let Some(shape) = shapes.pop() {
        match shape {
            egui::Shape::Vec(children) => shapes.extend(children),
            egui::Shape::Mesh(mesh) if mesh.calc_bounds().is_positive() && pad.expand(1.0).contains_rect(mesh.calc_bounds()) => cells += 1,
            _ => {}
        }
    }
    assert!(cells >= 12, "the cube's three checker faces are painted inside the move pad, got {cells} meshes");
}

#[test]
fn triplanar_placement_paints_captions_above_their_tracks() {
    let (mut harness, _) = app_with_fill("triplanar");
    harness.get_by_role_and_label(Role::Button, "Move on model").scroll_to_me();
    harness.run_steps(SETTLE_FRAMES);
    let pad = harness.get_by_role_and_label(Role::Button, "Move on model").rect();

    // Find actual text paint beside the preview, not labels attached only to accessibility nodes.
    let caption = |name: &str| {
        let mut shapes: Vec<_> = harness.output().shapes.iter().map(|shape| (shape.clip_rect, &shape.shape)).collect();
        while let Some((clip, shape)) = shapes.pop() {
            match shape {
                egui::Shape::Vec(children) => shapes.extend(children.iter().map(|shape| (clip, shape))),
                egui::Shape::Text(text) if text.galley.text() == name => {
                    let bounds = text.visual_bounding_rect();
                    if bounds.left() >= pad.right() && clip.contains_rect(bounds) {
                        return bounds;
                    }
                }
                _ => {}
            }
        }
        panic!("missing visible {name} caption beside {pad:?}");
    };

    let tiling = harness.get_by_role_and_label(Role::Slider, "Tiling").rect();
    let hardness = harness.get_by_role_and_label(Role::Slider, "Hardness").rect();
    assert!(caption("Tiling").bottom() <= tiling.top());
    assert!(caption("Hardness").bottom() <= hardness.top());
    assert!(tiling.width() > tiling.height(), "Tiling needs room to drag: {tiling:?}");
    assert!(hardness.width() > hardness.height(), "Hardness needs room to drag: {hardness:?}");
}

#[test]
fn changing_one_physical_size_preserves_the_other_axes_tiling() {
    let (mut harness, layer) = app_with_fill("planar");
    let tiling = [1.23456, 2.34567];
    harness.state_mut().run("layer.fill.projection", json!({"layer": layer, "tiling": tiling}));
    harness.run_steps(SETTLE_FRAMES);
    click_label(&mut harness, "Physical size");

    // Unequal tiling starts unlinked, so the first size field moves alone
    click_node(&mut harness, Role::SpinButton, "Size (cm) 1");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("50".into()));
    harness.run_steps(1);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(SETTLE_FRAMES);

    let Projection::Planar { uv, .. } = projection(&harness, layer) else { panic!("still planar") };

    assert_ne!(uv.tiling[0], tiling[0], "the edited axis took the new size");
    assert_eq!(uv.tiling[1], tiling[1], "the other axis keeps its stored tiling, not one rounded through its shown size");
}

#[test]
fn the_fill_caption_resets_the_whole_fill_section_to_its_projections_defaults_in_one_undo_step() {
    let (mut harness, layer) = app_with_fill("planar");
    harness.state_mut().run("layer.fill.projection", json!({"layer": layer, "tiling": 3, "filtering": "nearest", "shapeCrop": "cropped", "symmetry": true}));
    harness.run_steps(SETTLE_FRAMES);
    let changed = fill(&harness, layer);

    // The Filtering and edges reset puts back only that section's rows
    // The pointer rests on the section's header first, as a user's does on the way to its reset
    let header = harness.query_all_by_label("Filtering and edges").find_map(|node| node.accesskit_node().bounding_box());
    if let Some(header) = header {
        harness.hover_at(egui::pos2(((header.x0 + header.x1) / 2.0) as f32, ((header.y0 + header.y1) / 2.0) as f32));
        harness.run_steps(SETTLE_FRAMES);
    }
    click_node(&mut harness, Role::Button, "Reset Filtering and edges");
    let after_band = fill(&harness, layer);

    assert_eq!((after_band.sampling.filtering, crop(&after_band.projection)), (Filtering::default(), Some(ShapeCrop::default())));
    assert!(
        matches!(&after_band.projection, Projection::Planar { uv, .. } if uv.tiling == [3.0, 3.0]),
        "the projection stays planar with its tiling: {:?}",
        after_band.projection
    );
    assert!(harness.get_by_role_and_label(Role::Button, "Reset Filtering and edges").accesskit_node().is_disabled(), "at its defaults it is inert");

    // The Fill section's reset puts back the whole section
    click_node(&mut harness, Role::Button, "Reset Fill");
    let after = fill(&harness, layer);

    assert!(
        matches!(after.projection, Projection::Planar { scale, uv, placed: None, .. } if scale == 1.0 && uv == Default::default()),
        "still planar, at a new planar's defaults: {:?}",
        after.projection
    );
    assert_eq!(after.sampling, Sampling { symmetry: changed.sampling.symmetry, ..Sampling::default() }, "the symmetry stays");
    assert!(harness.get_by_role_and_label(Role::Button, "Reset Fill").accesskit_node().is_disabled(), "at the defaults it is inert");

    let reset = harness.get_by_role_and_label(Role::Button, "Reset Fill").rect().center();
    click_at(&mut harness, reset);
    harness.run_steps(SETTLE_FRAMES);

    assert_eq!(fill(&harness, layer), after, "a click at the defaults changes nothing");

    harness.state_mut().run("edit.undo", json!({}));

    assert_eq!(fill(&harness, layer), after_band, "one undo step brings the whole section back");
}

/// A projection's Shape crop, if it has a projector
fn crop(projection: &Projection) -> Option<ShapeCrop> {
    match projection {
        Projection::Planar { projector, .. } | Projection::Triplanar { projector, .. } => Some(projector.crop),
        _ => None,
    }
}

#[test]
fn the_fill_reset_tooltip_stands_left_of_its_icon() {
    const TIP: &str = "Restore defaults";

    let (mut harness, layer) = app_with_fill("planar");
    harness.state_mut().run("layer.fill.projection", json!({"layer": layer, "tiling": 3}));
    harness.run_steps(SETTLE_FRAMES);
    let icon = harness.get_by_role_and_label(Role::Button, "Reset Fill").rect();

    rest_until_tooltip(&mut harness, icon.center(), TIP);

    let tips = painted_at(&harness, TIP);
    let [tip] = tips[..] else { panic!("one tooltip shows: {tips:?}") };
    assert!(tip.right() <= icon.left() && tip.y_range().contains(icon.center().y), "on the title's line: {tip:?} {icon:?}");
}
