//! Hide/ignore excluded geometry (`viewport.hideExcludedGeometry`, Alt+H): the mesh parts the
//! geometry mask of the selected layer or of a folder holding it excludes stop catching the
//! cursor and the brush.

use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, LayerId};
use texturecraft_engine::geom::glam::{Vec2, Vec3};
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
