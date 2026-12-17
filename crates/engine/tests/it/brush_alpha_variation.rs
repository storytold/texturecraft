//! A brush whose alpha varies along the stroke (`tool.brush {alphaVariation}`): strokes take the listed alphas in the 3D and the 2D view, not the brush's own alpha

use serde_json::{Value, json};
use texturecraft_engine::core::Channel;
use texturecraft_engine::geom::glam::Vec2;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

const SET: u32 = 256;

fn session(brush: Value) -> Session {
    let mut s = Session::new_project("t", primitives::sphere(1.0, 48, 24), "builtin:sphere", None, SET).unwrap();
    s.viewport = Vec2::new(400.0, 400.0);
    s.camera.yaw = 0.0;
    s.camera.pitch = 0.0;
    s.update();
    execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();
    execute(&mut s, "tool.brush", &json!({"size": 20, "hardness": 100, "spacing": 300})).unwrap();
    execute(&mut s, "tool.brush", &brush).unwrap();
    s
}

/// The texels a stroke painted red
fn painted(s: &mut Session) -> Vec<bool> {
    s.update();
    (0..SET * SET).map(|i| s.caches[0].composite.value(Channel::BaseColor, i % SET, i / SET)[1] < 0.5).collect()
}

fn stroke_3d(brush: Value) -> Vec<bool> {
    let mut s = session(brush);
    execute(&mut s, "tool.stroke", &json!({"points": [[120, 200], [280, 200]]})).unwrap();
    painted(&mut s)
}

fn stroke_uv(brush: Value) -> Vec<bool> {
    let mut s = session(brush);
    execute(&mut s, "tool.strokeUv", &json!({"points": [[0.2, 0.5], [0.8, 0.5]]})).unwrap();
    painted(&mut s)
}

fn varying(order: &str, shapes: &[&str]) -> Value {
    let alphas: Vec<Value> = shapes.iter().map(|shape| json!({"shape": shape})).collect();
    json!({"alpha": "round", "alphaVariation": {"order": order, "alphas": alphas}})
}

#[test]
fn a_stroke_takes_the_listed_alpha_instead_of_the_brush_alpha() {
    for stroke in [stroke_3d, stroke_uv] {
        let star = stroke(json!({"alpha": "star"}));
        let round = stroke(json!({"alpha": "round"}));
        assert_ne!(star, round, "the two alphas paint apart");
        assert!(star.iter().any(|&texel| texel));

        assert_eq!(stroke(varying("inOrderPerStroke", &["Star"])), star, "a list of one paints as that alpha");
        assert_eq!(stroke(varying("single", &["Star"])), round, "Single keeps the brush's own alpha");
    }
}

#[test]
fn per_stamp_orders_change_the_alpha_from_stamp_to_stamp() {
    for stroke in [stroke_3d, stroke_uv] {
        let mixed = stroke(varying("inOrderPerStamp", &["Star", "Square"]));
        assert_ne!(mixed, stroke(json!({"alpha": "round"})), "not the brush's own alpha");
        assert_ne!(mixed, stroke(json!({"alpha": "star"})), "not the star alone");
        assert_ne!(mixed, stroke(json!({"alpha": "square"})), "not the square alone");
    }
}

#[test]
fn the_variation_round_trips_and_refuses_what_it_cannot_paint() {
    let mut s = session(json!({}));
    let variation = json!({"order": "randomPerStamp", "alphas": [{"shape": "Star"}, {"library": "ring"}], "seed": 3});
    let state = execute(&mut s, "tool.brush", &json!({"alphaVariation": variation})).unwrap();
    assert_eq!(state["alphaVariation"], variation);

    for refused in [
        json!({"alphas": [{"image": "missing.png"}]}),
        json!({"alphas": [{"library": "no such alpha"}]}),
        json!({"alphas": vec![json!({"shape": "Star"}); 9]}),
        json!({"order": "sometimes"}),
    ] {
        assert!(execute(&mut s, "tool.brush", &json!({"alphaVariation": refused})).is_err(), "{refused}");
    }
    assert_eq!(execute(&mut s, "tool.brush", &json!({})).unwrap()["alphaVariation"], variation, "a refusal changes nothing");
}

#[test]
fn a_partial_variation_keeps_the_fields_it_leaves_out() {
    let mut s = session(json!({}));
    execute(&mut s, "tool.brush", &json!({"alphaVariation": {"order": "inOrderPerStamp", "alphas": [{"shape": "Star"}, {"shape": "Square"}]}})).unwrap();
    let state = execute(&mut s, "tool.brush", &json!({"alphaVariation": {"seed": 4}})).unwrap();
    assert_eq!(
        state["alphaVariation"],
        json!({"order": "inOrderPerStamp", "alphas": [{"shape": "Star"}, {"shape": "Square"}], "seed": 4}),
        "a new seed keeps the order and the list"
    );
}

fn white_png() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 255, 255, 255]));
    let mut bytes = Vec::new();
    image.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
    bytes
}

#[test]
fn removing_unused_resources_keeps_a_varied_alpha_image() {
    let mut s = session(json!({}));
    let [varied, unused] = ["varied.png", "unused.png"].map(|name| s.import_resource_bytes(name, white_png()).unwrap());
    execute(&mut s, "tool.brush", &json!({"alphaVariation": {"order": "inOrderPerStamp", "alphas": [{"image": varied}]}})).unwrap();

    let reply = execute(&mut s, "file.removeUnused", &Value::Null).unwrap();

    assert_eq!(reply["removed"], json!([unused]));
}

#[test]
fn a_listed_image_removed_later_still_lets_the_variation_change() {
    let mut s = session(json!({}));
    let varied = s.import_resource_bytes("varied.png", white_png()).unwrap();
    execute(&mut s, "tool.brush", &json!({"alphaVariation": {"order": "inOrderPerStamp", "alphas": [{"image": varied}]}})).unwrap();
    execute(&mut s, "resource.remove", &json!({"name": varied})).unwrap();

    let state = execute(&mut s, "tool.brush", &json!({"alphaVariation": {"seed": 5}})).unwrap();

    assert_eq!(state["alphaVariation"]["seed"], json!(5));
    assert!(
        execute(&mut s, "tool.brush", &json!({"alphaVariation": {"alphas": [{"image": "missing.png"}]}})).is_err(),
        "a newly listed missing image is still refused"
    );
}

#[test]
fn listed_shapes_take_the_names_the_brush_alpha_takes() {
    let mut s = session(json!({}));

    let state = execute(&mut s, "tool.brush", &json!({"alphaVariation": {"alphas": [{"shape": "star"}, {"shape": "Square"}]}})).unwrap();

    assert_eq!(state["alphaVariation"]["alphas"], json!([{"shape": "Star"}, {"shape": "Square"}]));
}
