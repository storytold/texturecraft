//! Clone, smudge, image and library alphas and the quick mask, driven through engine commands the way
//! agents paint.

use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, LayerId};
use texturecraft_engine::geom::glam::Vec2;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, StackTarget, StrokeHold, execute};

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
fn a_resumed_stroke_continues_from_where_the_last_one_ended() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    dab(&mut s, 150.0, 200.0);

    assert!(!red(color_at(&s, 200.0, 200.0)), "the last stroke is a single dab");

    execute(&mut s, "tool.stroke", &json!({"points": [[250.0, 200.0]], "resume": true})).unwrap();

    assert!(red(color_at(&s, 200.0, 200.0)), "paint runs from where the last stroke ended to the new point");
    assert_eq!(s.stroke_hold, StrokeHold::default(), "the held keys of a command last for its stroke");
}

#[test]
fn a_scripted_click_does_not_inherit_the_viewports_hold_keys() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    dab(&mut s, 150.0, 200.0);

    s.stroke_hold = StrokeHold { resume: true, ..Default::default() };
    execute(&mut s, "tool.click", &json!({"x": 250, "y": 200})).unwrap();
    assert!(red(color_at(&s, 250.0, 200.0)), "a scripted click makes a dab");
    assert!(!red(color_at(&s, 200.0, 200.0)), "the held Resume shortcut did not connect the dabs");
    assert!(s.stroke_hold.resume, "the viewport can still use its held key");

    let stencil = flat_stencil(&mut s, [0, 0, 0, 255]);
    execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();
    s.stroke_hold = StrokeHold { ignore_stencil: true, ..Default::default() };
    execute(&mut s, "tool.click", &json!({"x": 200, "y": 200})).unwrap();
    assert!(!red(color_at(&s, 200.0, 200.0)), "the scripted click used its stencil");
    assert!(s.stroke_hold.ignore_stencil, "the viewport still owns the Ignore stencil key");
}

#[test]
fn a_stroke_that_leaves_the_mesh_is_resumed_from_its_last_point_on_the_mesh() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    dab(&mut s, 150.0, 200.0);
    execute(&mut s, "tool.stroke", &json!({"points": [[250.0, 150.0], [395.0, 10.0]]})).unwrap();

    execute(&mut s, "tool.stroke", &json!({"points": [[250.0, 250.0]], "resume": true})).unwrap();

    assert!(red(color_at(&s, 250.0, 200.0)), "paint runs on from where the stroke left the mesh");
    assert!(!red(color_at(&s, 200.0, 225.0)), "not from the stroke before it");
}

#[test]
fn a_stroke_is_not_resumed_when_the_model_hides_where_the_last_one_ended() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    dab(&mut s, 200.0, 200.0);

    // Seen from the other side, the saved end is behind the ball: its pixel shows the far side
    s.camera.yaw = std::f32::consts::PI;
    s.update();
    execute(&mut s, "tool.stroke", &json!({"points": [[260.0, 200.0]], "resume": true})).unwrap();

    assert!(red(color_at(&s, 260.0, 200.0)), "the stroke paints where the pointer is");
    assert!(!red(color_at(&s, 200.0, 200.0)), "it does not run in from the hidden end, over the surface in front of it");
}

#[test]
fn a_stroke_is_not_resumed_from_an_end_outside_the_viewport() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    dab(&mut s, 270.0, 200.0);
    s.stroke_hold = StrokeHold { resume: true, ..Default::default() };

    // In a narrower view the saved end is still on the front of the ball, but right of the view
    let narrow = Vec2::new(100.0, 400.0);
    s.begin_stroke(Vec2::new(50.0, 200.0), narrow, 1.0).unwrap();
    s.end_stroke().unwrap();
    s.update();

    assert!(!red(color_at(&s, 235.0, 200.0)), "no paint runs in from the end that was out of view");
}

/// Base color of the composite at texture coordinates `uv`
fn color_at_uv(s: &Session, uv: [f32; 2]) -> [f32; 3] {
    s.caches[0].composite.value(Channel::BaseColor, (uv[0] * RES) as u32, (uv[1] * RES) as u32)
}

#[test]
fn a_resumed_stroke_in_the_2d_view_continues_from_where_the_last_one_ended() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    execute(&mut s, "tool.strokeUv", &json!({"points": [[0.2, 0.5]]})).unwrap();

    assert!(!red(color_at_uv(&s, [0.35, 0.5])), "the last stroke is a single dab");

    execute(&mut s, "tool.strokeUv", &json!({"points": [[0.5, 0.5]], "resume": true})).unwrap();

    assert!(red(color_at_uv(&s, [0.35, 0.5])), "paint runs from where the last stroke ended to the new point");
}

/// A stencil of one flat color, as an imported image resource
fn flat_stencil(s: &mut Session, rgba: [u8; 4]) -> String {
    let mut png = Vec::new();
    image::RgbaImage::from_fn(8, 8, |_, _| image::Rgba(rgba)).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    s.import_resource_bytes("stencil.png", png).unwrap()
}

#[test]
fn the_projection_tool_paints_through_its_stencil_while_the_stencil_is_ignored() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    let stencil = flat_stencil(&mut s, [255, 0, 0, 255]);
    execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();
    execute(&mut s, "tool.projection", &Value::Null).unwrap();

    execute(&mut s, "tool.stroke", &json!({"points": [[200.0, 200.0]], "ignoreStencil": true})).unwrap();

    assert!(red(color_at(&s, 200.0, 200.0)), "the stencil image is projected");
}

#[test]
fn an_ignored_stencil_does_not_shape_the_stroke() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    let stencil = flat_stencil(&mut s, [0, 0, 0, 255]);
    execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();

    dab(&mut s, 200.0, 200.0);

    assert!(!red(color_at(&s, 200.0, 200.0)), "a black stencil lets no paint through");

    execute(&mut s, "tool.stroke", &json!({"points": [[200.0, 200.0]], "ignoreStencil": true})).unwrap();

    assert!(red(color_at(&s, 200.0, 200.0)), "the stroke paints as if there were no stencil");
}

#[test]
fn the_ignore_stencil_key_pressed_or_released_during_a_stroke_shapes_the_rest_of_it() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    let stencil = flat_stencil(&mut s, [0, 0, 0, 255]);
    execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();
    let ignore_stencil = StrokeHold { ignore_stencil: true, ..Default::default() };
    let at = |x: f32| Vec2::new(x, 200.0);

    // Held, released, then held again in one stroke
    s.stroke_hold = ignore_stencil;
    s.begin_stroke(at(120.0), s.viewport, 1.0).unwrap();
    s.continue_stroke(at(140.0), 1.0);
    s.stroke_hold = StrokeHold::default();
    s.continue_stroke(at(200.0), 1.0);
    s.continue_stroke(at(250.0), 1.0);
    s.stroke_hold = ignore_stencil;
    s.continue_stroke(at(290.0), 1.0);
    s.end_stroke().unwrap();
    s.update();

    assert!(red(color_at(&s, 125.0, 200.0)), "painted while the key was held");
    assert!(!red(color_at(&s, 200.0, 200.0)), "the black stencil shapes the part painted after the key was released");
    assert!(red(color_at(&s, 285.0, 200.0)), "painted after the key was pressed again");

    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();

    assert!(!red(color_at(&s, 125.0, 200.0)) && !red(color_at(&s, 285.0, 200.0)), "one undo takes back the whole stroke");
}

#[test]
fn the_stroke_opacity_applies_once_where_the_parts_on_either_side_of_the_ignore_stencil_key_overlap() {
    let paint = |switch: bool| {
        let mut s = session();
        paint_red(&mut s, 6.0);
        execute(&mut s, "tool.brush", &json!({"opacity": 50})).unwrap();
        let stencil = flat_stencil(&mut s, [255, 255, 255, 255]);
        execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();

        // The white stencil lets everything through, so the switch alone must not change the paint
        s.begin_stroke(Vec2::new(180.0, 200.0), s.viewport, 1.0).unwrap();
        s.continue_stroke(Vec2::new(200.0, 200.0), 1.0);
        s.stroke_hold.ignore_stencil = switch;
        s.continue_stroke(Vec2::new(220.0, 200.0), 1.0);
        s.end_stroke().unwrap();
        s.update();
        s
    };
    let (one_part, two_parts) = (paint(false), paint(true));

    for x in [185.0, 200.0, 205.0, 215.0] {
        let (once, switched) = (color_at(&one_part, x, 200.0), color_at(&two_parts, x, 200.0));
        assert!(once[0] > 0.0 && once[0] < 0.9, "half opacity at {x}: {once:?}");
        assert!(once.iter().zip(switched).all(|(a, b)| (a - b).abs() < 0.002), "at {x}: {switched:?} painted as {once:?}");
    }
}

#[test]
fn a_smudge_keeps_dragging_the_paint_it_carried_when_the_ignore_stencil_key_changes_mid_stroke() {
    let smudge = |switch: bool| {
        let mut s = session();
        paint_red(&mut s, 24.0);
        dab(&mut s, 160.0, 200.0);
        let stencil = flat_stencil(&mut s, [255, 255, 255, 255]);
        execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();
        execute(&mut s, "tool.smudge", &Value::Null).unwrap();
        execute(&mut s, "tool.brush", &json!({"size": 10, "smudgeStrength": 100, "spacing": 5})).unwrap();

        // The white stencil lets everything through, so the switch alone must not change what the stroke drags
        s.begin_stroke(Vec2::new(160.0, 200.0), s.viewport, 1.0).unwrap();
        for x in (162..=200).step_by(2) {
            s.continue_stroke(Vec2::new(x as f32, 200.0), 1.0);
        }
        s.stroke_hold.ignore_stencil = switch;
        for x in (202..=260).step_by(2) {
            s.continue_stroke(Vec2::new(x as f32, 200.0), 1.0);
        }
        s.end_stroke().unwrap();
        s.update();
        s
    };
    let (one_part, two_parts) = (smudge(false), smudge(true));

    for x in [205.0, 215.0, 230.0] {
        let (once, switched) = (color_at(&one_part, x, 200.0), color_at(&two_parts, x, 200.0));
        assert!(once[0] - once[1] > 0.1, "the stroke drags red to {x}: {once:?}");
        assert!(once.iter().zip(switched).all(|(a, b)| (a - b).abs() < 0.02), "at {x}: {switched:?} smudged as {once:?}");
    }
}

#[test]
fn a_stroke_the_stencil_kept_out_until_the_key_was_pressed_leaves_no_undo_step_when_nothing_followed() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    let stencil = flat_stencil(&mut s, [0, 0, 0, 255]);
    execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();
    let history = s.history_labels();

    s.begin_stroke(Vec2::new(180.0, 200.0), s.viewport, 1.0).unwrap();
    s.continue_stroke(Vec2::new(200.0, 200.0), 1.0);
    s.stroke_hold = StrokeHold { ignore_stencil: true, ..Default::default() };
    s.continue_stroke(Vec2::new(200.0, 200.0), 1.0);
    s.end_stroke().unwrap();

    assert_eq!(s.history_labels(), history, "the black stencil let nothing through and nothing was painted after the key");
}

#[test]
fn a_layer_added_during_a_stroke_that_settles_without_paint_stays() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    let stencil = flat_stencil(&mut s, [0, 0, 0, 255]);
    execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();
    let layers = s.doc.project.layers.len();

    s.begin_stroke(Vec2::new(180.0, 200.0), s.viewport, 1.0).unwrap();
    s.continue_stroke(Vec2::new(200.0, 200.0), 1.0);
    execute(&mut s, "layer.add.fill", &Value::Null).unwrap();
    s.stroke_hold = StrokeHold { ignore_stencil: true, ..Default::default() };
    s.continue_stroke(Vec2::new(200.0, 200.0), 1.0);
    s.end_stroke().unwrap();

    assert_eq!(s.doc.project.layers.len(), layers + 1, "the stroke did not take the new layer back with it");

    execute(&mut s, "edit.undo", &Value::Null).unwrap();

    assert_eq!(s.doc.project.layers.len(), layers, "the layer's own undo step is still there");
}

#[test]
fn a_fill_of_the_same_layer_survives_an_empty_stencil_stroke() {
    for fill_after_settling in [false, true] {
        let mut s = session();
        execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
        let layer = s.selected_layer().unwrap();
        paint_red(&mut s, 6.0);
        let stencil = flat_stencil(&mut s, [0, 0, 0, 255]);
        execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();
        let history = s.history_labels().len();
        let end = Vec2::new(200.0, 200.0);
        let uv = s.pick(Vec2::new(250.0, 200.0), s.viewport).unwrap().uv;
        s.begin_stroke(Vec2::new(180.0, 200.0), s.viewport, 1.0).unwrap();
        s.continue_stroke(end, 1.0);

        if !fill_after_settling {
            assert!(s.polygon_fill_uv(uv).unwrap() > 0);
        }
        s.stroke_hold = StrokeHold { ignore_stencil: true, ..Default::default() };
        s.continue_stroke(end, 1.0);
        if fill_after_settling {
            assert!(s.polygon_fill_uv(uv).unwrap() > 0);
        }
        assert!(layer_coverage(&s, layer, Channel::BaseColor) > 0.5, "the empty preview kept the fill");
        s.end_stroke().unwrap();
        assert!(layer_coverage(&s, layer, Channel::BaseColor) > 0.5, "the empty commit kept the fill");
        assert_eq!(s.history_labels().len(), history + 1, "only the fill adds an undo step");

        execute(&mut s, "edit.undo", &Value::Null).unwrap();
        assert_eq!(layer_coverage(&s, layer, Channel::BaseColor), 0.0, "the fill can still be undone");
    }
}

#[test]
fn a_same_layer_fill_keeps_its_pixels_and_undo_after_a_nonempty_stencil_stroke() {
    for fill_after_settling in [false, true] {
        let mut s = session();
        execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
        let layer = s.selected_layer().unwrap();
        paint_red(&mut s, 6.0);
        let stencil = flat_stencil(&mut s, [255; 4]);
        execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();
        let history = s.history_labels().len();
        let stroke_end = Vec2::new(200.0, 200.0);
        let fill = s.pick(Vec2::new(250.0, 200.0), s.viewport).unwrap().uv;
        let is_blue = |s: &Session| {
            let [r, _, b] = color_at_uv(s, fill.to_array());
            b > 0.85 && r < 0.15
        };

        s.begin_stroke(Vec2::new(180.0, 200.0), s.viewport, 1.0).unwrap();
        s.continue_stroke(stroke_end, 1.0);
        if fill_after_settling {
            s.stroke_hold.ignore_stencil = true;
            s.continue_stroke(stroke_end, 1.0);
            assert!(layer_coverage(&s, layer, Channel::BaseColor) > 0.5, "the white stencil already settled paint");
        }

        execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [0.0, 0.0, 1.0]})).unwrap();
        assert!(s.polygon_fill_uv(fill).unwrap() > 0);
        s.stroke_hold.ignore_stencil = true;
        s.continue_stroke(stroke_end, 1.0);
        s.end_stroke().unwrap();
        s.update();

        assert!(is_blue(&s), "the fill outside the brush stroke survived (after settling: {fill_after_settling})");
        assert!(red(color_at(&s, 190.0, 200.0)), "the stencil stroke also survived");
        assert_eq!(s.history_labels().len(), history + 2, "the stroke and fill each get an undo step");

        execute(&mut s, "edit.undo", &Value::Null).unwrap();
        s.update();
        assert!(!is_blue(&s), "the first undo removes the fill");
        assert!(red(color_at(&s, 190.0, 200.0)), "the earlier stroke remains");
        execute(&mut s, "edit.undo", &Value::Null).unwrap();
        assert_eq!(layer_coverage(&s, layer, Channel::BaseColor), 0.0, "the second undo removes the stroke");
    }
}

#[test]
fn a_flatten_during_a_stencil_stroke_keeps_its_pixels_and_undo() {
    for flatten_after_settling in [false, true] {
        let mut s = session();
        execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
        let layer = s.selected_layer().unwrap();

        // Blue paint in a content effect, away from the stroke: flattening bakes it into the layer's own pixels
        execute(&mut s, "effect.add.paint", &json!({"target": "content"})).unwrap();
        paint_red(&mut s, 6.0);
        execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [0.0, 0.0, 1.0]})).unwrap();
        dab(&mut s, 250.0, 200.0);
        execute(&mut s, "layer.select", &json!({"layer": layer.0})).unwrap();
        s.target = StackTarget::Content;
        paint_red(&mut s, 6.0);
        let stencil = flat_stencil(&mut s, [255; 4]);
        execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();
        let history = s.history_labels().len();
        let is_blue = |s: &Session| {
            let [r, _, b] = color_at(s, 250.0, 200.0);
            b > 0.85 && r < 0.15
        };
        assert!(is_blue(&s), "the blue paint shows");
        assert_eq!(layer_coverage(&s, layer, Channel::BaseColor), 0.0, "the blue paint is in the effect, not in the layer");

        let end = Vec2::new(200.0, 200.0);
        s.begin_stroke(Vec2::new(180.0, 200.0), s.viewport, 1.0).unwrap();
        s.continue_stroke(end, 1.0);
        let flatten = |s: &mut Session| {
            execute(s, "layer.flatten", &json!({"layer": layer.0})).unwrap();
            s.update();
        };
        if !flatten_after_settling {
            flatten(&mut s);
        }
        s.stroke_hold = StrokeHold { ignore_stencil: true, ..Default::default() };
        s.continue_stroke(end, 1.0);
        if flatten_after_settling {
            assert!(layer_coverage(&s, layer, Channel::BaseColor) > 0.5, "the white stencil already settled paint");
            flatten(&mut s);
        }
        s.end_stroke().unwrap();
        s.update();

        assert!(is_blue(&s), "the flattened paint survived (after settling: {flatten_after_settling})");
        assert!(red(color_at(&s, 190.0, 200.0)), "the stroke is painted (after settling: {flatten_after_settling})");
        assert_eq!(s.history_labels().len(), history + 2, "the flatten and the stroke each get an undo step");

        execute(&mut s, "edit.undo", &Value::Null).unwrap();
        s.update();
        assert_eq!(red(color_at(&s, 190.0, 200.0)), flatten_after_settling, "the newest step is undone first");
        execute(&mut s, "edit.undo", &Value::Null).unwrap();
        s.update();
        assert!(is_blue(&s), "the effect's paint is back");
        assert!(!red(color_at(&s, 190.0, 200.0)), "the stroke is gone");
        assert_eq!(layer_coverage(&s, layer, Channel::BaseColor), 0.0, "both undos leave the layer as it was");
    }
}

#[test]
fn a_flatten_of_a_masked_layer_during_a_stencil_stroke_keeps_its_pixels_and_undo() {
    for flatten_after_settling in [false, true] {
        let mut s = session();
        execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
        let layer = s.selected_layer().unwrap();

        // Blue paint in the layer's own pixels at 250 and 280, and a mask that hides the one at 250
        execute(&mut s, "tool.paint", &Value::Null).unwrap();
        execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [0.0, 0.0, 1.0]})).unwrap();
        execute(&mut s, "tool.brush", &json!({"size": 8, "hardness": 90})).unwrap();
        dab(&mut s, 250.0, 200.0);
        dab(&mut s, 280.0, 200.0);
        execute(&mut s, "mask.add.white", &json!({"layer": layer.0})).unwrap();
        s.target = StackTarget::Mask;
        s.tool.mask_value = 0.0;
        execute(&mut s, "tool.brush", &json!({"size": 16})).unwrap();
        dab(&mut s, 250.0, 200.0);
        s.target = StackTarget::Content;
        paint_red(&mut s, 6.0);
        let stencil = flat_stencil(&mut s, [255; 4]);
        execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();
        let history = s.history_labels().len();
        let is_blue = |s: &Session, x: f32| {
            let [r, _, b] = color_at(s, x, 200.0);
            b > 0.85 && r < 0.15
        };
        assert!(is_blue(&s, 280.0) && !is_blue(&s, 250.0), "the mask hides the paint at 250");
        assert!(layer_coverage_at(&s, layer, 250.0, 200.0) > 0.5, "the layer still holds that paint");

        let end = Vec2::new(200.0, 200.0);
        s.begin_stroke(Vec2::new(180.0, 200.0), s.viewport, 1.0).unwrap();
        s.continue_stroke(end, 1.0);
        let flatten = |s: &mut Session| {
            execute(s, "layer.flatten", &json!({"layer": layer.0})).unwrap();
            s.update();
        };
        if !flatten_after_settling {
            flatten(&mut s);
        }
        s.stroke_hold = StrokeHold { ignore_stencil: true, ..Default::default() };
        s.continue_stroke(end, 1.0);
        if flatten_after_settling {
            assert!(layer_coverage(&s, layer, Channel::BaseColor) > 0.5, "the white stencil already settled paint");
            flatten(&mut s);
        }
        s.end_stroke().unwrap();
        s.update();

        let tag = format!("(after settling: {flatten_after_settling})");
        assert!(s.doc.project.layer(layer).unwrap().mask.is_none(), "the flatten baked the mask {tag}");
        assert!(is_blue(&s, 280.0), "the flattened paint survived {tag}");
        assert!(!is_blue(&s, 250.0), "the stroke did not put the paint back that the mask hid {tag}");
        assert_eq!(layer_coverage_at(&s, layer, 250.0, 200.0), 0.0, "the layer's pixels are the flattened ones {tag}");
        assert!(red(color_at(&s, 190.0, 200.0)), "the stroke is painted {tag}");
        assert_eq!(s.history_labels().len(), history + 2, "the flatten and the stroke each get an undo step {tag}");

        execute(&mut s, "edit.undo", &Value::Null).unwrap();
        s.update();
        assert_eq!(red(color_at(&s, 190.0, 200.0)), flatten_after_settling, "the newest step is undone first {tag}");
        assert_eq!(s.doc.project.layer(layer).unwrap().mask.is_some(), flatten_after_settling, "the mask is back only once the flatten is undone {tag}");
        execute(&mut s, "edit.undo", &Value::Null).unwrap();
        s.update();
        assert!(s.doc.project.layer(layer).unwrap().mask.is_some(), "the mask is back {tag}");
        assert!(is_blue(&s, 280.0) && !is_blue(&s, 250.0), "the layer looks as it did before {tag}");
        assert!(layer_coverage_at(&s, layer, 250.0, 200.0) > 0.5, "the paint the mask hid is back in the layer {tag}");
        assert!(!red(color_at(&s, 190.0, 200.0)), "the stroke is gone {tag}");
    }
}

#[test]
fn a_smudge_part_the_stencil_keeps_out_leaves_the_paint_the_parts_before_it_carried() {
    let smudge = |blocked_part: bool| {
        let mut s = session();
        paint_red(&mut s, 24.0);
        dab(&mut s, 160.0, 200.0);
        execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [0.0, 0.0, 1.0]})).unwrap();
        execute(&mut s, "tool.brush", &json!({"size": 60})).unwrap();
        dab(&mut s, 280.0, 200.0);

        // A Pass through layer smudges what lies below it, which a stroke can carry across stencil switches
        let top = layer_id(execute(&mut s, "layer.add.paint", &json!({})).unwrap());
        execute(&mut s, "layer.blend", &json!({"layer": top, "channel": "all", "mode": "passthrough"})).unwrap();
        execute(&mut s, "layer.select", &json!({"layer": top})).unwrap();
        let stencil = flat_stencil(&mut s, [0, 0, 0, 255]);
        execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();
        select_smudge(&mut s);

        // Held: the stroke drags the red dab to the right
        s.stroke_hold.ignore_stencil = true;
        s.begin_stroke(Vec2::new(160.0, 200.0), s.viewport, 1.0).unwrap();
        for x in (162..=200).step_by(2) {
            s.continue_stroke(Vec2::new(x as f32, 200.0), 1.0);
        }

        // Released: the black stencil keeps out a pass that drags the blue dab back over the red smear
        if blocked_part {
            s.stroke_hold.ignore_stencil = false;
            for x in (202..=300).step_by(2).chain((170..=298).rev().step_by(2)) {
                s.continue_stroke(Vec2::new(x as f32, 200.0), 1.0);
            }
        }
        s.end_stroke().unwrap();
        s.update();
        s
    };
    let (held_only, with_blocked_part) = (smudge(false), smudge(true));

    for x in [175.0, 185.0, 195.0] {
        let (held, blocked) = (color_at(&held_only, x, 200.0), color_at(&with_blocked_part, x, 200.0));
        assert!(red(held), "the held part dragged red to {x}: {held:?}");
        assert!(held.iter().zip(blocked).all(|(a, b)| (a - b).abs() < 0.02), "at {x}: {blocked:?} instead of {held:?}");
    }
}

/// Coverage of `layer`'s own base color paint under a viewport point
fn layer_coverage_at(s: &Session, layer: LayerId, x: f32, y: f32) -> f32 {
    let hit = s.pick(Vec2::new(x, y), s.viewport).unwrap();
    let Some(image) = s.doc.pixels.layer(layer, Channel::BaseColor) else { return 0.0 };
    texturecraft_engine::texel::from_u16(image.get((hit.uv.x * RES) as u32, (hit.uv.y * RES) as u32)[image.comps() - 1])
}

/// A new paint layer with a red brush and a white stencil
fn stencil_layer() -> (Session, LayerId) {
    let mut s = session();
    execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
    let layer = s.selected_layer().unwrap();
    paint_red(&mut s, 6.0);
    let stencil = flat_stencil(&mut s, [255; 4]);
    execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();
    (s, layer)
}

/// A red stroke on `layer` of [`stencil_layer`]: painted from 180 to 200, the stencil key switched (the paint so far shows in
/// the layer), then painted on to 230 (not in the layer until the stroke ends)
fn stroke_past_a_stencil_switch(s: &mut Session, layer: LayerId) {
    s.begin_stroke(Vec2::new(180.0, 200.0), s.viewport, 1.0).unwrap();
    s.continue_stroke(Vec2::new(200.0, 200.0), 1.0);
    s.stroke_hold.ignore_stencil = true;
    s.continue_stroke(Vec2::new(230.0, 200.0), 1.0);
    assert!(layer_coverage_at(s, layer, 190.0, 200.0) > 0.5, "the part before the switch shows in the layer");
}

#[test]
fn an_edit_during_a_stencil_stroke_comes_after_the_stroke_in_the_undo_history() {
    let (mut s, layer) = stencil_layer();
    stroke_past_a_stencil_switch(&mut s, layer);
    let (layers, history) = (s.doc.project.layers.len(), s.history_labels().len());

    execute(&mut s, "layer.add.fill", &Value::Null).unwrap();
    s.end_stroke().unwrap();
    assert_eq!(s.history_labels().len(), history + 2, "the stroke and the new layer each get an undo step");

    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    s.update();

    assert_eq!(s.doc.project.layers.len(), layers, "two undos take back the new layer");
    assert!(!red(color_at(&s, 190.0, 200.0)), "and the stroke, none of its paint left behind");
}

#[test]
fn a_layer_duplicated_during_a_stencil_stroke_copies_the_whole_stroke() {
    let (mut s, layer) = stencil_layer();
    stroke_past_a_stencil_switch(&mut s, layer);

    let copy = LayerId(execute(&mut s, "layer.duplicate", &json!({"layer": layer.0})).unwrap()["layer"].as_u64().unwrap());

    for x in [190.0, 225.0] {
        assert!(layer_coverage_at(&s, copy, x, 200.0) > 0.5, "the copy has the stroke's paint at {x}");
    }
}

#[test]
fn flattening_instances_during_a_stencil_stroke_bakes_the_whole_stroke() {
    // The instance exists before the stroke: the flatten is the first edit the stroke meets
    let (mut s, layer) = stencil_layer();
    let instance = LayerId(execute(&mut s, "layer.instance", &json!({"layer": layer.0, "ts": 0})).unwrap()["layer"].as_u64().unwrap());
    execute(&mut s, "layer.select", &json!({"layer": layer.0})).unwrap();
    let history = s.history_labels().len();
    stroke_past_a_stencil_switch(&mut s, layer);

    execute(&mut s, "layer.flattenInstances", &json!({"layer": layer.0})).unwrap();

    for x in [190.0, 225.0] {
        assert!(layer_coverage_at(&s, instance, x, 200.0) > 0.5, "the flattened instance has the stroke's paint at {x}");
        assert!(layer_coverage_at(&s, layer, x, 200.0) > 0.5, "the source keeps the stroke's paint at {x}");
    }
    assert_eq!(s.history_labels().len(), history + 2, "the stroke and the flatten each get an undo step");
}

#[test]
fn a_mask_stroke_ends_at_the_stencil_key_when_its_mask_was_replaced_during_the_stroke() {
    let mut s = session();
    execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
    let layer = s.selected_layer().unwrap();
    s.target = StackTarget::Mask;
    paint_red(&mut s, 6.0);
    dab(&mut s, 250.0, 200.0);
    execute(&mut s, "mask.copy", &json!({"layer": layer.0})).unwrap();
    let stencil = flat_stencil(&mut s, [255; 4]);
    execute(&mut s, "tool.stencil", &json!({"image": stencil})).unwrap();

    s.begin_stroke(Vec2::new(180.0, 200.0), s.viewport, 1.0).unwrap();
    s.continue_stroke(Vec2::new(200.0, 200.0), 1.0);
    execute(&mut s, "mask.paste", &json!({"layer": layer.0})).unwrap();
    let pasted = s.doc.project.layer(layer).unwrap().mask.as_ref().unwrap().effects[0].id;
    let pasted_paint = s.doc.pixels.masks.get(&pasted).cloned();
    s.stroke_hold.ignore_stencil = true;
    s.continue_stroke(Vec2::new(230.0, 200.0), 1.0);

    assert!(!s.stroke_active(), "settling would put the replaced mask's paint back");
    assert!(s.log.entries().iter().any(|entry| entry.message.starts_with("The stroke ended at the stencil key")), "the log says why the stroke ended");
    assert_eq!(s.doc.pixels.masks.get(&pasted), pasted_paint.as_ref(), "the pasted mask keeps its paint");
}

#[test]
fn a_layer_added_during_a_cancelled_stroke_stays() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    let layers = s.doc.project.layers.len();

    s.begin_stroke(Vec2::new(180.0, 200.0), s.viewport, 1.0).unwrap();
    s.continue_stroke(Vec2::new(200.0, 200.0), 1.0);
    execute(&mut s, "layer.add.fill", &Value::Null).unwrap();
    s.cancel_stroke();

    assert_eq!(s.doc.project.layers.len(), layers + 1, "Esc did not take the new layer back with the stroke");
}

#[test]
fn a_brush_setting_changed_during_the_first_mask_stroke_does_not_keep_its_mask_when_the_stroke_is_cancelled() {
    let mut s = session();
    execute(&mut s, "layer.add.paint", &Value::Null).unwrap();
    s.target = StackTarget::Mask;
    let layer = s.selected_layer().unwrap();
    assert!(s.doc.project.layer(layer).unwrap().mask.is_none());

    // The stroke creates the mask it paints on; a tool setting is not an edit of the document
    s.begin_stroke(Vec2::new(180.0, 200.0), s.viewport, 1.0).unwrap();
    assert!(s.doc.project.layer(layer).unwrap().mask.is_some());
    execute(&mut s, "tool.brush", &json!({"size": 12})).unwrap();
    s.cancel_stroke();

    assert!(s.doc.project.layer(layer).unwrap().mask.is_none(), "the cancelled stroke took back the mask it created");
}

#[test]
fn undoing_a_stroke_keeps_a_layer_added_while_it_was_painted() {
    let mut s = session();
    paint_red(&mut s, 6.0);
    let layers = s.doc.project.layers.len();

    s.begin_stroke(Vec2::new(180.0, 200.0), s.viewport, 1.0).unwrap();
    s.continue_stroke(Vec2::new(200.0, 200.0), 1.0);
    execute(&mut s, "layer.add.fill", &Value::Null).unwrap();
    s.end_stroke().unwrap();

    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert_eq!(s.doc.project.layers.len(), layers + 1, "undoing the stroke left the new layer in place");

    execute(&mut s, "edit.undo", &Value::Null).unwrap();
    assert_eq!(s.doc.project.layers.len(), layers, "and its own undo step removes it");
}

#[test]
fn the_symmetry_and_lazy_mouse_toggles_switch_the_brush() {
    let mut s = session();
    let brush = json!({"symmetryOn": false, "symmetryX": false, "symmetryY": false, "symmetryZ": false, "symmetryRadial": 0, "lazy": 0});
    execute(&mut s, "tool.brush", &brush).unwrap();

    execute(&mut s, "tool.toggleSymmetry", &Value::Null).unwrap();

    assert!(s.tool.brush.symmetry.any() && s.tool.brush.symmetry.x, "with nothing set it mirrors on X");

    execute(&mut s, "tool.toggleSymmetry", &Value::Null).unwrap();

    assert!(!s.tool.brush.symmetry.any() && s.tool.brush.symmetry.x, "off keeps the axes");

    execute(&mut s, "tool.toggleLazyMouse", &Value::Null).unwrap();

    assert!(s.tool.brush.lazy > 0.0);

    execute(&mut s, "tool.toggleLazyMouse", &Value::Null).unwrap();

    assert_eq!(s.tool.brush.lazy, 0.0);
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
