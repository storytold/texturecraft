//! Material order, set names and layer ownership across mesh replacements.

use serde_json::json;
use texturecraft_engine::core::{BakedMap, Channel, MeshMapSlot, ResourceSource};
use texturecraft_engine::{Session, execute};
use texturecraft_formats::MeshFile;

/// Two disjoint triangles in the same UV space, listed in the requested material order
fn mesh(names: &[&str]) -> MeshFile {
    let mut obj = String::from("v 0 0 0\nv 1 0 0\nv 0 1 0\nv 2 0 0\nv 3 0 0\nv 2 1 0\nvt 0 0\nvt 1 0\nvt 0 1\n");
    for name in names {
        let face = if *name == "Red" { "1/1 2/2 3/3" } else { "4/1 5/2 6/3" };
        obj.push_str(&format!("usemtl {name}\nf {face}\n"));
    }
    MeshFile { name: "parts.obj".into(), bytes: obj.into_bytes(), warnings: Vec::new() }
}

fn project(names: &[&str]) -> Session {
    Session::from_mesh_bytes("parts.obj", &mesh(names).bytes, 128, "Parts").unwrap()
}

fn inspected_layout(session: &mut Session) -> serde_json::Value {
    execute(session, "textureSet.list", &json!({})).unwrap()[0]["layout"].clone()
}

#[test]
fn stale_deletion_cannot_remove_the_stack_that_shifted_into_the_same_index() {
    let mut session = project(&["Red", "Blue", "Green"]);
    session.reimport_mesh(Some(mesh(&["Red"])), false).unwrap();
    let green = session.doc.project.texture_sets[2].stack.clone();
    let request = json!({"sets": [0], "delete": [1], "expectedLayout": inspected_layout(&mut session)});
    execute(&mut session, "textureSet.reassign", &request).unwrap();

    let history = session.history_labels();
    assert!(execute(&mut session, "textureSet.reassign", &request).is_err());
    assert_eq!(session.history_labels(), history);
    assert_eq!(session.doc.project.texture_sets[1].stack, green);

    session.undo().unwrap();
    assert!(execute(&mut session, "textureSet.reassign", &request).is_err());
    let restored = json!({"sets": [0], "delete": [1], "expectedLayout": inspected_layout(&mut session)});
    let mut reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    assert!(execute(&mut reopened, "textureSet.reassign", &restored).is_err());
    session.redo().unwrap();
    assert!(execute(&mut session, "textureSet.reassign", &restored).is_err());
    assert_eq!(session.doc.project.texture_sets[1].stack, green);
}

#[test]
fn deletion_leaves_an_uncommitted_box_fill_on_its_original_set() {
    use texturecraft_engine::geom::glam::Vec2;

    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Red"])), false).unwrap();
    let request = json!({"sets": [1], "delete": [0], "expectedLayout": inspected_layout(&mut session)});
    let original = session.selected_layer().unwrap();
    let history = session.history_labels();
    let filled = session.drag_polygon_fill_box_uv(Vec2::ZERO, Vec2::ONE).unwrap();
    assert!(filled > 0);

    assert!(execute(&mut session, "textureSet.reassign", &request).is_err());
    assert_eq!(session.history_labels(), history);
    assert_eq!(session.end_polygon_fill_box(), filled);
    assert_eq!(session.history_labels().len(), history.len() + 1);
    assert!(execute(&mut session, "textureSet.reassign", &request).is_err());
    assert!(session.doc.pixels.layer(original, Channel::BaseColor).is_some());
}

#[test]
fn a_box_fill_blocks_a_swap_even_when_the_painted_set_stays_put() {
    use texturecraft_engine::geom::glam::Vec2;

    let mut session = project(&["Red", "Blue", "Green"]);
    let filled = session.drag_polygon_fill_box_uv(Vec2::ZERO, Vec2::ONE).unwrap();
    assert!(filled > 0);
    let request = json!({"sets": [0, 2, 1], "expectedLayout": inspected_layout(&mut session)});
    assert!(execute(&mut session, "textureSet.reassign", &request).is_err());
    assert_eq!(session.texture_set_of_material(1), Some(1));
    assert_eq!(session.end_polygon_fill_box(), filled);

    execute(&mut session, "textureSet.reassign", &json!({"sets": [0, 2, 1]})).unwrap();
    assert_eq!(session.texture_set_of_material(1), Some(2));
    session.undo().unwrap();
    assert_eq!(session.texture_set_of_material(1), Some(1));
    assert!(session.doc.pixels.layer(session.selected_layer().unwrap(), Channel::BaseColor).is_some());
}

#[test]
fn deleting_requires_a_current_layout_even_when_only_layers_changed() {
    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Red"])), false).unwrap();
    let request = json!({"sets": [1], "delete": [0], "expectedLayout": inspected_layout(&mut session)});
    execute(&mut session, "layer.add.paint", &json!({})).unwrap();
    let layers = session.doc.project.texture_sets[0].stack.clone();

    for invalid in [request, json!({"sets": [1], "delete": [0]}), json!({"sets": [0], "expectedLayout": 1})] {
        assert!(execute(&mut session, "textureSet.reassign", &invalid).is_err());
        assert_eq!(session.doc.project.texture_sets[0].stack, layers);
    }
}

#[test]
fn deleting_an_instance_source_preserves_the_surviving_selection_and_quick_mask() {
    let mut session = project(&["Red"]);
    session.reimport_mesh(Some(mesh(&["Red", "Blue"])), false).unwrap();
    let source = session.selected_layer().unwrap();
    execute(&mut session, "layer.instance", &json!({"layer": source.0, "ts": 1})).unwrap();
    session.reimport_mesh(Some(mesh(&["Blue"])), false).unwrap();
    let instance = session.selected_layer().unwrap();
    execute(&mut session, "viewport.quickMask.toggleEdit", &json!({})).unwrap();
    session.begin_stroke_uv([0.25, 0.75].into(), 1.0).unwrap();
    session.end_stroke().unwrap();
    let mask = session.quick_mask_image(1, (128, 128));
    assert!(mask.get(32, 96)[0] > 0);
    let layout = inspected_layout(&mut session);

    execute(&mut session, "textureSet.reassign", &json!({"sets": [1], "delete": [0], "expectedLayout": layout})).unwrap();

    let copy = session.selected_layer().unwrap();
    assert_ne!(copy, instance);
    assert_eq!(session.quick_mask_image(0, (128, 128)).get(32, 96), mask.get(32, 96));
    session.undo().unwrap();
    assert_eq!(session.selected_layer(), Some(instance));
    assert_eq!(session.quick_mask_image(1, (128, 128)).get(32, 96), mask.get(32, 96));
    session.redo().unwrap();
    assert_eq!(session.selected_layer(), Some(copy));
    assert_eq!(session.quick_mask_image(0, (128, 128)).get(32, 96), mask.get(32, 96));
}

#[test]
fn bake_sync_all_includes_parked_sets_without_baking_them() {
    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Blue"])), false).unwrap();
    execute(&mut session, "bake.sync", &json!({"group": "common", "ts": [1]})).unwrap();

    let result = execute(&mut session, "bake.sync", &json!({"group": "common", "ts": "all"})).unwrap();

    assert_eq!(result["ts"], json!([0, 1]));
    assert!(session.bake_task_only(0, BakedMap::Normal).is_err());
    session.reimport_mesh(Some(mesh(&["Blue", "Red"])), false).unwrap();
    execute(&mut session, "bake.settings", &json!({"ts": 1, "dilation": 7})).unwrap();
    assert_eq!(session.doc.project.texture_sets[0].bake.common.dilation, 7);
}

#[test]
fn returning_sets_report_unavailable_reprojection_and_keep_their_paint() {
    let mut session = project(&["Red", "Blue"]);
    let layer = session.selected_layer().unwrap();
    session.begin_stroke_uv([0.25, 0.75].into(), 1.0).unwrap();
    session.end_stroke().unwrap();
    let painted = session.doc.pixels.layer(layer, Channel::BaseColor).unwrap().get(32, 96);
    assert!(painted[3] > 0);
    session.reimport_mesh(Some(mesh(&["Blue"])), true).unwrap();
    let mut returning = mesh(&["Red", "Blue"]);
    returning.bytes = String::from_utf8(returning.bytes).unwrap().replace("vt 1 0", "vt 0.5 0").into_bytes();

    let result = session.reimport_mesh(Some(returning), true).unwrap();

    assert_eq!(result["preservationSkipped"], json!(["Red"]));
    assert_eq!(session.texture_set_of_material(0), Some(0));
    assert_eq!(session.doc.pixels.layer(layer, Channel::BaseColor).unwrap().get(32, 96), painted);
}

#[test]
fn reordered_materials_keep_their_layers_and_stroke_source_after_a_set_rename() {
    let mut session = project(&["Red", "Blue"]);
    execute(&mut session, "textureSet.rename", &json!({"ts": 0, "name": "Custom"})).unwrap();
    let red = session.doc.project.texture_sets[0].stack.clone();
    session.begin_stroke_uv([0.25, 0.75].into(), 1.0).unwrap();
    session.end_stroke().unwrap();

    let result = session.reimport_mesh(Some(mesh(&["Blue", "Red"])), true).unwrap();

    assert_eq!(session.mesh.materials[1], "Red");
    assert_eq!(session.texture_set_of_material(1), Some(0));
    assert_eq!(session.texture_set_of_material(0), Some(1));
    assert_eq!(session.doc.project.texture_sets[0].stack, red);
    assert_eq!(session.doc.project.texture_sets[0].name, "Custom");
    let paint = session.doc.pixels.layer(red[0], Channel::BaseColor).unwrap();
    assert!(paint.get(32, 96)[3] > 0);
    assert!(result["preserved"].as_u64().unwrap() > 0, "the old material is still found on the surface");
}

#[test]
fn removed_material_keeps_its_layers_through_save_and_reopen() {
    let mut session = project(&["Red", "Blue"]);
    let layers = session.doc.project.texture_sets[0].stack.clone();

    let result = session.reimport_mesh(Some(mesh(&["Blue"])), true).unwrap();
    assert_eq!(result["unassigned"], json!(["Red"]));
    let mut reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();

    assert_eq!(reopened.ts(), 1);
    assert_eq!(reopened.texture_set_of_material(0), Some(1));
    assert_eq!(reopened.doc.project.texture_sets[0].stack, layers);
    assert_eq!(execute(&mut reopened, "textureSet.list", &json!({})).unwrap()[0]["unused"], true);
    reopened.reimport_mesh(Some(mesh(&["Blue", "Red"])), false).unwrap();
    assert_eq!(reopened.texture_set_of_material(1), Some(0));
    assert_eq!(reopened.set_count(), 2);
}

#[test]
fn returning_material_takes_precedence_over_a_blank_positional_match() {
    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Blue"])), false).unwrap();
    std::sync::Arc::make_mut(&mut session.mesh).materials[0].clear();

    session.reimport_mesh(Some(mesh(&["Red"])), false).unwrap();

    assert_eq!(session.texture_set_of_material(0), Some(0));
    assert!(session.doc.project.texture_sets[1].unused_material.is_some());
}

#[test]
fn deleting_the_active_set_clears_its_effect_target() {
    use texturecraft_engine::StackTarget;

    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Red"])), false).unwrap();
    execute(&mut session, "effect.add.filter", &json!({"target": "content", "filter": "hsl"})).unwrap();
    assert!(matches!(session.target, StackTarget::Effect(_)));

    let layout = inspected_layout(&mut session);
    execute(&mut session, "textureSet.reassign", &json!({"sets": [1], "delete": [0], "expectedLayout": layout})).unwrap();

    assert_eq!(session.target, StackTarget::Content);
}

#[test]
fn added_material_starts_with_an_empty_stack() {
    let mut session = project(&["Red"]);
    session.reimport_mesh(Some(mesh(&["Red", "Blue"])), false).unwrap();

    let blue = session.texture_set_of_material(1).unwrap();
    assert!(session.doc.project.texture_sets[blue].stack.is_empty());
    execute(&mut session, "textureSet.select", &json!({"ts": blue})).unwrap();
    execute(&mut session, "layer.add.paint", &json!({})).unwrap();
    assert!(session.selected_layer().is_some());
}

#[test]
fn renamed_material_can_reuse_the_old_set_and_delete_the_placeholder() {
    let mut session = project(&["Red", "Blue"]);
    let original = session.doc.project.texture_sets[1].stack.clone();
    session.reimport_mesh(Some(mesh(&["Red", "Green"])), false).unwrap();
    assert_eq!(session.texture_set_of_material(1), Some(2));
    assert!(session.doc.project.texture_sets[2].stack.is_empty());

    let layout = inspected_layout(&mut session);
    execute(&mut session, "textureSet.reassign", &json!({"sets": [0, 1], "delete": [2], "expectedLayout": layout})).unwrap();

    assert_eq!(session.texture_set_of_material(1), Some(1));
    assert_eq!(session.doc.project.texture_sets[1].stack, original);
    assert_eq!(session.set_count(), 2);
    session.undo().unwrap();
    assert_eq!(session.texture_set_of_material(1), Some(2));
    session.redo().unwrap();
    assert_eq!(session.texture_set_of_material(1), Some(1));
}

#[test]
fn deleting_a_set_moves_mesh_map_sources_with_the_surviving_layers() {
    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Blue"])), false).unwrap();
    for (texture_set, name) in ["red.png", "blue.png"].into_iter().enumerate() {
        let mesh_map = Some(MeshMapSlot { texture_set, map: BakedMap::Normal, tile: 1001 });
        session.doc.project.resource_sources.insert(name.into(), ResourceSource { path: name.into(), modified_ms: 0, mesh_map });
    }

    let layout = inspected_layout(&mut session);
    execute(&mut session, "textureSet.reassign", &json!({"sets": [1], "delete": [0], "expectedLayout": layout})).unwrap();

    let sources = &session.doc.project.resource_sources;
    assert!(sources["red.png"].mesh_map.is_none());
    assert_eq!(sources["blue.png"].mesh_map.unwrap().texture_set, 0);
    session.undo().unwrap();
    assert_eq!(session.doc.project.resource_sources["blue.png"].mesh_map.unwrap().texture_set, 1);
}

#[test]
fn pending_resize_recomputes_for_the_original_stack_after_reimport() {
    for replacement in [None, Some(mesh(&["Blue", "Red", "Green"]))] {
        let mut session = project(&["Red", "Blue"]);
        let pending = session.resize_task(1, 256).unwrap();
        execute(&mut session, "textureSet.rename", &json!({"ts": 1, "name": "Custom"})).unwrap();
        session.reimport_mesh(replacement, false).unwrap();
        let expected = session.doc.project.texture_sets[1].clone();
        let count = session.set_count();
        let output = pending.run(&texturecraft_engine::bake::Progress::new()).unwrap();

        assert!(output.same_target(&session));
        assert!(!output.matches_session(&session));
        session.apply_resize(output).unwrap();
        assert_eq!(session.set_count(), count);
        let resized = &session.doc.project.texture_sets[1];
        assert_eq!(resized.material, expected.material);
        assert_eq!(resized.name, expected.name);
        assert_eq!(resized.resolution, 256);
        session.undo().unwrap();
        assert_eq!(session.doc.project.texture_sets[1].resolution, expected.resolution);
    }
}

#[test]
fn pending_resize_rejects_a_new_stack_with_the_deleted_name_and_index() {
    let mut session = project(&["Red", "Blue"]);
    let pending = session.resize_task(1, 256).unwrap();
    session.reimport_mesh(Some(mesh(&["Red"])), false).unwrap();
    let layout = inspected_layout(&mut session);
    execute(&mut session, "textureSet.reassign", &json!({"sets": [0], "delete": [1], "expectedLayout": layout})).unwrap();
    session.reimport_mesh(Some(mesh(&["Red", "Blue"])), false).unwrap();
    let output = pending.run(&texturecraft_engine::bake::Progress::new()).unwrap();

    assert!(session.apply_resize(output).is_err());
    assert_eq!(session.doc.project.texture_sets[1].resolution, 128);
}

#[test]
fn pending_resize_cannot_target_a_different_set_after_deletion() {
    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Blue", "Green"])), false).unwrap();
    let pending = session.resize_task(1, 256).unwrap();
    let layout = inspected_layout(&mut session);
    execute(&mut session, "textureSet.reassign", &json!({"sets": [1, 2], "delete": [0], "expectedLayout": layout})).unwrap();

    let output = pending.run(&texturecraft_engine::bake::Progress::new()).unwrap();

    assert!(session.apply_resize(output).is_err());
    assert_eq!(session.doc.project.texture_sets[1].resolution, 128);
}

#[test]
fn a_returning_material_does_not_take_a_set_the_user_put_aside() {
    let mut session = project(&["Red", "Blue"]);
    session.reimport_mesh(Some(mesh(&["Red"])), false).unwrap();
    execute(&mut session, "textureSet.reassign", &json!({"sets": [1]})).unwrap();
    session.reimport_mesh(Some(mesh(&["Green"])), false).unwrap();

    session.reimport_mesh(Some(mesh(&["Red"])), false).unwrap();

    assert_eq!(session.texture_set_of_material(0), Some(1));
}

#[test]
fn reassignment_swaps_sets_and_rejects_partial_or_conflicting_edits() {
    let mut session = project(&["Red", "Blue"]);
    execute(&mut session, "textureSet.reassign", &json!({"sets": [1, 0]})).unwrap();
    let history = session.history_labels();

    for invalid in [json!({"sets": [0]}), json!({"sets": [0, 0]}), json!({"sets": [1, 2]}), json!({"sets": [0, 1], "delete": [0]})] {
        assert!(execute(&mut session, "textureSet.reassign", &invalid).is_err());
        assert_eq!(session.texture_set_of_material(0), Some(1));
        assert_eq!(session.history_labels(), history);
    }

    let reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    assert_eq!(reopened.texture_set_of_material(0), Some(1));
}

#[test]
fn blank_and_repeated_material_names_fall_back_to_position() {
    for old in [["", "Blue"], [" ", "Blue"], ["Same", "Same"]] {
        let mut session = project(&["Red", "Blue"]);
        // Bypass the OBJ reader, which assigns a name to unnamed materials and groups equal names.
        std::sync::Arc::make_mut(&mut session.mesh).materials = old.into_iter().map(str::to_owned).collect();
        let layers = session.doc.project.texture_sets[0].stack.clone();
        session.reimport_mesh(Some(mesh(&["Green", "Blue"])), false).unwrap();
        assert_eq!(session.set_count(), 2);
        assert_eq!(session.texture_set_of_material(0), Some(0));
        assert_eq!(session.texture_set_of_material(1), Some(1));
        assert_eq!(session.doc.project.texture_sets[0].stack, layers);
    }
}
