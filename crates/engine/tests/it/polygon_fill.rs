//! Polygon fill drag transitions preserve already painted targets

use serde_json::json;
use texturecraft_engine::core::Channel;
use texturecraft_engine::geom::glam::{Vec2, Vec3};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::texel::from_u16;
use texturecraft_engine::{Session, execute};

#[test]
fn the_first_fill_paints_one_polygon_and_only_base_color() {
    let mut session = Session::new_project("t", primitives::plane(2.0, 1), "test", None, 128).unwrap();
    let layer = session.selected_layer().unwrap();
    execute(&mut session, "tool.polygonFill", &json!({})).unwrap();
    assert_eq!(execute(&mut session, "tool.click", &json!({"uv": [0.25, 0.25]})).unwrap()["triangles"], 2);
    assert!(session.doc.pixels.layer(layer, Channel::BaseColor).is_some());
    for channel in [Channel::Roughness, Channel::Metallic, Channel::Normal, Channel::Height] {
        assert!(session.doc.pixels.layer(layer, channel).is_none());
        assert!(session.tool.enabled.contains(&channel), "the brush keeps its original channel defaults");
    }
}

#[test]
fn fill_controls_refuse_a_layer_only_blend_and_a_point_in_partial_loop_mode() {
    let mut session = Session::new_project("t", primitives::plane(2.0, 1), "test", None, 128).unwrap();
    execute(&mut session, "tool.polygonFill", &json!({})).unwrap();
    for mode in ["Disable", "Passthrough"] {
        assert!(execute(&mut session, "tool.fillBlending", &json!({"mode": mode})).is_err());
    }
    execute(&mut session, "tool.fillSelection", &json!({"shape": "partialLoop"})).unwrap();
    let history = session.history_labels().len();
    assert!(execute(&mut session, "tool.click", &json!({"x": 100, "y": 100})).is_err());
    assert_eq!(session.history_labels().len(), history);
    assert_eq!(execute(&mut session, "tool.click", &json!({"uv": [0.25, 0.25]})).unwrap()["triangles"], 2, "UV still fills a polygon");
}

#[test]
fn the_inherited_mask_eyedropper_reads_the_source_at_the_hit_uv() {
    for (instance_resolution, uv_span) in [(128, 1.0), (256, 1.0), (128, 2.0)] {
        let mut source_mesh = primitives::plane(2.0, 2);
        for position in &mut source_mesh.positions {
            position.x -= 1.5;
        }
        let mut instance_mesh = primitives::plane(2.0, 2);
        instance_mesh.materials[0] = "Instance".into();
        for position in &mut instance_mesh.positions {
            position.x += 1.5;
        }
        for uv in &mut instance_mesh.uvs {
            uv.x *= uv_span;
        }
        source_mesh.append(&instance_mesh);

        let mut session = Session::new_project("t", source_mesh, "test", None, 128).unwrap();
        let source = session.selected_layer().unwrap();
        execute(&mut session, "textureSet.resolution", &json!({"ts": 1, "resolution": instance_resolution})).unwrap();
        assert_eq!(session.caches[0].size, (128, 128));
        assert_eq!(session.caches[1].size, (instance_resolution * uv_span as u32, instance_resolution));
        execute(&mut session, "mask.add.black", &json!({"layer": source.0})).unwrap();
        execute(&mut session, "tool.polygonFill", &json!({})).unwrap();
        execute(&mut session, "tool.fillSelection", &json!({"hitTest": "containedCenter"})).unwrap();
        session.polygon_fill_box_uv(Vec2::new(0.5, 0.0), Vec2::ONE).unwrap();
        let instance = execute(&mut session, "layer.instance", &json!({"layer": source.0, "ts": 1})).unwrap()["layer"].as_u64().unwrap();
        execute(&mut session, "layer.select", &json!({"layer": instance, "target": "mask"})).unwrap();
        session.viewport = Vec2::splat(400.0);
        session.camera.set_angles(0.0, 1.55);
        session.camera.ortho = true;

        let pick = |session: &mut Session, u: f32| {
            let point = Vec3::new(0.5 + 2.0 * u / uv_span, 0.0, -0.25);
            let screen = texturecraft_paint::screen_point(session.camera.view_proj(1.0), point, session.viewport).unwrap();
            execute(session, "tool.fillColorPick", &json!({"x": screen.x, "y": screen.y, "viewport": [400, 400]}))
        };
        let black = pick(&mut session, 0.25).unwrap()["maskValue"].as_f64().unwrap();
        let white = pick(&mut session, 0.75).unwrap()["maskValue"].as_f64().unwrap();
        assert!(black < 0.05 && white > 0.95, "resolution {instance_resolution}, UV span {uv_span}: {black}, {white}");
        if uv_span > 1.0 {
            assert!(pick(&mut session, 1.5).is_err(), "the instance's second UV tile has no inherited source texel");
        }
    }
}

#[test]
fn a_resized_drag_keeps_its_initial_paint_and_the_next_drag_uses_the_edits() {
    let mut session = Session::new_project("t", primitives::plane(2.0, 4), "test", None, 128).unwrap();
    let layer = session.selected_layer().unwrap();
    execute(&mut session, "tool.polygonFill", &json!({})).unwrap();
    execute(&mut session, "tool.material", &json!({"channel": "baseColor", "color": [0.8, 0.8, 0.8]})).unwrap();
    execute(&mut session, "tool.fillSelection", &json!({"hitTest": "containedCenter"})).unwrap();
    session.polygon_fill_box_uv(Vec2::ZERO, Vec2::ONE).unwrap();
    let history = session.history_labels().len();
    let value = |session: &Session, x| from_u16(session.doc.pixels.layer(layer, Channel::BaseColor).unwrap().get(x, 16)[0]);

    execute(&mut session, "tool.fillBlending", &json!({"mode": "multiply", "opacity": 0.5})).unwrap();
    execute(&mut session, "tool.material", &json!({"channel": "baseColor", "color": [0.5, 0.5, 0.5]})).unwrap();
    session.drag_polygon_fill_box_uv(Vec2::ZERO, Vec2::new(0.25, 1.0)).unwrap();
    let first_preview = value(&session, 16);
    assert!((first_preview - 0.6).abs() < 0.01);
    execute(&mut session, "tool.fillBlending", &json!({"mode": "normal", "opacity": 1.0})).unwrap();
    execute(&mut session, "tool.material", &json!({"channel": "baseColor", "color": [0.2, 0.2, 0.2]})).unwrap();
    execute(&mut session, "tool.material", &json!({"channel": "roughness", "value": 0.4})).unwrap();
    session.drag_polygon_fill_box_uv(Vec2::ZERO, Vec2::new(0.25, 1.0)).unwrap();
    assert!((value(&session, 16) - first_preview).abs() < 0.01, "an unchanged endpoint keeps that same preview");
    session.drag_polygon_fill_box_uv(Vec2::ZERO, Vec2::new(0.5, 1.0)).unwrap();
    assert!((value(&session, 16) - first_preview).abs() < 0.01, "the existing preview keeps its original paint");
    assert!((value(&session, 48) - first_preview).abs() < 0.01, "newly reached polygons get the same paint");
    assert!(session.doc.pixels.layer(layer, Channel::Roughness).is_none());
    assert_eq!(session.history_labels().len(), history);
    session.end_polygon_fill_box();
    assert_eq!(session.history_labels().len(), history + 1);
    session.undo().unwrap();
    assert!((value(&session, 48) - 0.8).abs() < 0.01);

    session.drag_polygon_fill_box_uv(Vec2::ZERO, Vec2::new(0.5, 1.0)).unwrap();
    session.end_polygon_fill_box();
    assert!((value(&session, 48) - 0.2).abs() < 0.01);
    assert!(session.doc.pixels.layer(layer, Channel::Roughness).is_some());
}

#[test]
fn mask_drags_capture_gray_and_restore_quick_mask_coverage_when_shrunk() {
    let mut session = Session::new_project("t", primitives::plane(2.0, 4), "test", None, 128).unwrap();
    let layer = session.selected_layer().unwrap();
    execute(&mut session, "mask.add.black", &json!({})).unwrap();
    execute(&mut session, "tool.polygonFill", &json!({})).unwrap();
    execute(&mut session, "tool.fillSelection", &json!({"hitTest": "containedCenter"})).unwrap();
    execute(&mut session, "tool.material", &json!({"maskValue": 0.75})).unwrap();

    let half = Vec2::new(0.5, 1.0);
    let quarter = Vec2::new(0.25, 1.0);
    session.drag_polygon_fill_box_uv(Vec2::ZERO, quarter).unwrap();
    execute(&mut session, "tool.material", &json!({"maskValue": 0.25})).unwrap();
    session.drag_polygon_fill_box_uv(Vec2::ZERO, half).unwrap();
    session.end_polygon_fill_box();
    assert!(session.mask_at(layer, &[(16, 16), (48, 16)]).unwrap().iter().all(|gray| (gray - 0.75).abs() < 0.01));
    session.drag_polygon_fill_box_uv(Vec2::new(0.5, 0.0), Vec2::ONE).unwrap();
    session.end_polygon_fill_box();
    assert!((session.mask_at(layer, &[(80, 16)]).unwrap()[0] - 0.25).abs() < 0.01);

    execute(&mut session, "viewport.quickMask.toggleEdit", &json!({})).unwrap();
    execute(&mut session, "tool.fillBlending", &json!({"opacity": 0.5})).unwrap();
    let history = session.history_labels().len();
    session.drag_polygon_fill_box_uv(Vec2::ZERO, half).unwrap();
    execute(&mut session, "tool.fillBlending", &json!({"opacity": 1.0})).unwrap();
    session.drag_polygon_fill_box_uv(Vec2::ZERO, quarter).unwrap();
    session.end_polygon_fill_box();
    let mask = session.quick_mask_image(0, (128, 128));
    assert!((from_u16(mask.get(16, 16)[0]) - 0.5).abs() < 0.01);
    assert_eq!(mask.get(48, 16)[0], 0, "the abandoned polygon restores its previous coverage");
    assert_eq!(session.history_labels().len(), history, "quick mask fills do not enter undo history");
}

#[test]
fn changing_layers_during_a_box_drag_preserves_the_first_fill() {
    let mut session = Session::new_project("t", primitives::plane(2.0, 4), "test", None, 128).unwrap();
    let first = session.selected_layer().unwrap();
    execute(&mut session, "layer.add.paint", &json!({})).unwrap();
    let second = session.selected_layer().unwrap();
    execute(&mut session, "layer.select", &json!({"layer": first.0})).unwrap();
    let history = session.history_labels().len();

    session.drag_polygon_fill_box_uv(Vec2::ZERO, Vec2::ONE).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": second.0})).unwrap();
    session.drag_polygon_fill_box_uv(Vec2::ZERO, Vec2::new(0.4, 1.0)).unwrap();
    session.end_polygon_fill_box();

    assert!(session.doc.pixels.layer(first, Channel::BaseColor).is_some(), "the first layer keeps its fill");
    assert!(session.doc.pixels.layer(second, Channel::BaseColor).is_some(), "the new target receives the next fill");
    assert_eq!(session.history_labels().len(), history + 2, "each target has its own undo step");
    session.undo().unwrap();
    assert!(session.doc.pixels.layer(first, Channel::BaseColor).is_some());
    assert!(session.doc.pixels.layer(second, Channel::BaseColor).is_none());
}

#[test]
fn changing_from_content_to_mask_during_a_box_drag_preserves_content() {
    let mut session = Session::new_project("t", primitives::plane(2.0, 4), "test", None, 128).unwrap();
    let layer = session.selected_layer().unwrap();
    execute(&mut session, "mask.add.black", &json!({})).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": layer.0, "target": "content"})).unwrap();
    let history = session.history_labels().len();

    session.drag_polygon_fill_box_uv(Vec2::ZERO, Vec2::ONE).unwrap();
    execute(&mut session, "layer.select", &json!({"layer": layer.0, "target": "mask"})).unwrap();
    session.drag_polygon_fill_box_uv(Vec2::ZERO, Vec2::new(0.4, 1.0)).unwrap();
    session.end_polygon_fill_box();

    assert!(session.doc.pixels.layer(layer, Channel::BaseColor).is_some(), "switching to the mask keeps the content fill");
    assert_eq!(session.history_labels().len(), history + 2);
    session.undo().unwrap();
    assert!(session.doc.pixels.layer(layer, Channel::BaseColor).is_some());
    assert!(session.doc.project.layer(layer).unwrap().mask.as_ref().unwrap().effects.is_empty());
}

#[test]
#[ignore = "release performance measurement"]
fn benchmark_live_box_fill() {
    use std::hint::black_box;
    use std::time::Instant;

    for (name, mesh) in [("ball", primitives::material_ball()), ("sphere", primitives::sphere(1.0, 512, 256))] {
        let triangles = mesh.triangle_count();
        let mut session = Session::new_project("benchmark", mesh, "test", None, 1024).unwrap();
        let viewport = Vec2::new(1920.0, 1080.0);
        let start = Instant::now();
        session.drag_polygon_fill_box(viewport * 0.4, viewport * 0.6, viewport).unwrap();
        let first_ms = start.elapsed().as_secs_f64() * 1000.0;
        let mut times = Vec::new();
        for step in 1..=12 {
            let radius = 0.1 + step as f32 * 0.02;
            let start = Instant::now();
            black_box(session.drag_polygon_fill_box(viewport * (0.5 - radius), viewport * (0.5 + radius), viewport).unwrap());
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let (corner, opposite) = (viewport * 0.16, viewport * 0.84);
        session.drag_polygon_fill_box(corner, opposite, viewport).unwrap();
        let start = Instant::now();
        for _ in 0..1000 {
            black_box(session.drag_polygon_fill_box(corner, opposite, viewport).unwrap());
        }
        let unchanged_us = start.elapsed().as_secs_f64() * 1000.0;
        session.end_polygon_fill_box();
        let start = Instant::now();
        session.update();
        let composite_ms = start.elapsed().as_secs_f64() * 1000.0;
        times.sort_by(f64::total_cmp);
        let memory = session.memory();
        eprintln!(
            "{name}: {triangles} triangles, first={first_ms:.3} ms, growing median={:.3} ms max={:.3} ms, unchanged mean={unchanged_us:.3} us, composite={composite_ms:.3} ms, pixels={} bytes composites={} bytes cache={} bytes",
            times[6], times[11], memory.pixels, memory.composites, memory.cache
        );
    }
}
