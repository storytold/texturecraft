//! Clone, smudge, image and library alphas and the quick mask, driven through engine commands the way
//! agents paint.

use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, LayerId};
use texturecraft_engine::geom::glam::Vec2;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, StackTarget, execute};

const RES: f32 = 256.0;

fn session() -> Session {
    let mut s = Session::new_project("t", primitives::sphere(1.0, 48, 24), "builtin:sphere", None, 256).unwrap();
    s.viewport = Vec2::new(400.0, 400.0);
    s.camera.yaw = 0.0;
    s.camera.pitch = 0.0;
    s.update();
    s
}

/// Base color of the composite under a viewport point.
fn color_at(s: &Session, x: f32, y: f32) -> [f32; 3] {
    let hit = s.pick(Vec2::new(x, y), s.viewport).unwrap();
    s.caches[0].composite.value(Channel::BaseColor, (hit.uv.x * RES) as u32, (hit.uv.y * RES) as u32)
}

fn red(v: [f32; 3]) -> bool {
    v[0] > 0.85 && v[1] < 0.15
}

fn dab(s: &mut Session, x: f32, y: f32) {
    execute(s, "tool.stroke", &json!({"points": [[x, y]]})).unwrap();
}

fn paint_red(s: &mut Session, size: f32) {
    execute(s, "tool.paint", &Value::Null).unwrap();
    execute(s, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();
    execute(s, "tool.brush", &json!({"size": size, "hardness": 90})).unwrap();
}

#[test]
fn clone_copies_values_from_the_source_offset() {
    let mut s = session();
    paint_red(&mut s, 20.0);
    dab(&mut s, 160.0, 200.0);
    assert!(red(color_at(&s, 160.0, 200.0)));
    assert!(!red(color_at(&s, 240.0, 200.0)));

    execute(&mut s, "tool.clone", &Value::Null).unwrap();
    assert!(execute(&mut s, "tool.stroke", &json!({"points": [[240, 200]]})).is_err(), "no source yet");
    execute(&mut s, "tool.cloneSource", &json!({"x": 160, "y": 200})).unwrap();
    execute(&mut s, "tool.brush", &json!({"size": 6})).unwrap();
    dab(&mut s, 240.0, 200.0);
    let v = color_at(&s, 240.0, 200.0);
    assert!(red(v), "cloned red: {v:?}");

    // The offset stays for the next strokes: the source moved along with the destination
    let off = s.tool.clone_source.unwrap().offset.unwrap();
    assert!(off[0].abs() > 0.01, "{off:?}");

    // One undo step per clone stroke
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    assert!(!red(color_at(&s, 240.0, 200.0)));
}

/// A red dab at (160, 200) as the clone source, the Clone tool selected with a small brush.
fn clone_ready() -> Session {
    let mut s = session();
    paint_red(&mut s, 20.0);
    dab(&mut s, 160.0, 200.0);
    execute(&mut s, "tool.clone", &Value::Null).unwrap();
    execute(&mut s, "tool.cloneSource", &json!({"x": 160, "y": 200})).unwrap();
    execute(&mut s, "tool.brush", &json!({"size": 6})).unwrap();
    s
}

#[test]
fn aligned_clone_keeps_the_first_offset_for_later_strokes() {
    let mut s = clone_ready();
    assert_eq!(execute(&mut s, "tool.brush", &Value::Null).unwrap()["cloneAligned"], true, "aligned by default");
    dab(&mut s, 240.0, 200.0);
    assert!(red(color_at(&s, 240.0, 200.0)));

    // The second stroke reads at the same offset, 40 points left of the first source: nothing red there
    dab(&mut s, 200.0, 200.0);
    assert!(!red(color_at(&s, 200.0, 200.0)), "aligned: the source moved along");
    assert!(s.tool.clone_source.unwrap().offset.is_some());
}

#[test]
fn not_aligned_clone_starts_every_stroke_at_the_source() {
    let mut s = clone_ready();
    let r = execute(&mut s, "tool.brush", &json!({"cloneAligned": false})).unwrap();
    assert_eq!(r["cloneAligned"], false);
    dab(&mut s, 240.0, 200.0);
    assert!(red(color_at(&s, 240.0, 200.0)), "first stroke copies the source");
    assert!(s.tool.clone_source.unwrap().offset.is_none(), "no offset is kept");
    dab(&mut s, 200.0, 200.0);
    assert!(red(color_at(&s, 200.0, 200.0)), "the second stroke starts at the source again");
}

#[test]
fn switching_the_clone_mode_forgets_the_offset_of_earlier_strokes() {
    let mut s = clone_ready();
    dab(&mut s, 240.0, 200.0);
    assert!(s.tool.clone_source.unwrap().offset.is_some());
    execute(&mut s, "tool.brush", &json!({"cloneAligned": false})).unwrap();
    execute(&mut s, "tool.brush", &json!({"cloneAligned": true})).unwrap();
    assert!(s.tool.clone_source.unwrap().offset.is_none(), "the next aligned stroke fixes a fresh offset");
}

#[test]
fn the_clone_source_is_forgotten_when_another_texture_set_becomes_active() {
    let mut s = texturecraft_engine::sample_session(256, 64).unwrap();
    execute(&mut s, "tool.clone", &Value::Null).unwrap();
    execute(&mut s, "tool.cloneSource", &json!({"uv": [0.3, 0.6]})).unwrap();

    // Selecting the active set again keeps it
    let active = s.ts();
    execute(&mut s, "textureSet.select", &json!({"ts": active})).unwrap();
    assert!(s.tool.clone_source.is_some());
    execute(&mut s, "textureSet.select", &json!({"ts": 1})).unwrap();
    assert!(s.tool.clone_source.is_none(), "a point of set 0 means nothing in set 1");
    assert!(execute(&mut s, "tool.stroke", &json!({"points": [[200, 200]]})).is_err(), "asks for a source again");

    // The same through selecting a layer that lives in another set
    let other = s.doc.project.texture_sets[0].stack.last().copied().expect("set 0 has a layer");
    execute(&mut s, "tool.cloneSource", &json!({"uv": [0.3, 0.6]})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer": other.0})).unwrap();
    assert_eq!(s.ts(), 0);
    assert!(s.tool.clone_source.is_none());

    execute(&mut s, "tool.cloneSource", &json!({"uv": [0.3, 0.6]})).unwrap();
    execute(&mut s, "layer.select", &json!({"layers": [other.0]})).unwrap();
    assert!(s.tool.clone_source.is_some());
    let layers = s.doc.project.texture_sets[1].stack.clone();
    execute(&mut s, "layer.select", &json!({"layers": layers})).unwrap();
    assert_eq!(s.ts(), 1);
    assert!(s.tool.clone_source.is_none());
}

#[test]
fn smudge_drags_color_along_the_stroke() {
    let mut s = session();
    paint_red(&mut s, 12.0);
    dab(&mut s, 170.0, 200.0);
    let before = color_at(&s, 205.0, 200.0);
    assert!(!red(before), "{before:?}");
    execute(&mut s, "tool.smudge", &Value::Null).unwrap();
    execute(&mut s, "tool.brush", &json!({"size": 10, "smudgeStrength": 100, "spacing": 5})).unwrap();
    let pts: Vec<[f32; 2]> = (0..=40).map(|i| [170.0 + i as f32, 200.0]).collect();
    execute(&mut s, "tool.stroke", &json!({"points": pts})).unwrap();
    let after = color_at(&s, 205.0, 200.0);
    assert!(after[0] - before[0] > 0.2 && after[1] < before[1], "red dragged right: {before:?} -> {after:?}");
}

#[test]
fn smudge_leaves_a_channel_alone_that_the_material_has_off() {
    let mut s = session();
    paint_red(&mut s, 12.0);
    dab(&mut s, 170.0, 200.0);
    let before = color_at(&s, 205.0, 200.0);
    execute(&mut s, "tool.material", &json!({"channel": "baseColor", "enabled": false})).unwrap();
    execute(&mut s, "tool.smudge", &Value::Null).unwrap();
    execute(&mut s, "tool.brush", &json!({"size": 10, "smudgeStrength": 100, "spacing": 5})).unwrap();
    let pts: Vec<[f32; 2]> = (0..=40).map(|i| [170.0 + i as f32, 200.0]).collect();
    execute(&mut s, "tool.stroke", &json!({"points": pts})).unwrap();
    let after = color_at(&s, 205.0, 200.0);
    assert!((after[0] - before[0]).abs() < 0.02 && (after[1] - before[1]).abs() < 0.02, "base color not dragged: {before:?} -> {after:?}");
}

#[test]
fn image_alpha_shapes_the_stamp() {
    let mut s = session();
    let mut png = Vec::new();
    // Top half white, bottom half black.
    let img = image::RgbaImage::from_fn(16, 16, |_, y| if y < 8 { image::Rgba([255; 4]) } else { image::Rgba([0, 0, 0, 255]) });
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let name = s.import_resource_bytes("half.png", png).unwrap();
    paint_red(&mut s, 20.0);
    assert!(execute(&mut s, "tool.brush", &json!({"alpha": {"image": "missing.png"}})).is_err());
    let r = execute(&mut s, "tool.brush", &json!({"alpha": {"image": name}})).unwrap();
    assert_eq!(r["alpha"]["image"], json!(name));
    execute(&mut s, "tool.strokeUv", &json!({"points": [[0.5, 0.5]]})).unwrap();
    // In the 2D view +v points down: the image's top half lands above the center.
    let at = |s: &Session, dy: i32| s.caches[0].composite.value(Channel::BaseColor, 128, (128 + dy) as u32);
    assert!(red(at(&s, -12)), "{:?}", at(&s, -12));
    assert!(!red(at(&s, 12)), "{:?}", at(&s, 12));
    // A procedural alpha clears the image.
    let r = execute(&mut s, "tool.brush", &json!({"alpha": "round"})).unwrap();
    assert_eq!(r["alpha"], json!("Round"));
}

/// Offsets (dx, dy) of red composite texels within `r` texels of (cx, cy), with their lengths.
fn red_offsets(s: &Session, cx: i32, cy: i32, r: i32) -> Vec<(i32, i32, f32)> {
    let mut out = Vec::new();
    for dy in -r..=r {
        for dx in -r..=r {
            let (x, y) = (cx + dx, cy + dy);
            if (0..RES as i32).contains(&x) && (0..RES as i32).contains(&y) && red(s.caches[0].composite.value(Channel::BaseColor, x as u32, y as u32)) {
                out.push((dx, dy, ((dx * dx + dy * dy) as f32).sqrt()));
            }
        }
    }
    out
}

#[test]
fn library_alphas_shape_the_stamp() {
    let mut s = session();
    paint_red(&mut s, 20.0);
    let list = execute(&mut s, "alpha.list", &Value::Null).unwrap();
    assert!(list["library"].as_array().is_some_and(|a| a.len() >= 60), "{list}");
    assert_eq!(list["procedural"][0], json!("Round"));
    assert!(execute(&mut s, "tool.brush", &json!({"alpha": {"library": "nope"}})).is_err());
    let r = execute(&mut s, "tool.brush", &json!({"alpha": {"library": "Ring"}})).unwrap();
    assert_eq!(r["alpha"], json!({"library": "ring"}));

    // 2D view: a ring with a clean middle.
    execute(&mut s, "tool.strokeUv", &json!({"points": [[0.5, 0.5]]})).unwrap();
    let ring = red_offsets(&s, 128, 128, 48);
    let outer = ring.iter().map(|t| t.2).fold(0.0, f32::max);
    assert!(outer > 6.0 && outer < 47.0, "{outer}");
    assert!(ring.iter().all(|t| t.2 > outer * 0.45), "the middle stays clean");
    let mid = (outer * 0.72 / 0.92).round() as i32;
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        assert!(ring.iter().any(|t| (t.0, t.1) == (dx * mid, dy * mid)), "ring at {:?}", (dx * mid, dy * mid));
    }

    // 3D view: the same hollow stamp on the sphere.
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    dab(&mut s, 200.0, 200.0);
    let hit = s.pick(Vec2::new(200.0, 200.0), s.viewport).unwrap();
    let (cx, cy) = ((hit.uv.x * RES) as i32, (hit.uv.y * RES) as i32);
    let ring = red_offsets(&s, cx, cy, 48);
    assert!(!ring.is_empty(), "painted");
    assert!(ring.iter().all(|t| t.2 > 2.0), "the middle stays clean");

    // A procedural alpha clears the library alpha.
    let r = execute(&mut s, "tool.brush", &json!({"alpha": "square"})).unwrap();
    assert_eq!(r["alpha"], json!("Square"));
    assert!(s.tool.brush.alpha_library.is_none());
}

#[test]
fn quick_mask_limits_painting() {
    let mut session = session();
    paint_red(&mut session, 20.0);
    execute(&mut session, "viewport.quickMask", &json!({"enabled": true})).unwrap();

    let state = execute(&mut session, "viewport.quickMask.edit", &Value::Null).unwrap();
    let undo = session.history_labels().len();
    dab(&mut session, 150.0, 200.0);

    assert_eq!(state["editing"], json!(true));
    assert!(!red(color_at(&session, 150.0, 200.0)), "mask strokes do not paint the layer");
    assert_eq!(session.history_labels().len(), undo, "mask strokes stay out of the history");
    let overlay_size: u32 = 64;
    let rgba_bytes = (overlay_size * overlay_size * 4) as usize;
    assert!(
        session.quick_mask_rgba(0, (overlay_size, overlay_size)).is_some_and(|pixels| pixels.len() == rgba_bytes),
        "an RGBA8 overlay of the requested size"
    );

    execute(&mut session, "viewport.quickMask.edit", &Value::Null).unwrap();
    execute(&mut session, "tool.brush", &json!({"size": 6})).unwrap();
    dab(&mut session, 150.0, 200.0);
    dab(&mut session, 250.0, 200.0);

    assert!(red(color_at(&session, 150.0, 200.0)), "inside the mask");
    assert!(!red(color_at(&session, 250.0, 200.0)), "outside the mask");

    execute(&mut session, "viewport.quickMask.invert", &Value::Null).unwrap();
    dab(&mut session, 250.0, 200.0);

    assert!(red(color_at(&session, 250.0, 200.0)), "inverted: outside is open");

    execute(&mut session, "viewport.quickMask", &json!({"enabled": false})).unwrap();
    execute(&mut session, "tool.material", &json!({"channel": "baseColor", "color": [0.0, 1.0, 0.0]})).unwrap();
    dab(&mut session, 150.0, 200.0);

    assert!(color_at(&session, 150.0, 200.0)[1] > 0.85, "disabled: everything is open");
}

/// How much redder than green a texel must be to count as painted (faded edges included)
const PAINTED_TINT: f32 = 0.05;

/// Separate painted runs down texture column `x` (base color tinted red)
fn painted_runs(session: &Session, x: u32) -> usize {
    let painted = |y: u32| {
        let color = session.caches[0].composite.value(Channel::BaseColor, x, y);
        color[0] - color[1] > PAINTED_TINT
    };
    (0..RES as u32).filter(|&y| painted(y) && (y == 0 || !painted(y - 1))).count()
}

#[test]
fn a_stroke_to_the_edge_of_the_mesh_fades_without_breaking_into_dots() {
    let mut session = session();
    paint_red(&mut session, 4.0);
    // From the middle of the view to past the ball's right edge, above center
    let points: Vec<Value> = (0..40).map(|step| json!([200.0 + step as f32 * 6.0, 165.0])).collect();
    execute(&mut session, "tool.stroke", &json!({"points": points})).unwrap();
    session.update();

    // The stroke crosses each texture column once, also where the surface turns away from the camera
    let broken: Vec<u32> = (0..RES as u32).filter(|&x| painted_runs(&session, x) > 1).collect();
    assert!(broken.is_empty(), "columns with gaps: {broken:?}");
}

#[test]
fn swap_mask_value_inverts_only_while_a_mask_is_the_target() {
    let mut session = session();
    execute(&mut session, "layer.add.paint", &Value::Null).unwrap();
    let swap = |session: &mut Session| execute(session, "tool.swapMaskValue", &Value::Null);
    let effect_target = |result: Value| StackTarget::Effect(LayerId(result["effect"].as_u64().unwrap()));

    assert!(swap(&mut session).is_err(), "painting the layer content: nothing to invert");

    let content_effect = effect_target(execute(&mut session, "effect.add.paint", &json!({"target": "content"})).unwrap());
    session.target = content_effect;
    assert!(swap(&mut session).is_err(), "a content effect is not a mask");

    execute(&mut session, "mask.add.white", &Value::Null).unwrap();
    session.target = StackTarget::Mask;
    session.tool.mask_value = 0.2;

    swap(&mut session).unwrap();

    assert_eq!(session.tool.mask_value, 0.8);

    session.tool.mask_value = 1.0;

    swap(&mut session).unwrap();

    assert_eq!(session.tool.mask_value, 0.0);

    swap(&mut session).unwrap();

    assert_eq!(session.tool.mask_value, 1.0, "pressing it again goes back");

    session.target = effect_target(execute(&mut session, "effect.add.paint", &json!({"target": "mask"})).unwrap());

    swap(&mut session).unwrap();

    assert_eq!(session.tool.mask_value, 0.0, "a mask effect paints the mask too");
}

#[test]
fn stroke_after_undoing_mask_is_paint_stroke() {
    let mut s = Session::new_project("t", primitives::sphere(1.0, 48, 24), "builtin:random", None, 256).unwrap();
    s.viewport = Vec2::new(400.0, 400.0);
    execute(&mut s, "layer.add.fill", &json!({"color": [0.2, 0.5, 0.3], "roughness": 0.7})).unwrap();
    execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
    s.update();
    execute(&mut s, "tool.brush", &json!({"size": 20, "hardness": 50, "opacity": 0.8})).unwrap();
    execute(&mut s, "tool.paint", &Value::Null).unwrap();
    execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [0.9, 0.3, 0.9]})).unwrap();

    execute(&mut s, "tool.stroke", &json!({"points": [[130, 130], [170, 150]]})).unwrap();
    s.update();
    execute(&mut s, "mask.add.white", &Value::Null).unwrap();
    s.update();
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();
    execute(&mut s, "tool.stroke", &json!({"points": [[167, 183], [207, 203]]})).unwrap();
    s.update();

    let undone = execute(&mut s, "edit.undo", &Value::Null).unwrap();
    let layer = s.doc.project.layer(s.selected_layer().unwrap()).unwrap().name.clone();
    assert_eq!(undone["undone"], format!("Paint on {layer}"), "the stroke after undoing the mask was recorded as {}", undone["undone"]);
    execute(&mut s, "edit.redo", &Value::Null).unwrap();
    s.update();

    let settled = s.caches[0].composite.clone();
    s.caches[0].below.clear();
    s.caches[0].invalidate_all();
    s.update();
    assert_eq!(settled, s.caches[0].composite, "the composite after the stroke matches a full recomposite");
}

#[test]
fn undoing_after_painting_on_instance_source_mask_keeps_mask_target() {
    let mut s = Session::new_project("t", primitives::sphere(1.0, 48, 24), "builtin:random", None, 256).unwrap();
    s.viewport = Vec2::new(400.0, 400.0);
    execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
    execute(&mut s, "mask.add.white", &Value::Null).unwrap();
    execute(&mut s, "layer.instance", &Value::Null).unwrap();
    s.update();
    s.target = StackTarget::Mask;
    execute(&mut s, "tool.brush", &json!({"size": 20, "hardness": 50, "opacity": 0.8})).unwrap();
    execute(&mut s, "tool.stroke", &json!({"points": [[170, 180], [210, 200]]})).unwrap();
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert_eq!(s.target, StackTarget::Mask);

    execute(&mut s, "tool.stroke", &json!({"points": [[180, 180], [210, 200]]})).unwrap();
    let undone = execute(&mut s, "edit.undo", &Value::Null).unwrap();
    let layer = s.doc.project.layer(s.selected_layer().unwrap()).unwrap().name.clone();
    assert_eq!(undone["undone"], format!("Paint mask of {layer}"));
}

/// The name of the selected layer
fn selected_name(s: &Session) -> String {
    s.doc.project.layer(s.selected_layer().unwrap()).unwrap().name.clone()
}

/// The label of the newest history step
fn last_label(s: &Session) -> String {
    s.history_labels().pop().unwrap()
}

#[test]
fn strokes_are_named_by_tool_and_layer() {
    let mut s = session();
    execute(&mut s, "layer.rename", &json!({"name": "Rust"})).unwrap();
    paint_red(&mut s, 20.0);
    dab(&mut s, 160.0, 200.0);
    assert_eq!(last_label(&s), "Paint on Rust");

    execute(&mut s, "tool.clone", &Value::Null).unwrap();
    execute(&mut s, "tool.cloneSource", &json!({"x": 160, "y": 200})).unwrap();
    dab(&mut s, 240.0, 200.0);
    assert_eq!(last_label(&s), "Clone on Rust");

    execute(&mut s, "tool.smudge", &Value::Null).unwrap();
    execute(&mut s, "tool.brush", &json!({"size": 10, "smudgeStrength": 100, "spacing": 5})).unwrap();
    execute(&mut s, "tool.stroke", &json!({"points": [[150, 200], [200, 200], [250, 200]]})).unwrap();
    assert_eq!(last_label(&s), "Smudge on Rust");

    execute(&mut s, "tool.eraser", &Value::Null).unwrap();
    dab(&mut s, 160.0, 200.0);
    assert_eq!(last_label(&s), "Erase on Rust");

    // Another layer gives another name
    execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
    execute(&mut s, "layer.rename", &json!({"name": "Dust"})).unwrap();
    execute(&mut s, "tool.paint", &Value::Null).unwrap();
    dab(&mut s, 160.0, 200.0);
    assert_eq!(last_label(&s), format!("Paint on {}", selected_name(&s)));
    assert_eq!(selected_name(&s), "Dust");
}

#[test]
fn the_label_template_of_every_tool_is_listed_for_translation() {
    use texturecraft_engine::{HISTORY_TEMPLATES, Tool, history_label, stroke_template};
    for tool in Tool::ALL {
        for on_mask in [false, true] {
            let template = stroke_template(tool, on_mask);
            assert!(HISTORY_TEMPLATES.contains(&template), "{template} is not in HISTORY_TEMPLATES");
            assert!(history_label(template, "Rust").contains("Rust"));
        }
    }
    assert_eq!(history_label("Paint on {layer}", "A {b}"), "Paint on A {b}");
}

/// Texels of base color red along a viewport row
fn red_width(s: &Session, y: f32) -> usize {
    (100..300).filter(|x| s.pick(Vec2::new(*x as f32, y), s.viewport).is_some() && red(color_at(s, *x as f32, y))).count()
}

#[test]
fn brush_alpha_parameters_are_set_read_back_and_narrow_the_stamp() {
    let mut full_session = session();
    paint_red(&mut full_session, 30.0);
    dab(&mut full_session, 200.0, 200.0);
    let full = red_width(&full_session, 200.0);
    assert!(full > 20, "{full}");

    let mut s = session();
    paint_red(&mut s, 30.0);

    let brush = execute(&mut s, "tool.brush", &json!({"alphaSizeX": 50, "alphaRoundness": 0, "alphaContrast": 2.5, "alphaInvert": false})).unwrap();
    assert_eq!((brush["alphaSizeX"].as_f64(), brush["alphaSizeY"].as_f64(), brush["alphaRoundness"].as_f64()), (Some(50.0), Some(100.0), Some(0.0)));
    assert_eq!((brush["alphaContrast"].as_f64(), brush["alphaInvert"].as_bool()), (Some(2.5), Some(false)));
    execute(&mut s, "tool.brush", &json!({"alphaRoundness": 100, "alphaContrast": 1})).unwrap();
    dab(&mut s, 200.0, 200.0);
    let narrow = red_width(&s, 200.0);
    assert!(narrow > 5 && narrow * 10 < full * 7, "half the stamp width: {narrow} of {full}");

    // Out-of-range values are clamped, not rejected
    let brush = execute(&mut s, "tool.brush", &json!({"alphaSizeX": 0, "alphaContrast": 99})).unwrap();
    assert_eq!((brush["alphaSizeX"].as_f64(), brush["alphaContrast"].as_f64()), (Some(5.0), Some(8.0)));
}

#[test]
fn brushes_saved_without_alpha_parameters_load_unchanged() {
    use texturecraft_engine::paint::{AlphaParams, BrushSettings};

    let mut saved = serde_json::to_value(BrushSettings::default()).unwrap();
    assert!(saved.as_object_mut().unwrap().remove("alpha_params").is_some());
    let loaded: BrushSettings = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(loaded, BrushSettings::default());

    saved["alpha_params"] = json!({"size_x": 0.5, "invert": true});
    let partial: BrushSettings = serde_json::from_value(saved).unwrap();
    assert_eq!(partial.alpha_params, AlphaParams { size_x: 0.5, invert: true, ..AlphaParams::default() });
}

#[test]
fn solo_keeps_the_document_source_for_clone_and_the_material_picker() {
    let mut s = clone_ready();
    let layer = s.selected_layer().unwrap();
    let empty = execute(&mut s, "layer.add.paint", &json!({})).unwrap()["layer"].as_u64().unwrap();
    execute(&mut s, "view.solo", &json!({"layer": empty})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer": layer.0})).unwrap();
    s.update();
    assert!(!red(color_at(&s, 160.0, 200.0)));

    let picked = s.color_pick(Vec2::new(160.0, 200.0), s.viewport).unwrap();
    assert!(red(picked[&Channel::BaseColor]));
    dab(&mut s, 240.0, 200.0);
    execute(&mut s, "view.solo", &json!({"layer": null})).unwrap();
    s.update();
    assert!(red(color_at(&s, 240.0, 200.0)));
}

fn layer_id(result: Value) -> u64 {
    result["layer"].as_u64().expect("the command returns the layer")
}

fn smudge_right(session: &mut Session, from_x: f32, to_x: f32) {
    select_smudge(session);
    let points: Vec<[f32; 2]> = (0..=(to_x - from_x) as i32).map(|step| [from_x + step as f32, 200.0]).collect();
    execute(session, "tool.stroke", &json!({"points": points})).unwrap();
}

fn select_smudge(session: &mut Session) {
    execute(session, "tool.smudge", &Value::Null).unwrap();
    execute(session, "tool.brush", &json!({"size": 10, "smudgeStrength": 100, "spacing": 5})).unwrap();
}

#[test]
fn smudge_on_a_multiply_layer_preserves_its_color() {
    let mut s = session();
    execute(&mut s, "layer.add.fill", &json!({"color": [1.0, 0.5, 0.1]})).unwrap();
    let multiply = layer_id(execute(&mut s, "layer.add.fill", &json!({"color": [1.0, 0.5, 0.1]})).unwrap());
    execute(&mut s, "layer.blend", &json!({"layer": multiply, "channel": "all", "mode": "multiply"})).unwrap();
    let copy = layer_id(execute(&mut s, "layer.duplicate", &json!({"layer": multiply})).unwrap());
    let flat = layer_id(execute(&mut s, "layer.flatten", &json!({"layer": copy})).unwrap());
    execute(&mut s, "layer.select", &json!({"layer": flat})).unwrap();
    s.update();
    let before = color_at(&s, 205.0, 200.0);

    smudge_right(&mut s, 170.0, 210.0);

    let after = color_at(&s, 205.0, 200.0);
    let hue = |v: [f32; 3]| v[1] / v[0].max(1e-4);
    assert!(hue(after) > hue(before) * 0.9, "a smudge across one flat color keeps the color, no red splotch: {before:?} -> {after:?}");
}

#[test]
fn smudge_on_a_pass_through_layer_drags_the_layers_below() {
    let mut s = session();
    paint_red(&mut s, 12.0);
    dab(&mut s, 170.0, 200.0);
    let below = color_at(&s, 205.0, 200.0);
    let top = layer_id(execute(&mut s, "layer.add.paint", &json!({})).unwrap());
    execute(&mut s, "layer.select", &json!({"layer": top})).unwrap();

    smudge_right(&mut s, 170.0, 210.0);

    let normal = color_at(&s, 205.0, 200.0);
    assert!((normal[0] - below[0]).abs() < 0.02, "an empty Normal layer drags nothing: {below:?} -> {normal:?}");

    execute(&mut s, "layer.blend", &json!({"layer": top, "channel": "all", "mode": "passthrough"})).unwrap();
    smudge_right(&mut s, 170.0, 210.0);

    let pass = color_at(&s, 205.0, 200.0);
    assert!(pass[0] - below[0] > 0.2 && pass[1] < below[1], "on Pass through the smudge drags the red below: {below:?} -> {pass:?}");
}

#[test]
fn smudge_on_an_instance_of_a_pass_through_layer_drags_the_layers_below() {
    let mut s = session();
    paint_red(&mut s, 12.0);
    dab(&mut s, 170.0, 200.0);
    let below = color_at(&s, 205.0, 200.0);
    let source = layer_id(execute(&mut s, "layer.add.paint", &json!({})).unwrap());
    execute(&mut s, "layer.blend", &json!({"layer": source, "channel": "all", "mode": "passthrough"})).unwrap();
    let instance = layer_id(execute(&mut s, "layer.instance", &json!({"layer": source})).unwrap());
    execute(&mut s, "layer.select", &json!({"layer": instance})).unwrap();

    smudge_right(&mut s, 170.0, 210.0);
    let pass = color_at(&s, 205.0, 200.0);
    assert!(pass[0] - below[0] > 0.2 && pass[1] < below[1], "the instance smudges like its Pass through source: {below:?} -> {pass:?}");
}

/// Greatest painted coverage for this layer and channel, or zero when empty.
fn layer_coverage(session: &Session, layer: LayerId, channel: Channel) -> f32 {
    let Some(image) = session.doc.pixels.layer(layer, channel) else { return 0.0 };

    let coverage_component = image.comps() - 1;
    let max_coverage = image
        .allocated()
        .filter_map(|(x, y)| image.tile(x, y))
        .flat_map(|tile| tile.chunks_exact(image.comps()).map(|texel| texel[coverage_component]))
        .max()
        .unwrap_or_default();
    texturecraft_engine::texel::from_u16(max_coverage)
}

#[test]
fn smudging_a_layer_leaves_its_unpainted_channels_unpainted() {
    let mut s = session();
    paint_red(&mut s, 12.0);
    let others: Vec<Channel> = s.doc.project.texture_sets[0].channels.iter().map(|(c, _)| *c).filter(|c| *c != Channel::BaseColor).collect();
    for c in &others {
        execute(&mut s, "tool.material", &json!({"channel": c.id(), "enabled": false})).unwrap();
    }
    dab(&mut s, 170.0, 200.0);
    let layer = s.selected_layer_id().unwrap();
    assert!(others.iter().all(|c| layer_coverage(&s, layer, *c) == 0.0), "setup: only base color painted");
    let before = color_at(&s, 205.0, 200.0);

    for c in &others {
        execute(&mut s, "tool.material", &json!({"channel": c.id(), "enabled": true})).unwrap();
    }
    select_smudge(&mut s);
    s.begin_stroke(Vec2::new(170.0, 200.0), s.viewport, 1.0).unwrap();
    for x in 171..=210 {
        s.continue_stroke(Vec2::new(x as f32, 200.0), 1.0);
    }

    s.update();
    let live = color_at(&s, 205.0, 200.0);
    let live_pixels = s.display_stroke_pixels(0, None).unwrap();
    assert!(others.iter().all(|&channel| live_pixels.layer(layer, channel).is_none()), "the live display creates no empty channel images");

    s.end_stroke().unwrap();
    s.update();
    let after = color_at(&s, 205.0, 200.0);
    assert!(after[0] - before[0] > 0.2, "the red is dragged: {before:?} -> {after:?}");
    assert!(live.iter().zip(after).all(|(preview, committed)| (preview - committed).abs() < 0.01), "preview matches commit: {live:?}, {after:?}");
    assert!(others.iter().all(|&channel| s.doc.pixels.layer(layer, channel).is_none()), "commit leaves the other channels absent");
}

#[test]
fn smudging_beneath_a_color_filter_moves_the_original_paint() {
    let mut session = session();
    paint_red(&mut session, 12.0);
    dab(&mut session, 170.0, 200.0);
    let filter = execute(&mut session, "effect.add.filter", &json!({"target": "content", "filter": "invert"})).unwrap();
    session.target = StackTarget::Effect(LayerId(filter["effect"].as_u64().unwrap()));
    session.update();
    let source = color_at(&session, 170.0, 200.0);
    let before = color_at(&session, 205.0, 200.0);

    smudge_right(&mut session, 170.0, 210.0);

    let after = color_at(&session, 205.0, 200.0);
    assert!(
        source[0] < before[0] && after[0] < before[0] && after[1] > before[1],
        "cyan should extend beneath the filter: {source:?}, {before:?} -> {after:?}"
    );
}

#[test]
fn an_empty_paint_sublayer_does_not_smudge_its_owners_paint() {
    let mut session = session();
    paint_red(&mut session, 12.0);
    dab(&mut session, 170.0, 200.0);
    let effect = execute(&mut session, "effect.add.paint", &json!({"target": "content"})).unwrap();
    let sublayer = LayerId(effect["effect"].as_u64().unwrap());
    session.target = StackTarget::Effect(sublayer);

    smudge_right(&mut session, 170.0, 210.0);

    assert_eq!(layer_coverage(&session, sublayer, Channel::BaseColor), 0.0, "the empty sublayer has nothing to move");
}

#[test]
fn a_channel_the_set_dropped_does_not_stop_a_pass_through_smudge() {
    let mut s = session();
    paint_red(&mut s, 12.0);
    dab(&mut s, 170.0, 200.0);
    let below = color_at(&s, 205.0, 200.0);
    let top = layer_id(execute(&mut s, "layer.add.paint", &json!({})).unwrap());
    execute(&mut s, "layer.select", &json!({"layer": top})).unwrap();

    // The layer keeps its roughness entry (Normal) after the set drops roughness
    execute(&mut s, "textureSet.channel.remove", &json!({"channel": "roughness"})).unwrap();
    execute(&mut s, "layer.blend", &json!({"layer": top, "channel": "all", "mode": "passthrough"})).unwrap();
    smudge_right(&mut s, 170.0, 210.0);
    let pass = color_at(&s, 205.0, 200.0);
    assert!(pass[0] - below[0] > 0.2 && pass[1] < below[1], "the smudge drags the red below: {below:?} -> {pass:?}");
}

#[test]
fn brush_controls_pick_returns_only_after_a_hit() {
    use texturecraft_engine::Tool;

    let mut s = session();
    for (command, previous) in [("tool.paint", Tool::Paint), ("tool.eraser", Tool::Eraser)] {
        execute(&mut s, command, &Value::Null).unwrap();
        execute(&mut s, "tool.colorPicker", &Value::Null).unwrap();
        assert!(execute(&mut s, "tool.click", &json!({"x": 0, "y": 0})).is_err());
        assert_eq!(s.tool.tool, Tool::ColorPicker);
        let armed = execute(&mut s, "tool.colorPicker", &Value::Null).unwrap();
        let picked = execute(&mut s, "tool.click", &json!({"x": 200, "y": 200, "expectedPickerActivation": armed["pickerActivation"]})).unwrap();
        assert!(picked["baseColor"].is_array());
        assert_eq!(s.tool.tool, previous);
        assert!(!s.stroke_active());
    }
}

#[test]
fn brush_controls_repeated_unguarded_picks_keep_sampling_without_painting() {
    let mut s = session();
    paint_red(&mut s, 12.0);
    let before = s.history_labels();
    let armed = execute(&mut s, "tool.colorPicker", &Value::Null).unwrap();
    let click = json!({"x": 200, "y": 200});

    let first = execute(&mut s, "tool.click", &click).unwrap();
    let retry = execute(&mut s, "tool.click", &click).unwrap();

    assert!(first["baseColor"].is_array());
    assert_eq!(retry, first);
    assert_eq!(s.tool.values[&Channel::BaseColor], color_at(&s, 200.0, 200.0));
    assert_eq!(s.history_labels(), before);
    assert!(s.doc.pixels.layers.is_empty());
    assert_eq!(execute(&mut s, "tool.state", &Value::Null).unwrap()["pickerActivation"], armed["pickerActivation"]);

    let guarded = json!({"x": 200, "y": 200, "expectedPickerActivation": armed["pickerActivation"]});
    assert_eq!(execute(&mut s, "tool.click", &guarded).unwrap(), first);
    assert_eq!(s.tool.tool, texturecraft_engine::Tool::Paint);
}

#[test]
fn brush_controls_scripted_strokes_cannot_consume_the_picker() {
    let mut s = session();
    paint_red(&mut s, 12.0);
    let picker = execute(&mut s, "tool.colorPicker", &Value::Null).unwrap();
    let armed = s.tool.clone();
    let selected = s.selected_layer();
    let before = color_at(&s, 200.0, 200.0);
    let history = s.history_labels();
    let revision = s.revision;
    for (command, points) in [("tool.stroke", json!([[200, 200], [220, 200]])), ("tool.strokeUv", json!([[0.5, 0.5], [0.6, 0.5]]))] {
        for _ in 0..2 {
            let error = execute(&mut s, command, &json!({"points": points})).unwrap_err();
            assert!(error.to_string().contains("tool.click"));
            assert_eq!(s.tool, armed);
            assert_eq!(s.selected_layer(), selected);
            assert_eq!(color_at(&s, 200.0, 200.0), before);
            assert!(s.doc.pixels.layers.is_empty());
            assert_eq!(s.history_labels(), history);
            assert_eq!(s.revision, revision);
            assert!(!s.stroke_active());
        }
    }

    let pick = json!({"expectedTool":"colorPicker", "expectedPickerActivation":picker["pickerActivation"], "x":200, "y":200});
    assert!(execute(&mut s, "tool.click", &pick).unwrap()["baseColor"].is_array());
    assert_eq!(s.tool.tool, texturecraft_engine::Tool::Paint);
    assert!(execute(&mut s, "tool.click", &pick).is_err());
    assert_eq!(s.history_labels(), history);
}

#[test]
fn brush_controls_a_retried_pick_cannot_edit_the_document() {
    let mut s = session();
    let pick = json!({"expectedTool": "colorPicker", "x": 200, "y": 200});
    let before = s.history_labels();
    execute(&mut s, "tool.colorPicker", &Value::Null).unwrap();
    let picked = execute(&mut s, "tool.click", &pick).unwrap();
    assert!(picked["baseColor"].is_array());

    assert!(execute(&mut s, "tool.click", &pick).is_err());
    for invalid in [Value::Null, json!(false), json!("unknown")] {
        assert!(execute(&mut s, "tool.click", &json!({"expectedTool": invalid, "x": 200, "y": 200})).is_err());
    }

    execute(&mut s, "tool.polygonFill", &Value::Null).unwrap();
    let box_pick = json!({"expectedTool": "colorPicker", "uv0": [0.0, 0.0], "uv1": [1.0, 1.0]});
    assert!(execute(&mut s, "tool.click", &box_pick).is_err());
    assert_eq!(s.history_labels(), before);

    execute(&mut s, "tool.colorPicker", &Value::Null).unwrap();
    assert!(execute(&mut s, "tool.click", &pick).unwrap()["baseColor"].is_array());
}

#[test]
fn brush_controls_a_delayed_pick_cannot_finish_another_activation() {
    let mut s = session();
    let first = execute(&mut s, "tool.colorPicker", &Value::Null).unwrap();
    let pick = |armed: &Value, x: i32| json!({"expectedTool": "colorPicker", "expectedPickerActivation": armed["pickerActivation"], "x": x, "y": x});
    execute(&mut s, "tool.click", &pick(&first, 200)).unwrap();
    execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();
    let next = execute(&mut s, "tool.select", &json!({"tool": "colorPicker"})).unwrap();
    let armed = s.tool.clone();

    assert!(execute(&mut s, "tool.click", &pick(&first, 200)).is_err());
    assert_eq!(s.tool, armed);
    assert!(next["pickerActivation"].is_string());
    assert_eq!(execute(&mut s, "tool.state", &Value::Null).unwrap()["pickerActivation"], next["pickerActivation"]);

    assert!(execute(&mut s, "tool.click", &pick(&next, 0)).is_err());
    assert!(execute(&mut s, "tool.click", &pick(&next, 200)).unwrap()["baseColor"].is_array());
    assert!(execute(&mut s, "tool.state", &Value::Null).unwrap().get("pickerActivation").is_none());
    assert_eq!(s.tool.tool, texturecraft_engine::Tool::Paint);
}

#[test]
fn brush_controls_rearming_the_picker_invalidates_previous_clicks() {
    let mut s = session();
    let first = execute(&mut s, "tool.colorPicker", &Value::Null).unwrap();
    let next = execute(&mut s, "tool.colorPicker", &Value::Null).unwrap();
    for invalid in [first["pickerActivation"].clone(), Value::Null, json!(false), json!("")] {
        assert!(execute(&mut s, "tool.click", &json!({"expectedPickerActivation": invalid, "x": 200, "y": 200})).is_err());
    }
    let click = json!({"expectedPickerActivation": next["pickerActivation"], "x": 200, "y": 200});
    let mut other = session();
    execute(&mut other, "tool.colorPicker", &Value::Null).unwrap();
    assert!(execute(&mut other, "tool.click", &click).is_err());
    execute(&mut s, "tool.click", &click).unwrap();
    let history = s.history_labels();
    assert!(execute(&mut s, "tool.click", &click).is_err());
    assert_eq!(s.history_labels(), history);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn brush_controls_curved_presets_survive_rename_and_skip_legacy_readers() {
    use texturecraft_engine::brush_preset_cmds::UserBrush;
    use texturecraft_engine::paint::BrushSettings;

    let folder = tempfile::tempdir().unwrap();
    let library = folder.path().join("brushes");
    let mut s = session();
    assert!(s.load_brush_presets(library.clone()).is_empty());
    execute(&mut s, "brush.preset.store", &json!({"name": "Straight"})).unwrap();
    let linear = std::fs::read(library.join("Straight.tcbrush")).unwrap();
    assert!(serde_json::from_slice::<UserBrush>(&linear).is_ok());

    execute(&mut s, "tool.brush", &json!({"pressureCurve": "softEnds", "flow": 35})).unwrap();
    execute(&mut s, "brush.preset.store", &json!({"name": "Curve"})).unwrap();
    let loose = library.join("Loose.tcbrush");
    let exported = folder.path().join("Exported.tcbrush");
    execute(&mut s, "brush.preset.save", &json!({"path": loose})).unwrap();
    execute(&mut s, "brush.preset.export", &json!({"name": "Curve", "path": exported})).unwrap();
    let mut fresh = session();
    for file in [library.join("Curve.tcbrush"), loose, exported] {
        let bytes = std::fs::read(&file).unwrap();
        assert!(serde_json::from_slice::<UserBrush>(&bytes).is_err());
        assert!(serde_json::from_slice::<BrushSettings>(&bytes).is_err());
        execute(&mut fresh, "brush.preset.load", &json!({"path": file})).unwrap();
        assert_eq!(fresh.tool.brush.flow, s.tool.brush.flow);
        assert_ne!(fresh.tool.brush.pressure_curve, s.tool.brush.pressure_curve);
    }
    assert!(fresh.load_brush_presets(library.clone()).is_empty());
    execute(&mut fresh, "brush.preset.rename", &json!({"name": "Curve", "to": "Renamed"})).unwrap();
    assert!(fresh.load_brush_presets(library).is_empty());
    for name in ["Renamed", "Loose"] {
        let applied = execute(&mut fresh, "brush.preset.apply", &json!({"preset": name})).unwrap();
        assert_eq!(applied["pressureCurve"], "softEnds");
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn brush_controls_recover_a_curved_export_shadowed_by_a_legacy_preset() {
    let folder = tempfile::tempdir().unwrap();
    let library = folder.path();
    let curved = library.join("Z-export.tcbrush");
    let linear = library.join("Ink.tcbrush");
    let mut source = session();
    execute(&mut source, "tool.brush", &json!({"pressureCurve": "softEnds"})).unwrap();
    execute(&mut source, "brush.preset.store", &json!({"name": "Ink"})).unwrap();
    execute(&mut source, "brush.preset.export", &json!({"name": "Ink", "path": curved})).unwrap();
    let exported = std::fs::read(&curved).unwrap();

    // Earlier readers skip the wrapper and can store a second Ink without a curve.
    let mut old = serde_json::to_value(texturecraft_engine::paint::BrushSettings::default()).unwrap();
    old.as_object_mut().unwrap().remove("pressure_curve");
    let legacy = serde_json::to_vec(&json!({"name": "Ink", "brush": old})).unwrap();
    std::fs::write(&linear, &legacy).unwrap();

    let mut current = session();
    let warnings = current.load_brush_presets(library.to_owned());
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("Ink.tcbrush") && warnings[0].contains("Z-export.tcbrush"));
    assert!(!warnings[0].contains(library.to_string_lossy().as_ref()));
    assert_eq!(std::fs::read(&curved).unwrap(), exported);
    assert_eq!(std::fs::read(&linear).unwrap(), legacy);
    let apply = |s: &mut Session, name: &str| execute(s, "brush.preset.apply", &json!({"preset": name})).unwrap()["pressureCurve"].clone();
    assert_eq!(apply(&mut current, "Ink"), "linear");

    execute(&mut current, "brush.preset.rename", &json!({"name":"Ink", "to":"Straight ink"})).unwrap();
    assert!(current.load_brush_presets(library.to_owned()).is_empty());
    assert_eq!(apply(&mut current, "Ink"), "softEnds");
    assert_eq!(apply(&mut current, "Straight ink"), "linear");
    assert_eq!(std::fs::read(&curved).unwrap(), exported);
}

#[test]
fn brush_controls_curves_scale_size_above_the_minimum() {
    use texturecraft_engine::paint::BrushSettings;

    let mut s = session();
    for (curve, expected) in [("linear", 0.4), ("softStart", 0.25), ("softEnds", 0.325)] {
        let reply = execute(&mut s, "tool.brush", &json!({"pressureCurve": curve, "minSize": 20})).unwrap();
        assert_eq!(reply["pressureCurve"], curve);
        let brush = &s.tool.brush;
        assert!((brush.pressure_size(0.25) - expected).abs() < 1e-6);
        assert!((brush.uv_stamp_radius(0.25) - brush.size * 2.0 * expected).abs() < 1e-6);
        assert_eq!(brush.pressure_size(-1.0), 0.2);
        assert_eq!(brush.pressure_size(2.0), 1.0);
    }
    let mut saved = serde_json::to_value(&s.tool.brush).unwrap();
    let restored: BrushSettings = serde_json::from_value(saved.clone()).unwrap();
    assert_eq!(restored, s.tool.brush);
    saved.as_object_mut().unwrap().remove("pressure_curve");
    let legacy: BrushSettings = serde_json::from_value(saved).unwrap();
    assert!((legacy.pressure_size(0.25) - 0.4).abs() < 1e-6);
    assert!(execute(&mut s, "tool.brush", &json!({"pressureCurve": "unknown", "minSize": 70})).is_err());
    assert_eq!(s.tool.brush, restored);
    execute(&mut s, "tool.brush", &json!({"sizePressure": false})).unwrap();
    assert_eq!(s.tool.brush.pressure_size(0.25), 1.0);
}
