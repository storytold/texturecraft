//! Paint routing when history restores or removes a layer mask (issue #307).

use serde_json::{Value, json};
use texturecraft_engine::core::LayerId;
use texturecraft_engine::geom::glam::Vec2;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, StackTarget, execute};

fn paint_session() -> Session {
    let mut session = Session::new_project("t", primitives::sphere(1.0, 48, 24), "builtin:random", None, 256).unwrap();
    session.viewport = Vec2::new(400.0, 400.0);
    execute(&mut session, "layer.add.fill", &json!({"color": [0.2, 0.5, 0.3], "roughness": 0.7})).unwrap();
    run(&mut session, "layer.add.paint");

    execute(&mut session, "tool.brush", &json!({"size": 20, "hardness": 50, "opacity": 0.8})).unwrap();
    execute(&mut session, "tool.paint", &Value::Null).unwrap();
    execute(&mut session, "tool.material", &json!({"channel": "baseColor", "color": [0.9, 0.3, 0.9]})).unwrap();

    session
}

fn stroke(session: &mut Session, start_px: [i32; 2], end_px: [i32; 2]) {
    execute(session, "tool.stroke", &json!({"points": [start_px, end_px]})).unwrap();
    session.update();
}

fn run(session: &mut Session, command: &str) -> Value {
    let result = execute(session, command, &Value::Null).unwrap();
    session.update();

    result
}

fn has_own_mask(session: &Session) -> bool {
    let layer_id = session.selected_layer().unwrap();
    session.project().layer(layer_id).unwrap().mask.is_some()
}

fn assert_stroke_label(session: &Session, prefix: &str) {
    let layer = session.project().layer(session.selected_layer().unwrap()).unwrap();
    assert_eq!(session.undo_label(), Some(format!("{prefix} {}", layer.name).as_str()));
}

fn assert_mask_has_paint(session: &Session) {
    let layer_id = session.selected_layer().unwrap();
    let owner = session.project().mask_owner(layer_id);
    let mask = session.project().layer(owner).unwrap().mask.as_ref().unwrap();
    let [paint] = mask.effects.as_slice() else {
        panic!("expected one mask effect from the stroke");
    };

    assert!(session.doc.pixels.masks.get(&paint.id).is_some_and(|image| image.allocated_count() > 0));
}

#[test]
fn the_first_mask_dab_undoes_and_redoes_locally_through_a_blur() {
    let mut session = Session::new_project("Mask history", primitives::plane(1.0, 1), "builtin:plane", None, 512).unwrap();
    let layer = execute(&mut session, "layer.add.fill", &json!({"color": [1.0, 0.25, 0.0]})).unwrap()["layer"].clone();
    execute(&mut session, "mask.add.black", &Value::Null).unwrap();
    let paint = execute(&mut session, "effect.add.paint", &json!({"target": "mask"})).unwrap()["effect"].clone();
    execute(&mut session, "effect.add.filter", &json!({"target": "mask", "filter": "blur", "radius": 8})).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": layer, "target": paint})).unwrap();
    execute(&mut session, "tool.brush", &json!({"size": 0.03, "hardness": 100})).unwrap();
    session.update();
    let before = session.caches[0].composite.clone();
    session.begin_stroke_uv(Vec2::splat(0.499), 1.0).unwrap();
    session.end_stroke().unwrap();
    session.update();
    let painted = session.caches[0].composite.clone();
    assert_ne!(painted, before);

    for (command, expected) in [("edit.undo", &before), ("edit.redo", &painted)] {
        execute(&mut session, command, &Value::Null).unwrap();
        let cache = &session.caches[0];
        assert!(!cache.dirty.is_empty() && cache.dirty.len() < cache.covered_tiles.len());
        session.update();
        assert_eq!(&session.caches[0].composite, expected);
        session.caches[0].invalidate_all();
        session.update();
        assert_eq!(&session.caches[0].composite, expected);
    }
}

#[test]
fn redoing_add_mask_paints_into_the_mask_again() {
    let mut session = paint_session();
    stroke(&mut session, [130, 130], [170, 150]);
    run(&mut session, "mask.add.white");
    run(&mut session, "edit.undo");

    run(&mut session, "edit.redo");

    assert!(has_own_mask(&session));
    assert_eq!(session.target, StackTarget::Mask);

    stroke(&mut session, [167, 183], [207, 203]);

    assert_stroke_label(&session, "Paint mask of");
    assert_mask_has_paint(&session);
}

#[test]
fn undoing_a_paint_effect_then_stroking_paints_the_layer() {
    let mut session = paint_session();
    run(&mut session, "mask.add.white");
    execute(&mut session, "effect.add.paint", &json!({"target": "mask"})).unwrap();
    session.update();

    run(&mut session, "edit.undo");
    run(&mut session, "edit.undo");

    assert_eq!(session.target, StackTarget::Content);

    stroke(&mut session, [130, 130], [170, 150]);

    assert_stroke_label(&session, "Paint on");
    assert!(!has_own_mask(&session));
}

#[test]
fn two_strokes_without_a_mask_are_both_paint_strokes() {
    let mut session = paint_session();
    let previous_history_size = session.iter_history_labels().len();

    stroke(&mut session, [130, 130], [170, 150]);
    assert_stroke_label(&session, "Paint on");

    stroke(&mut session, [167, 183], [207, 203]);
    assert_stroke_label(&session, "Paint on");
    assert_eq!(session.iter_history_labels().len(), previous_history_size + 2);
}

#[test]
fn undoing_a_mask_delete_returns_to_the_mask() {
    let mut session = paint_session();
    stroke(&mut session, [130, 130], [170, 150]);
    run(&mut session, "mask.add.white");
    run(&mut session, "mask.remove");

    assert!(!has_own_mask(&session));
    assert_eq!(session.target, StackTarget::Content);

    run(&mut session, "edit.undo");

    assert!(has_own_mask(&session));
    assert_eq!(session.target, StackTarget::Mask);

    stroke(&mut session, [167, 183], [207, 203]);

    assert_stroke_label(&session, "Paint mask of");
    assert_mask_has_paint(&session);
}

#[test]
fn redoing_a_mask_delete_returns_to_the_content() {
    let mut session = paint_session();
    run(&mut session, "mask.add.white");
    run(&mut session, "mask.remove");
    run(&mut session, "edit.undo");
    assert_eq!(session.target, StackTarget::Mask);

    run(&mut session, "edit.redo");

    assert!(!has_own_mask(&session));
    assert_eq!(session.target, StackTarget::Content);

    stroke(&mut session, [130, 130], [170, 150]);

    assert_stroke_label(&session, "Paint on");
    assert!(!has_own_mask(&session));
}

#[test]
fn undoing_inherited_mask_removal_paints_into_the_source_mask() {
    let mut session = paint_session();
    let source = session.selected_layer().unwrap();
    run(&mut session, "mask.add.white");
    run(&mut session, "layer.instance");
    run(&mut session, "mask.remove");

    run(&mut session, "edit.undo");

    assert!(!has_own_mask(&session));
    assert_eq!(session.project().mask_owner(session.selected_layer().unwrap()), source);
    assert_eq!(session.target, StackTarget::Mask);

    stroke(&mut session, [167, 183], [207, 203]);

    assert_mask_has_paint(&session);
}

fn instance_after_removing_override() -> (Session, LayerId, LayerId) {
    let mut session = paint_session();
    let source = session.selected_layer().unwrap();
    run(&mut session, "mask.add.white");
    let instance = LayerId(run(&mut session, "layer.instance")["layer"].as_u64().unwrap());
    assert_eq!(session.selected_layer(), Some(instance));

    run(&mut session, "mask.add.white");
    run(&mut session, "mask.remove");

    assert!(!has_own_mask(&session));
    assert_eq!(session.project().mask_owner(instance), source);
    assert_eq!(session.target, StackTarget::Content);

    (session, source, instance)
}

#[test]
fn undoing_instance_override_removal_paints_into_the_override() {
    let (mut session, _, _) = instance_after_removing_override();

    run(&mut session, "edit.undo");

    assert!(has_own_mask(&session));
    assert_eq!(session.target, StackTarget::Mask);

    stroke(&mut session, [167, 183], [207, 203]);

    assert_mask_has_paint(&session);
}

#[test]
fn redoing_instance_override_removal_keeps_paint_out_of_the_source_mask() {
    let (mut session, source, instance) = instance_after_removing_override();
    run(&mut session, "edit.undo");
    assert_eq!(session.target, StackTarget::Mask);

    run(&mut session, "edit.redo");

    assert!(!has_own_mask(&session));
    assert_eq!(session.project().mask_owner(instance), source);
    assert_eq!(session.target, StackTarget::Content);

    stroke(&mut session, [130, 130], [170, 150]);

    assert_stroke_label(&session, "Paint on");
    assert!(session.doc.pixels.layers.iter().any(|((owner, _), image)| *owner == source && image.allocated_count() > 0));
    assert!(session.project().layer(source).unwrap().mask.as_ref().unwrap().effects.is_empty());
}

fn assert_creation_redo_keeps_content(command: &str) {
    let mut session = paint_session();
    run(&mut session, "mask.add.white");
    execute(&mut session, "layer.select", &json!({"target": "content"})).unwrap();
    let created = LayerId(run(&mut session, command)["layer"].as_u64().unwrap());
    assert_eq!(session.selected_layer(), Some(created));
    assert_eq!(session.target, StackTarget::Content, "{command}");

    run(&mut session, "edit.undo");
    run(&mut session, "edit.redo");

    assert_eq!(session.selected_layer(), Some(created));
    let owner = session.project().mask_owner(created);
    assert!(session.project().layer(owner).unwrap().mask.is_some(), "{command}");
    assert_eq!(session.target, StackTarget::Content, "{command}");

    stroke(&mut session, [130, 130], [170, 150]);

    assert_stroke_label(&session, "Paint on");
}

#[test]
fn redoing_instance_creation_keeps_content_selected() {
    assert_creation_redo_keeps_content("layer.instance");
}

#[test]
fn redoing_masked_layer_duplication_keeps_content_selected() {
    assert_creation_redo_keeps_content("layer.duplicate");
}

/// Two covered texels on different texture sets whose UV tiles do not overlap at 256×256.
fn disjoint_covered_uvs(session: &Session, first_ts: usize, second_ts: usize) -> ((u32, u32), Vec2, Vec2) {
    let first_gbuf = &session.caches[first_ts].gbuf;
    let first_texel = (0..first_gbuf.height)
        .flat_map(|y| (0..first_gbuf.width).map(move |x| (x, y)))
        .find(|&(x, y)| first_gbuf.tri[(y * first_gbuf.width + x) as usize] != texturecraft_engine::geom::NO_TRI)
        .expect("first texture set has covered texels");
    let first_uv = Vec2::new((first_texel.0 as f32 + 0.5) / first_gbuf.width as f32, (first_texel.1 as f32 + 0.5) / first_gbuf.height as f32);

    let second_gbuf = &session.caches[second_ts].gbuf;
    let second_texel = (0..second_gbuf.height)
        .flat_map(|y| (0..second_gbuf.width).map(move |x| (x, y)))
        .filter(|&(x, y)| second_gbuf.tri[(y * second_gbuf.width + x) as usize] != texturecraft_engine::geom::NO_TRI)
        .max_by(|&(ax, ay), &(bx, by)| {
            let uv = |x, y| Vec2::new((x as f32 + 0.5) / second_gbuf.width as f32, (y as f32 + 0.5) / second_gbuf.height as f32);
            uv(ax, ay).distance_squared(first_uv).total_cmp(&uv(bx, by).distance_squared(first_uv))
        })
        .expect("second texture set has covered texels");
    let second_uv = Vec2::new((second_texel.0 as f32 + 0.5) / second_gbuf.width as f32, (second_texel.1 as f32 + 0.5) / second_gbuf.height as f32);

    (first_texel, first_uv, second_uv)
}

#[test]
fn undoing_inherited_mask_removal_across_resolutions_preserves_source_mask_pixels() {
    let mut session = Session::new_project("Cross-res mask undo", primitives::material_ball().unwrap(), "builtin:material_ball", None, 256).unwrap();
    session.update();
    execute(&mut session, "textureSet.resolution", &json!({"ts": 1, "resolution": 128})).unwrap();
    execute(&mut session, "textureSet.select", &json!({"ts": 0})).unwrap();
    let source = LayerId(execute(&mut session, "layer.add.fill", &json!({"color": [1.0, 0.0, 0.0]})).unwrap()["layer"].as_u64().unwrap());
    execute(&mut session, "mask.add.black", &Value::Null).unwrap();
    execute(&mut session, "tool.brush", &json!({"size": 0.05, "hardness": 100, "opacity": 1.0})).unwrap();
    execute(&mut session, "tool.material", &json!({"maskValue": 1.0})).unwrap();

    let (source_texel, source_uv, instance_uv) = disjoint_covered_uvs(&session, 0, 1);
    execute(&mut session, "tool.strokeUv", &json!({"points": [[source_uv.x, source_uv.y]]})).unwrap();
    session.update();

    let mask_effect = session.project().layer(source).unwrap().mask.as_ref().unwrap().effects[0].id;
    let initial_mask = session.doc.pixels.masks.get(&mask_effect).unwrap();
    assert_eq!((initial_mask.width(), initial_mask.height()), (256, 256));
    let initial_pixel = initial_mask.get(source_texel.0, source_texel.1);
    assert!(initial_pixel[0] > 0 && initial_pixel[1] > 0, "source mask was painted at {source_texel:?}");

    let instance = LayerId(execute(&mut session, "layer.instance", &json!({"layer": source.0, "ts": 1})).unwrap()["layer"].as_u64().unwrap());
    execute(&mut session, "textureSet.select", &json!({"ts": 1})).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": instance.0})).unwrap();
    execute(&mut session, "mask.remove", &Value::Null).unwrap();
    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(session.target, StackTarget::Mask);

    // Paint a small stroke on the 128×128 instance into the restored 256×256 inherited mask
    execute(&mut session, "tool.strokeUv", &json!({"points": [[instance_uv.x, instance_uv.y]]})).unwrap();
    session.update();

    let after_mask = session.doc.pixels.masks.get(&mask_effect).unwrap();
    assert_eq!((after_mask.width(), after_mask.height()), (256, 256), "source mask keeps its 256×256 resolution");
    assert_eq!(
        after_mask.get(source_texel.0, source_texel.1),
        initial_pixel,
        "previously painted source mask pixels outside the new stroke must not be erased"
    );
    let mapped = ((instance_uv.x * 256.0) as u32, (instance_uv.y * 256.0) as u32);
    assert!(after_mask.get(mapped.0, mapped.1)[0] > 0, "new stroke painted into the restored source mask at {mapped:?}");

    // Undoing the cross-resolution stroke cleanly restores the pre-stroke mask
    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    session.update();
    let undone_mask = session.doc.pixels.masks.get(&mask_effect).unwrap();
    assert_eq!(undone_mask.get(source_texel.0, source_texel.1), initial_pixel);
    assert_eq!(undone_mask.get(mapped.0, mapped.1)[1], 0);
}

#[test]
fn painting_and_filling_cross_resolution_instances_preserves_source_pixels() {
    use texturecraft_engine::core::Channel;

    let mut session = Session::new_project("Cross-res instance paths", primitives::material_ball().unwrap(), "builtin:material_ball", None, 256).unwrap();
    session.update();
    execute(&mut session, "textureSet.resolution", &json!({"ts": 1, "resolution": 128})).unwrap();
    execute(&mut session, "textureSet.select", &json!({"ts": 0})).unwrap();

    // 1) Inherited paint layer painted from a 128×128 instance keeps its 256×256 source pixels
    let source = session.selected_layer().unwrap();
    execute(&mut session, "tool.brush", &json!({"size": 0.05, "hardness": 100, "opacity": 1.0})).unwrap();
    execute(&mut session, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();
    let (source_texel, source_uv, instance_uv) = disjoint_covered_uvs(&session, 0, 1);
    execute(&mut session, "tool.strokeUv", &json!({"points": [[source_uv.x, source_uv.y]]})).unwrap();
    let initial_layer_pixel = session.doc.pixels.layer(source, Channel::BaseColor).unwrap().get(source_texel.0, source_texel.1);
    assert!(initial_layer_pixel[0] > 0);

    let instance = LayerId(execute(&mut session, "layer.instance", &json!({"layer": source.0, "ts": 1})).unwrap()["layer"].as_u64().unwrap());
    let mapped = ((instance_uv.x * 256.0) as u32, (instance_uv.y * 256.0) as u32);
    assert_eq!(session.doc.pixels.layer(source, Channel::BaseColor).unwrap().get(mapped.0, mapped.1)[3], 0, "destination pixel starts unpainted");

    execute(&mut session, "textureSet.select", &json!({"ts": 1})).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": instance.0, "target": "content"})).unwrap();
    execute(&mut session, "tool.material", &json!({"channel": "baseColor", "color": [0.0, 1.0, 0.0]})).unwrap();
    execute(&mut session, "tool.strokeUv", &json!({"points": [[instance_uv.x, instance_uv.y]]})).unwrap();
    let layer_after = session.doc.pixels.layer(source, Channel::BaseColor).unwrap();
    assert_eq!((layer_after.width(), layer_after.height()), (256, 256));
    assert_eq!(layer_after.get(source_texel.0, source_texel.1), initial_layer_pixel);
    let painted_layer = layer_after.get(mapped.0, mapped.1);
    assert!(painted_layer[1] > 0 && painted_layer[3] > 0, "inherited-layer stroke painted new green coverage at {mapped:?}");

    // 2) Brand-new empty source mask painted first from 128×128 instance allocates at 256×256 so a later 256×256 stroke keeps it
    execute(&mut session, "mask.add.black", &json!({"layer": source.0})).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": instance.0, "target": "mask"})).unwrap();
    execute(&mut session, "tool.material", &json!({"maskValue": 1.0})).unwrap();
    execute(&mut session, "tool.strokeUv", &json!({"points": [[instance_uv.x, instance_uv.y]]})).unwrap();
    let mask_effect = session.project().layer(source).unwrap().mask.as_ref().unwrap().effects[0].id;
    assert_eq!(
        (session.doc.pixels.masks[&mask_effect].width(), session.doc.pixels.masks[&mask_effect].height()),
        (256, 256),
        "new mask pixels allocate at the owner set's resolution"
    );
    let from_instance = session.doc.pixels.masks[&mask_effect].get(mapped.0, mapped.1);
    assert!(from_instance[0] > 0);

    // 3) Live CPU display preview during a stroke on the 128×128 instance applies new preview paint while leaving the document unchanged
    execute(&mut session, "textureSet.select", &json!({"ts": 0})).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": source.0, "target": "mask"})).unwrap();
    execute(&mut session, "tool.strokeUv", &json!({"points": [[source_uv.x, source_uv.y]]})).unwrap();
    let from_source = session.doc.pixels.masks[&mask_effect].get(source_texel.0, source_texel.1);
    assert!(from_source[0] > 0);
    assert_eq!(session.doc.pixels.masks[&mask_effect].get(mapped.0, mapped.1), from_instance);

    let gbuf = &session.caches[1].gbuf;
    let fresh_texel = (0..gbuf.height)
        .flat_map(|y| (0..gbuf.width).map(move |x| (x, y)))
        .find(|&(x, y)| {
            gbuf.tri[(y * gbuf.width + x) as usize] != texturecraft_engine::geom::NO_TRI && session.doc.pixels.masks[&mask_effect].get(x * 2, y * 2)[1] == 0
        })
        .expect("second texture set has an unpainted covered texel");
    let fresh_uv = Vec2::new((fresh_texel.0 as f32 + 0.5) / gbuf.width as f32, (fresh_texel.1 as f32 + 0.5) / gbuf.height as f32);
    let fresh_mapped = (fresh_texel.0 * 2, fresh_texel.1 * 2);
    assert_eq!(session.doc.pixels.masks[&mask_effect].get(fresh_mapped.0, fresh_mapped.1)[1], 0);

    execute(&mut session, "textureSet.select", &json!({"ts": 1})).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": instance.0, "target": "mask"})).unwrap();
    session.begin_stroke_uv(fresh_uv, 1.0).unwrap();
    let preview_pixels = session.display_stroke_pixels(1, None).unwrap();
    let preview_mask = &preview_pixels.masks[&mask_effect];
    assert_eq!((preview_mask.width(), preview_mask.height()), (256, 256));
    assert_eq!(preview_mask.get(source_texel.0, source_texel.1), from_source);
    assert!(preview_mask.get(fresh_mapped.0, fresh_mapped.1)[1] > 0, "preview reflects new stroke coverage at {fresh_mapped:?}");
    assert_eq!(session.doc.pixels.masks[&mask_effect].get(fresh_mapped.0, fresh_mapped.1)[1], 0, "preview leaves document mask unchanged");
    session.cancel_stroke();
    assert_eq!(session.doc.pixels.masks[&mask_effect].get(fresh_mapped.0, fresh_mapped.1)[1], 0);

    // 4) Polygon fill on the 128×128 instance into the inherited 256×256 mask applies new fill coverage and preserves existing pixels
    execute(&mut session, "tool.polygonFill", &json!({"mode": "triangle"})).unwrap();
    session.begin_stroke_uv(fresh_uv, 1.0).unwrap();
    let after_fill = &session.doc.pixels.masks[&mask_effect];
    assert_eq!((after_fill.width(), after_fill.height()), (256, 256));
    assert_eq!(after_fill.get(source_texel.0, source_texel.1), from_source);
    assert!(after_fill.get(fresh_mapped.0, fresh_mapped.1)[1] > 0, "polygon fill painted new mask coverage at {fresh_mapped:?}");
}

#[test]
fn cross_resolution_instance_commit_refreshes_neighbouring_tiles() {
    use texturecraft_engine::core::Channel;
    use texturecraft_engine::texel::TILE;

    let mut session = Session::new_project("Cross-res tile refresh", primitives::material_ball().unwrap(), "builtin:material_ball", None, 256).unwrap();
    session.update();
    execute(&mut session, "textureSet.resolution", &json!({"ts": 1, "resolution": 128})).unwrap();
    execute(&mut session, "textureSet.select", &json!({"ts": 0})).unwrap();
    let source = LayerId(execute(&mut session, "layer.add.fill", &json!({"color": [1.0, 0.0, 0.0]})).unwrap()["layer"].as_u64().unwrap());
    execute(&mut session, "mask.add.black", &Value::Null).unwrap();
    let instance = LayerId(execute(&mut session, "layer.instance", &json!({"layer": source.0, "ts": 1})).unwrap()["layer"].as_u64().unwrap());
    session.update();

    // Find a covered texel on the 128×128 instance sitting right on the left side of tile boundary x = 64 whose right neighbour is also covered
    let (gbuf_w, gbuf_h, boundary_y) = {
        let gbuf = &session.caches[1].gbuf;
        let boundary_y = (0..gbuf.height)
            .find(|&y| {
                let left = (y * gbuf.width + (TILE - 1)) as usize;
                let right = (y * gbuf.width + TILE) as usize;
                gbuf.tri[left] != texturecraft_engine::geom::NO_TRI && gbuf.tri[right] != texturecraft_engine::geom::NO_TRI
            })
            .expect("128×128 instance covers texels across the x=64 tile boundary");
        (gbuf.width, gbuf.height, boundary_y)
    };

    execute(&mut session, "textureSet.select", &json!({"ts": 1})).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": instance.0, "target": "mask"})).unwrap();
    execute(&mut session, "tool.brush", &json!({"size": 0.008, "hardness": 100, "opacity": 1.0})).unwrap();
    execute(&mut session, "tool.material", &json!({"maskValue": 1.0})).unwrap();

    let stroke_uv = Vec2::new((TILE as f32 - 0.5) / gbuf_w as f32, (boundary_y as f32 + 0.5) / gbuf_h as f32);
    let baseline = session.caches[1].composite.clone();
    let revision_before = session.caches[1].material_revision;
    session.begin_stroke_uv(stroke_uv, 1.0).unwrap();
    let (stroke_id, _) = session.pending_display_stroke(1).unwrap();
    assert_eq!(session.stroke_tiles(), 1, "tiny stroke stays inside tile (0, {})", boundary_y / TILE);
    session.end_stroke().unwrap();
    assert!(
        session.finished_display_stroke(1, stroke_id, revision_before).is_none(),
        "cross-resolution commit must not restrict GPU release recomposite to stroke tiles alone"
    );

    session.update();
    let incremental = session.caches[1].composite.clone();

    session.caches[1].invalidate_all();
    session.update();
    let recomposited = session.caches[1].composite.clone();

    assert!(
        recomposited.value(Channel::BaseColor, TILE, boundary_y)[0] > baseline.value(Channel::BaseColor, TILE, boundary_y)[0],
        "resampled owner texel at column 128 affects neighbouring instance tile at ({TILE}, {boundary_y})"
    );
    assert_eq!(
        incremental.value(Channel::BaseColor, TILE, boundary_y),
        recomposited.value(Channel::BaseColor, TILE, boundary_y),
        "neighbouring instance tile must not stay stale after cross-resolution commit"
    );
    assert!(incremental == recomposited, "instance cache matches full recomposite");

    // Undo and redo keep the neighbouring instance tile consistent with a full recomposite
    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    session.update();
    assert!(session.caches[1].composite == baseline, "undo restores the baseline instance composite");
    execute(&mut session, "edit.redo", &Value::Null).unwrap();
    session.update();
    assert!(session.caches[1].composite == recomposited, "redo restores the committed instance composite");
}
