//! Hide/ignore excluded geometry (`viewport.hideExcludedGeometry`, Alt+H): the mesh parts the
//! geometry mask of the selected layer or of a folder holding it excludes stop catching the
//! cursor and the brush.

use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, LayerId};
use texturecraft_engine::geom::glam::{Vec2, Vec3};
use texturecraft_engine::texel::TileImage;
use texturecraft_engine::{Session, execute};

/// A part in front that the layer's geometry mask excludes: switched on, picks and strokes reach the part behind; off, the front part catches them again
#[test]
fn hiding_excluded_geometry_paints_through_to_the_part_behind() {
    // The same triangle twice, a unit apart in depth, as two parts of one texture set with their own UVs
    let obj = "o Near\nv 0 0 0.5\nv 1 0 0.5\nv 0 1 0.5\nvt 0 0\nvt 0.5 0\nvt 0 0.5\nf 1/1 2/2 3/3\n\
               o Far\nv 0 0 -0.5\nv 1 0 -0.5\nv 0 1 -0.5\nvt 0.5 0.5\nvt 1 0.5\nvt 0.5 1\nf 4/4 5/5 6/6\n";
    let mut s = Session::from_mesh_bytes("parts.obj", obj.as_bytes(), 256, "parts").unwrap();
    s.viewport = Vec2::new(400.0, 400.0);

    // Looking down -Z, so Near (triangle 0) covers Far (triangle 1)
    (s.camera.yaw, s.camera.pitch) = (0.0, 0.0);
    let (lo, hi) = s.mesh.bounds();
    s.camera.frame(lo, hi);
    let n = s.camera.project(Vec3::new(0.25, 0.25, 0.0), 1.0).unwrap();
    let point = Vec2::new((n.x + 1.0) * 200.0, (1.0 - n.y) * 200.0);
    assert_eq!(s.pick(point, s.viewport).unwrap().tri, 0, "Near covers Far");

    let layer = LayerId(execute(&mut s, "layer.add.paint", &Value::Null).unwrap()["layer"].as_u64().unwrap());
    execute(&mut s, "layer.set", &json!({"layer": layer.0, "geometryMask": ["Far"]})).unwrap();
    assert_eq!(execute(&mut s, "viewport.hideExcludedGeometry", &Value::Null).unwrap(), json!({"on": true}));
    let hit = s.pick(point, s.viewport).unwrap();
    assert_eq!(hit.tri, 1, "the excluded part no longer catches the cursor");

    execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();
    execute(&mut s, "tool.brush", &json!({"size": 5, "hardness": 100})).unwrap();
    execute(&mut s, "tool.stroke", &json!({"points": [[point.x, point.y], [point.x + 2.0, point.y]]})).unwrap();
    s.update();
    let (w, h) = s.caches[0].size;
    let far = s.caches[0].composite.value(Channel::BaseColor, (hit.uv.x * w as f32) as u32, (hit.uv.y * h as f32) as u32);
    assert!(far[0] > 0.85 && far[1] < 0.15, "the stroke reached the part behind: {far:?}");

    execute(&mut s, "viewport.hideExcludedGeometry", &json!({"on": false})).unwrap();
    assert_eq!(s.pick(point, s.viewport).unwrap().tri, 0, "off: the part in front catches the cursor again");

    // A layer without its own mask, in a folder whose geometry mask shows on Far only
    let inner = execute(&mut s, "layer.add.paint", &Value::Null).unwrap()["layer"].clone();
    let folder = execute(&mut s, "layer.group", &json!({"layer": inner})).unwrap()["layer"].clone();
    execute(&mut s, "layer.set", &json!({"layer": folder, "geometryMask": ["Far"]})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer": inner})).unwrap();
    execute(&mut s, "viewport.hideExcludedGeometry", &json!({"on": true})).unwrap();
    assert_eq!(s.pick(point, s.viewport).unwrap().tri, 1, "the folder's geometry mask hides Near for the layer inside it");
}

/// Near (z 0.5) in front of Far (z -0.5), two parts of one texture set, listed in this order or reversed
fn parts_obj(far_first: bool) -> String {
    let near = ("Near", 0.5, ["0 0", "0.5 0", "0 0.5"]);
    let far = ("Far", -0.5, ["0.5 0.5", "1 0.5", "0.5 1"]);
    let order = if far_first { [far, near] } else { [near, far] };
    let mut obj = String::new();
    for (n, (name, z, uvs)) in order.into_iter().enumerate() {
        obj += &format!("o {name}\nv 0 0 {z}\nv 1 0 {z}\nv 0 1 {z}\n");
        uvs.iter().for_each(|uv| obj += &format!("vt {uv}\n"));
        obj += &format!("f {a}/{a} {b}/{b} {c}/{c}\n", a = n * 3 + 1, b = n * 3 + 2, c = n * 3 + 3);
    }
    obj
}

/// A session over [`parts_obj`] looking down -Z, with the screen point over the triangles and a layer that shows on Far only
fn parts_session(far_first: bool) -> (Session, Vec2) {
    let mut s = Session::from_mesh_bytes("parts.obj", parts_obj(far_first).as_bytes(), 256, "parts").unwrap();
    s.viewport = Vec2::new(400.0, 400.0);
    (s.camera.yaw, s.camera.pitch) = (0.0, 0.0);
    let (lo, hi) = s.mesh.bounds();
    s.camera.frame(lo, hi);
    let n = s.camera.project(Vec3::new(0.25, 0.25, 0.0), 1.0).unwrap();
    let layer = execute(&mut s, "layer.add.paint", &Value::Null).unwrap()["layer"].clone();
    execute(&mut s, "layer.set", &json!({"layer": layer, "geometryMask": ["Far"]})).unwrap();
    (s, Vec2::new((n.x + 1.0) * 200.0, (1.0 - n.y) * 200.0))
}

/// The Render and Bake views draw the excluded part, so a focus pick there (`everyPart`) reaches the part in front; the default pick goes through it
#[test]
fn focus_pick_reaches_the_excluded_part_only_when_the_view_draws_it() {
    let (mut s, point) = parts_session(false);
    execute(&mut s, "viewport.hideExcludedGeometry", &json!({"on": true})).unwrap();
    let focus = |s: &mut Session, params: Value| {
        let mut params = params;
        params["x"] = json!(point.x);
        params["y"] = json!(point.y);
        execute(s, "viewport.focusAt", &params).unwrap()["focusDistance"].as_f64().unwrap()
    };

    let through = focus(&mut s, json!({}));
    let near = focus(&mut s, json!({"everyPart": true}));
    assert!(near < through - 0.5, "the focus lands on Near ({near}) in front of Far ({through})");
}

#[test]
fn generator_pick_reaches_the_excluded_part_only_when_the_view_draws_it() {
    let (mut s, point) = parts_session(false);
    execute(&mut s, "mask.add.black", &Value::Null).unwrap();
    let effect = execute(&mut s, "effect.add.generator", &json!({"generator": "3dDistance"})).unwrap()["effect"].clone();
    execute(&mut s, "viewport.hideExcludedGeometry", &json!({"on": true})).unwrap();
    let pick = |s: &mut Session, every_part: bool| {
        execute(s, "effect.generator.pickPoint", &json!({"effect": effect, "x": point.x, "y": point.y, "everyPart": every_part})).unwrap()["point"][2]
            .as_f64()
            .unwrap()
    };

    assert!(pick(&mut s, true) > pick(&mut s, false) + 0.5, "Near has a larger Z coordinate than Far");
}

fn coverage_at(image: &TileImage, uv: Vec2) -> u16 {
    let x = (uv.x * image.width() as f32) as u32;
    let y = (uv.y * image.height() as f32) as u32;
    image.get(x, y)[image.comps() - 1]
}

#[test]
fn non_occluded_box_fill_skips_excluded_parts_on_the_layer_and_quick_mask() {
    for quick_mask in [false, true] {
        let (mut s, point) = parts_session(false);
        let near = s.pick(point, s.viewport).unwrap().uv;
        execute(&mut s, "viewport.hideExcludedGeometry", &json!({"on": true})).unwrap();
        let far = s.pick(point, s.viewport).unwrap().uv;
        execute(&mut s, "tool.polygonFill", &Value::Null).unwrap();
        execute(&mut s, "tool.fillSelection", &json!({"visibleOnly": false, "hitTest": "intersection"})).unwrap();
        execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();
        if quick_mask {
            execute(&mut s, "viewport.quickMask", &json!({"enabled": true})).unwrap();
            execute(&mut s, "viewport.quickMask.edit", &json!({"editing": true})).unwrap();
        }

        assert_eq!(s.polygon_fill_box(Vec2::ZERO, s.viewport, s.viewport).unwrap(), 1);
        let image = if quick_mask {
            s.quick_mask_image(0, s.caches[0].size)
        } else {
            s.doc.pixels.layer(s.selected_layer().unwrap(), Channel::BaseColor).unwrap().clone()
        };
        assert_eq!(coverage_at(&image, near), 0, "Near remains unpainted with quick mask {quick_mask}");
        assert!(coverage_at(&image, far) > 0, "Far is filled with quick mask {quick_mask}");
    }
}

#[test]
fn a_mesh_fill_click_leaves_excluded_triangles_unpainted_in_the_3d_view() {
    let obj = "o Shown\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 0.5 0\nvt 0 0.5\nf 1/1 2/2 3/3\n\
               o Hidden\nv 1 1 0\nvt 0.5 0.5\nvt 1 0.5\nvt 0.5 1\nf 2/4 4/5 3/6\n";
    let mut session = Session::from_mesh_bytes("connected-parts.obj", obj.as_bytes(), 128, "parts").unwrap();
    session.viewport = Vec2::new(400.0, 400.0);
    (session.camera.yaw, session.camera.pitch) = (0.0, 0.0);
    let (low, high) = session.mesh.bounds();
    session.camera.frame(low, high);
    let projected = session.camera.project(Vec3::new(0.25, 0.25, 0.0), 1.0).unwrap();
    let point = Vec2::new(projected.x + 1.0, 1.0 - projected.y) * session.viewport * 0.5;
    let layer = execute(&mut session, "layer.add.paint", &Value::Null).unwrap()["layer"].clone();
    execute(&mut session, "layer.set", &json!({"layer": layer, "geometryMask": ["Shown"]})).unwrap();
    execute(&mut session, "viewport.hideExcludedGeometry", &json!({"on": true})).unwrap();
    execute(&mut session, "tool.polygonFill", &Value::Null).unwrap();
    execute(&mut session, "tool.fillMode", &json!({"mode": "mesh"})).unwrap();

    let hit = session.pick(point, session.viewport).unwrap();
    assert_eq!(session.polygon_fill(point, session.viewport).unwrap(), 1);
    assert_eq!(session.polygon_fill_uv(hit.uv).unwrap(), 2, "the UV view still fills the whole connected mesh");
}

#[test]
fn a_visible_box_fill_reselects_the_same_box_when_hidden_parts_change() {
    let (mut s, point) = parts_session(false);
    let near = s.pick(point, s.viewport).unwrap().uv;
    let view = s.viewport;
    let layer = s.selected_layer().unwrap();
    execute(&mut s, "tool.polygonFill", &Value::Null).unwrap();
    execute(&mut s, "tool.fillSelection", &json!({"visibleOnly": true, "hitTest": "intersection"})).unwrap();
    execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();
    let (low, high) = (point - Vec2::splat(3.0), point + Vec2::splat(3.0));

    assert_eq!(s.drag_polygon_fill_box(low, high, view).unwrap(), 1);
    assert!(coverage_at(s.doc.pixels.layer(layer, Channel::BaseColor).unwrap(), near) > 0, "Near fills first");
    execute(&mut s, "viewport.hideExcludedGeometry", &json!({"on": true})).unwrap();
    let far = s.pick(point, view).unwrap().uv;
    assert_eq!(s.drag_polygon_fill_box(low, high, view).unwrap(), 1);
    assert_eq!(s.end_polygon_fill_box(), 1);
    let image = s.doc.pixels.layer(layer, Channel::BaseColor).unwrap();
    assert_eq!(coverage_at(image, near), 0, "the previous preview of Near was replaced");
    assert!(coverage_at(image, far) > 0, "Far fills with the same box after hiding Near");
}

/// A stored path keeps its excluded part by name, so a reimport that lists the parts in another order still paints through the same part
#[test]
fn a_stored_path_keeps_its_hidden_part_when_a_reimport_reorders_the_parts() {
    use texturecraft_engine::core::{Channel, LayerId};
    use texturecraft_engine::formats::MeshFile;

    let (mut s, point) = parts_session(false);
    execute(&mut s, "viewport.hideExcludedGeometry", &json!({"on": true})).unwrap();
    execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();
    execute(&mut s, "tool.brush", &json!({"size": 5, "hardness": 100})).unwrap();
    let far_uv = s.pick(point, s.viewport).unwrap().uv;
    let near_uv = s.pick_with(point, s.viewport, false).unwrap().uv;
    let report = execute(&mut s, "tool.path", &json!({"points": [[point.x, point.y], [point.x + 2.0, point.y]], "commit": true})).unwrap();
    let effect = LayerId(report["committed"]["effect"].as_u64().unwrap());

    s.reimport_mesh(Some(MeshFile { name: "parts.obj".into(), bytes: parts_obj(true).into_bytes(), warnings: Vec::new() }), false).unwrap();
    assert_eq!(s.mesh.submeshes[0].name, "Far", "the reimported mesh lists Far first");

    // Repaint the stored path in green from its stored view
    execute(&mut s, "path.edit", &json!({"effect": effect.0, "index": 0})).unwrap();
    execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [0.0, 1.0, 0.0]})).unwrap();
    assert!(s.path_live().unwrap());
    s.update();
    let (w, h) = s.caches[0].size;
    let green_at = |uv: Vec2| {
        let c = s.caches[0].composite.value(Channel::BaseColor, (uv.x * w as f32) as u32, (uv.y * h as f32) as u32);
        c[1] > 0.85 && c[0] < 0.15
    };
    assert!(green_at(far_uv), "the repaint still goes through Near to Far");
    assert!(!green_at(near_uv), "Near stays unpainted");
}

/// A new path's draft follows Alt+H like its overlay and picks do: after the toggle flips while the draft is open, points picked again land on the other part and the preview paints through to it, and the commit paints the same part as the preview (front to back, and back to front; as a preview first, and as a direct commit)
#[test]
fn a_path_draft_follows_the_hidden_parts_and_commits_what_it_previews() {
    for (hide_first, preview_before_commit) in [(false, true), (true, true), (false, false), (true, false)] {
        let (mut s, point) = parts_session(false);
        let near = s.pick(point, s.viewport).unwrap().uv;
        execute(&mut s, "viewport.hideExcludedGeometry", &json!({"on": true})).unwrap();
        let far = s.pick(point, s.viewport).unwrap().uv;
        execute(&mut s, "viewport.hideExcludedGeometry", &json!({"on": hide_first})).unwrap();
        execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();
        execute(&mut s, "tool.brush", &json!({"size": 5, "hardness": 100})).unwrap();

        // The path's own sublayer is read, because the geometry mask hides Near in the composite
        let points = json!({"points": [[point.x, point.y], [point.x + 2.0, point.y]]});
        let draft = execute(&mut s, "tool.path", &points).unwrap();
        let effect = LayerId(draft["editing"]["effect"].as_u64().unwrap());
        let (first, second) = if hide_first { (far, near) } else { (near, far) };
        let painted = |s: &Session, effect: LayerId, uv: Vec2| s.doc.pixels.layer(effect, Channel::BaseColor).is_some_and(|image| coverage_at(image, uv) > 0);
        assert!(painted(&s, effect, first) && !painted(&s, effect, second), "the draft first paints the part that shows (hide first: {hide_first})");

        // Flip the toggle while the draft is open, then pick the same screen points again
        execute(&mut s, "viewport.hideExcludedGeometry", &Value::Null).unwrap();
        let committed = if preview_before_commit {
            execute(&mut s, "tool.path", &points).unwrap();
            assert!(painted(&s, effect, second) && !painted(&s, effect, first), "the preview retargets to the part that shows now (hide first: {hide_first})");
            execute(&mut s, "tool.path", &json!({"commit": true})).unwrap()
        } else {
            execute(&mut s, "tool.path", &json!({"points": points["points"], "commit": true})).unwrap()
        };
        let effect = LayerId(committed["committed"]["effect"].as_u64().unwrap());
        assert!(
            painted(&s, effect, second) && !painted(&s, effect, first),
            "the commit paints the part that shows now (hide first: {hide_first}, preview first: {preview_before_commit})"
        );
    }
}
