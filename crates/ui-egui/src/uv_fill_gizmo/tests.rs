use egui::{Modifiers, pos2, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::properties::{HandleSize, Settings};
use super::*;
use crate::frame_gizmo::tests::{drag, fill_app_with, projection};
use crate::state::ViewLayout;

fn gizmo(harness: &egui_kittest::Harness<'_, TextureCraftApp>) -> UvFillGizmo {
    let app = harness.state();
    let rect = harness.ctx.read_response(crate::viewport::view_2d_id()).unwrap().rect;
    let set = app.session.doc.project.texture_set(app.session.ts()).unwrap();
    let scale = texturecraft_render::uv_view_scale(rect.width() / rect.height(), app.ui.uv_zoom, set.size());
    let map = UvViewMap { rect, scale, pan: app.ui.uv_pan, rotation: app.ui.uv_rotation };
    UvFillGizmo::for_view(app, &harness.ctx, map, false).unwrap()
}

fn uv_harness() -> (egui_kittest::Harness<'static, TextureCraftApp>, LayerId) {
    let (mut harness, layer) = fill_app_with(json!({"projection": "uv", "tiling": [1.25, 1.5], "rotation": 19, "offset": [0.12, -0.05]}));
    Settings { visible: true, ..Settings::default() }.set(&harness.ctx);
    let ui = &mut harness.state_mut().ui;
    ui.layout = ViewLayout::Only2D;
    ui.uv_zoom = 0.6;
    ui.uv_pan = [0.14, -0.08];
    ui.uv_rotation = 0.24;
    harness.run_steps(3);
    (harness, layer)
}

#[test]
fn drawn_uv_handles_have_named_accessible_nodes_linked_to_properties_controls() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (harness, _) = uv_harness();

    for label in ["Tiling top-left scale handle", "Rotation handle", "Pivot handle"] {
        assert!(harness.query_by_role_and_label(egui::accesskit::Role::Label, label).is_some(), "missing accessible node {label}");
    }
    let handle = harness.get_by_role_and_label(egui::accesskit::Role::Label, "Tiling top-left scale handle").accesskit_node();
    assert_eq!(handle.role(), egui::accesskit::Role::Label);
    assert!(handle.value().is_some_and(|value| value.starts_with("Current value:")), "the node reports its current control state");
    assert!(handle.is_read_only(), "the drawn handle has no direct assistive-technology edit action");
    assert!(handle.description().is_some_and(|description| description.contains("keyboard editing")), "the keyboard-editable Properties control is identified");
    assert!(harness.query_by_role_and_label(egui::accesskit::Role::Slider, "Tiling").is_some());
    assert!(harness.query_by_role_and_label(egui::accesskit::Role::Slider, "Rotation").is_some());
}

fn near(actual: Vec2, expected: Vec2) {
    assert!((actual - expected).length() < 1e-3, "{actual:?} != {expected:?}");
}

#[test]
fn uv_frame_move_edge_and_corner_scale_each_have_one_undo() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut harness, layer) = uv_harness();
    let before = projection(&harness, layer);
    let steps = harness.state().session.history_labels().len();

    let frame = gizmo(&harness);
    let mesh_center = frame.placement.mesh(Vec2::splat(0.5));
    let from = frame.view.screen(frame.placement.mesh(Vec2::new(0.32, 0.48)), mesh_center);
    assert_eq!(frame.grab(from), Some(Grab::Move));
    let to = from + vec2(34.0, 19.0);
    let tile = frame.view.rendered_mesh_uv(from).unwrap().1;
    let expected = mesh_center + frame.view.mesh_uv_on_tile(to, tile) - frame.view.mesh_uv_on_tile(from, tile);
    drag(&mut harness, from, to, Modifiers::NONE);
    near(gizmo(&harness).placement.mesh(Vec2::splat(0.5)), expected);
    assert_eq!(harness.state().session.history_labels().len(), steps + 1);

    for index in [5, 2] {
        let frame = gizmo(&harness);
        let source = UvFillGizmo::scale_source(index);
        let pointer = frame.handles[index];
        assert_eq!(frame.grab(pointer), Some(Grab::Scale(index)));

        let fixed = frame.placement.mesh(Vec2::ONE - source);
        let handle = frame.placement.mesh(source);
        let center = frame.placement.mesh(Vec2::splat(0.5));
        let target = frame.view.screen(fixed + (handle - fixed) * 1.24, center);
        let old_tiling = frame.placement.tiling;
        drag(&mut harness, pointer, target, Modifiers::NONE);

        let new = gizmo(&harness);
        near(new.placement.mesh(Vec2::ONE - source), fixed);
        assert!(new.placement.tiling.x.abs() < old_tiling.x.abs());
        if index == 5 {
            assert_eq!(new.placement.tiling.y, old_tiling.y, "an edge edits only one axis");
        } else {
            assert!(new.placement.tiling.y.abs() < old_tiling.y.abs(), "a corner edits both axes");
        }
    }

    assert_eq!(harness.state().session.history_labels().len(), steps + 3);
    for _ in 0..3 {
        harness.state_mut().run("edit.undo", Value::Null).unwrap();
    }
    assert_eq!(projection(&harness, layer), before);
}

#[test]
fn moved_uv_pivot_turns_the_frame_in_place_and_can_be_restored() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut harness, layer) = uv_harness();
    let steps = harness.state().session.history_labels().len();
    let previous = gizmo(&harness);
    let new_pivot = previous.pivot + vec2(23.0, 29.0);
    drag(&mut harness, previous.pivot, new_pivot, Modifiers::NONE);

    let frame = gizmo(&harness);
    near(frame.placement.offset, previous.placement.offset);
    assert_ne!(frame.placement.pivot, previous.placement.pivot);
    assert_eq!(harness.state().session.history_labels().len(), steps + 1);

    let fixed = frame.placement.mesh(frame.placement.pivot);
    let start = frame.view.rendered_mesh_uv(frame.rotate).unwrap().0 - fixed;
    let finish = fixed + Mat2::from_angle(0.4) * start;
    let to = frame.view.screen(finish, fixed);
    assert_eq!(frame.grab(frame.rotate), Some(Grab::Rotate));
    drag(&mut harness, frame.rotate, to, Modifiers::NONE);

    let turned = gizmo(&harness).placement;
    near(turned.mesh(turned.pivot), fixed);
    assert!((turned.rotation - (frame.placement.rotation - 0.4_f32.to_degrees()).rem_euclid(360.0)).abs() < 0.01);
    assert_eq!(harness.state().session.history_labels().len(), steps + 2);

    harness.state_mut().run("edit.undo", Value::Null).unwrap();
    near(gizmo(&harness).placement.pivot, frame.placement.pivot);
    harness.state_mut().run("edit.undo", Value::Null).unwrap();
    near(gizmo(&harness).placement.pivot, Vec2::from_array(Projection::DEFAULT_UV_PIVOT));

    harness.state_mut().run("edit.redo", Value::Null).unwrap();
    harness.state_mut().run("layer.fill.projection", json!({"layer": layer.0, "uvPivot": Projection::DEFAULT_UV_PIVOT})).unwrap();
    near(gizmo(&harness).placement.pivot, Vec2::from_array(Projection::DEFAULT_UV_PIVOT));
}

#[test]
fn uv_frame_edits_selected_content_and_mask_fills_independently() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut harness, layer) = uv_harness();
    let before = projection(&harness, layer);
    let mut effects = Vec::new();
    for target in ["content", "mask"] {
        let effect =
            harness.state_mut().run("effect.add.fill", json!({"layer": layer.0, "target": target, "projection": "uv"})).unwrap()["effect"].as_u64().unwrap();
        effects.push(effect);
        harness.state_mut().run("layer.select", json!({"layer": layer.0, "target": effect})).unwrap();
        harness.run_steps(2);

        let frame = gizmo(&harness);
        assert_eq!(frame.target.effect, Some(LayerId(effect)));
        let center = frame.placement.mesh(Vec2::splat(0.5));
        let from = frame.view.screen(frame.placement.mesh(Vec2::new(0.33, 0.42)), center);
        let steps = harness.state().session.history_labels().len();
        drag(&mut harness, from, from + vec2(32.0, 0.0), Modifiers::NONE);

        assert_ne!(gizmo(&harness).placement.offset, Vec2::ZERO);
        assert_eq!(harness.state().session.history_labels().len(), steps + 1);
    }

    assert_ne!(effects[0], effects[1]);
    assert_eq!(projection(&harness, layer), before, "editing an effect never edits the parent layer's own projection");
}

#[test]
fn uv_frame_tracks_a_small_packed_tile_and_full_size_tile_view() {
    let map = UvViewMap { rect: Rect::from_min_size(pos2(20.0, 45.0), vec2(480.0, 260.0)), scale: [0.8, 0.6], pan: [0.1, -0.2], rotation: 0.4 };
    let mut set = TextureSet::new("Two tiles", 0, 512);
    set.uv_tiles = vec![1001, 1002];
    set.tile_resolutions.insert(1002, 128);
    let mesh = Vec2::new(1.75, 0.75);
    let anchor = Vec2::new(1.5, 0.5);

    for full_size_tiles in [false, true] {
        let view = ProjectionView::new(map, Some(&set), full_size_tiles);
        let grid = set.tile_grid().unwrap();
        let expected = if full_size_tiles { grid.to_atlas(mesh.to_array()) } else { set.to_atlas(&grid, anchor.to_array(), mesh.to_array()) };
        let at = view.screen(mesh, anchor);

        assert!(at.distance(map.to_screen(expected[0], expected[1])) < 1e-3);
        near(view.rendered_mesh_uv(at).unwrap().0, mesh);
    }
}

#[test]
fn boundary_drag_uses_the_frame_tile_for_both_endpoints() {
    let map = UvViewMap { rect: Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0)), scale: [1.0, 1.0], pan: [0.0, 0.0], rotation: 0.0 };
    let mut set = TextureSet::new("Two tiles", 0, 512);
    set.uv_tiles = vec![1001, 1002];
    set.tile_resolutions.insert(1002, 128);
    let view = ProjectionView::new(map, Some(&set), false);
    let frame_anchor = Vec2::splat(0.5);
    let start_uv = Vec2::new(1.0, 0.5);
    let end_uv = Vec2::new(0.99, 0.5);
    let start = view.screen(start_uv, frame_anchor);
    let end = view.screen(end_uv, frame_anchor);

    let frame_tile = frame_anchor.floor();
    let delta = view.mesh_uv_on_tile(end, frame_tile) - view.mesh_uv_on_tile(start, frame_tile);
    near(delta, end_uv - start_uv);
}

#[test]
fn crossing_a_packed_tile_edge_uses_each_rendered_tile_mapping_and_rejects_padding() {
    let map = UvViewMap { rect: Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0)), scale: [1.0, 1.0], pan: [0.0, 0.0], rotation: 0.0 };
    let mut set = TextureSet::new("Two tiles", 0, 512);
    set.uv_tiles = vec![1001, 1002];
    set.tile_resolutions.insert(1002, 128);
    let view = ProjectionView::new(map, Some(&set), false);
    let frame_anchor = Vec2::splat(0.5);
    let start_uv = Vec2::new(0.99, 0.125);
    let across_edge_uv = Vec2::new(1.01, 0.5);
    let start = view.screen(start_uv, frame_anchor);
    let across_edge = view.screen(across_edge_uv, frame_anchor);

    assert!(start.distance(across_edge) < 1.0, "the endpoints are neighboring points on the rendered atlas");
    assert!((start.y - across_edge.y).abs() < 1e-5, "the pointer positions keep their packed Y coordinate");
    near(view.rendered_mesh_uv(across_edge).unwrap().0, across_edge_uv);
    near(view.rendered_mesh_uv(start).unwrap().0, start_uv);
    near(view.mesh_uv_on_tile(across_edge, Vec2::ZERO) - view.mesh_uv_on_tile(start, Vec2::ZERO), Vec2::new(0.0125, 0.0));

    let small_tile_start_uv = Vec2::new(1.125, 0.5);
    let small_tile_end_uv = Vec2::new(1.165, 0.5);
    let small_tile_anchor = Vec2::new(1.5, 0.5);
    let small_tile_start = view.screen(small_tile_start_uv, small_tile_anchor);
    let small_tile_end = view.screen(small_tile_end_uv, small_tile_anchor);
    assert!(small_tile_start.distance(small_tile_end) < 1.0, "the points are close inside the compact tile");
    assert!((small_tile_start.y - small_tile_end.y).abs() < 1e-5, "the pointer positions keep their packed Y coordinate");
    near(view.rendered_mesh_uv(small_tile_start).unwrap().0, small_tile_start_uv);
    near(view.mesh_uv_on_tile(small_tile_end, Vec2::new(1.0, 0.0)) - view.mesh_uv_on_tile(small_tile_start, Vec2::new(1.0, 0.0)), Vec2::new(0.04, 0.0));

    let padding = map.to_screen(1.3 / 2.0, 0.5);
    assert!(view.rendered_mesh_uv(padding).is_none(), "unused block space cannot start a move hit");
}

#[test]
fn initial_move_hit_uses_the_tile_under_the_pointer_not_the_projection_anchor() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (mut harness, layer) = uv_harness();
    let set = &mut harness.state_mut().session.doc.project.texture_sets[0];
    set.uv_tiles = vec![1001, 1002];
    set.tile_resolutions.insert(1002, 128);
    harness.state_mut().run("layer.fill.projection", json!({"layer": layer.0, "tiling": [0.5, 1.0], "rotation": 0, "offset": [-0.25, 0.0]})).unwrap();
    harness.run_steps(3);

    let frame = gizmo(&harness);
    let frame_anchor = frame.placement.mesh(Vec2::splat(0.5));
    let pointer = frame.view.screen(Vec2::new(0.75, 0.5), frame_anchor);
    let mesh_uv = frame.view.rendered_mesh_uv(pointer).unwrap().0;
    near(mesh_uv, Vec2::new(0.75, 0.5));
    near(frame.placement.linear(mesh_uv) + frame.placement.offset, Vec2::new(0.125, 0.5));
    assert_eq!(frame.grab(pointer), Some(Grab::Move), "mesh UV [0.75, 0.5] maps to fill source [0.125, 0.5]");
}

#[test]
fn closed_uv_outline_repeats_its_first_corner() {
    let corners = [pos2(1.0, 2.0), pos2(3.0, 4.0), pos2(5.0, 6.0), pos2(7.0, 8.0)];
    let outline = closed_outline(corners);
    assert_eq!(&outline[..4], &corners);
    assert_eq!(outline[4], corners[0]);
}

#[test]
fn three_handle_sizes_change_the_hit_area_and_hiding_preserves_placement() {
    let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (harness, layer) = uv_harness();
    let before = projection(&harness, layer);
    let mut previous = 0.0;
    for size in [HandleSize::Small, HandleSize::Medium, HandleSize::Large] {
        Settings { visible: true, size }.set(&harness.ctx);
        let frame = gizmo(&harness);
        assert!(frame.radius > previous);
        previous = frame.radius;
    }

    let frame = gizmo(&harness);
    Settings::default().set(&harness.ctx);
    assert!(UvFillGizmo::for_view(harness.state(), &harness.ctx, frame.view.map, false).is_none());
    assert_eq!(projection(&harness, layer), before);
}
