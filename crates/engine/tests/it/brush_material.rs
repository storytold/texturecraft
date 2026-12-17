//! A simple shelf material can be the brush's material (`tool.material {material}`): no layer, and the
//! next stroke paints it. Shelf drops place new layers with `below` and `top`.

use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, LayerId};
use texturecraft_engine::geom::glam::Vec2;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::materials::{MATERIALS, brush_values};
use texturecraft_engine::{Session, execute};

fn session() -> Session {
    let mut s = Session::new_project("t", primitives::sphere(1.0, 48, 24), "builtin:sphere", None, 256).unwrap();
    s.viewport = Vec2::new(400.0, 400.0);
    s.camera.yaw = 0.0;
    s.camera.pitch = 0.0;
    s.update();
    s
}

fn stack(s: &Session) -> Vec<LayerId> {
    s.doc.project.texture_set(0).unwrap().stack.clone()
}

#[test]
fn every_simple_material_has_brush_values_and_no_smart_material_has() {
    for material in MATERIALS {
        let values = brush_values(material.id);
        assert_eq!(values.is_some(), !material.smart, "{}", material.id);
        if let Some(values) = values {
            let channels: Vec<Channel> = values.iter().map(|(channel, _)| *channel).collect();
            for channel in [Channel::BaseColor, Channel::Metallic, Channel::Roughness] {
                assert!(channels.contains(&channel), "{} has no {channel:?}", material.id);
            }
        }
    }
    assert!(brush_values("nope").is_none());
}

#[test]
fn a_material_set_on_the_brush_adds_no_layer_and_no_history() {
    let mut s = session();
    let (layers, history) = (stack(&s), s.history_labels());

    execute(&mut s, "tool.material", &json!({"material": "copper_hammered"})).unwrap();

    assert_eq!(stack(&s), layers);
    assert_eq!(s.history_labels(), history);
    for (channel, value) in brush_values("copper_hammered").unwrap() {
        assert_eq!(s.tool.values[&channel], value, "{channel:?}");
    }
    assert!(s.tool.values[&Channel::Height][0] < 0.0, "the material's height comes along");
    assert!(s.tool.enabled.contains(&Channel::Roughness), "the channel toggles stay as they were");
}

#[test]
fn a_material_without_height_resets_the_height_of_the_previous_one() {
    let mut s = session();
    execute(&mut s, "tool.material", &json!({"material": "copper_hammered"})).unwrap();
    assert!(s.tool.values[&Channel::Height][0] < 0.0);

    execute(&mut s, "tool.material", &json!({"material": "copper"})).unwrap();

    assert_eq!(s.tool.values[&Channel::Height], Channel::Height.default_value());
}

#[test]
fn a_smart_material_or_an_unknown_one_cannot_be_the_brush_material() {
    let mut s = session();
    let before = s.tool.values.clone();

    for id in ["iron_rusted", "nope"] {
        assert!(execute(&mut s, "tool.material", &json!({"material": id})).is_err(), "{id}");
    }
    assert_eq!(s.tool.values, before);
}

/// Texel of the sphere point under screen position `(x, y)`
fn texel(s: &Session, x: f32, y: f32) -> (u32, u32) {
    let hit = s.pick(Vec2::new(x, y), s.viewport).unwrap();
    ((hit.uv.x * 256.0) as u32, (hit.uv.y * 256.0) as u32)
}

/// A session with `material` as the brush material, brush `size` (0..100), the stroke along y = 200 over `xs`
fn painted(material: &str, size: u32, xs: [f32; 2]) -> Session {
    let mut s = session();
    paint(&mut s, material, size, xs);
    s
}

fn paint(s: &mut Session, material: &str, size: u32, xs: [f32; 2]) {
    execute(s, "tool.material", &json!({"material": material})).unwrap();
    execute(s, "tool.brush", &json!({"size": size, "hardness": 100})).unwrap();
    execute(s, "tool.stroke", &json!({"points": [[xs[0], 200], [xs[1], 200]]})).unwrap();
    s.update();
}

/// What a fill layer of `material` (projection scale `scale`) shows over the sphere
fn fill_of(material: &str, scale: f32) -> Session {
    let mut s = session();
    let layer = LayerId(execute(&mut s, "material.apply", &json!({"material": material})).unwrap()["layer"].as_u64().unwrap());
    execute(&mut s, "layer.fill.projection", &json!({"layer": layer.0, "projection": "triplanar", "scale": scale})).unwrap();
    s.update();
    s
}

fn at(s: &Session, channel: Channel, (x, y): (u32, u32)) -> f32 {
    s.caches[0].composite.value(channel, x, y)[0]
}

#[test]
fn a_stroke_after_picking_a_material_paints_its_pattern_like_a_fill_of_it() {
    // Brush size 40 is the pattern's natural size: the same as a fill layer with the material
    let (stroke, fill) = (painted("cobblestone", 40, [150.0, 250.0]), fill_of("cobblestone", 1.0));
    let samples: Vec<f32> = (0..24).map(|i| 170.0 + 3.0 * i as f32).collect();

    let mut colours = Vec::new();
    for x in samples {
        let texel = texel(&stroke, x, 200.0);
        for channel in [Channel::BaseColor, Channel::Roughness, Channel::Height] {
            let (painted, expected) = (at(&stroke, channel, texel), at(&fill, channel, texel));
            assert!((painted - expected).abs() < 0.02, "{channel:?} at x = {x}: {painted} vs {expected}");
        }
        colours.push(at(&stroke, Channel::BaseColor, texel));
    }
    let (low, high) = colours.iter().fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(*v), high.max(*v)));
    assert!(high - low > 0.05, "the colour varies along the stroke: {colours:?}");
}

#[test]
fn overlapping_strokes_agree_where_they_overlap() {
    let mut s = painted("cobblestone", 40, [150.0, 215.0]);
    let samples: Vec<(u32, u32)> = (0..8).map(|i| texel(&s, 190.0 + 3.0 * i as f32, 200.0)).collect();
    let first: Vec<f32> = samples.iter().map(|t| at(&s, Channel::BaseColor, *t)).collect();

    paint(&mut s, "cobblestone", 40, [185.0, 250.0]);

    for (i, t) in samples.iter().enumerate() {
        assert!((at(&s, Channel::BaseColor, *t) - first[i]).abs() < 0.005, "sample {i}");
    }
}

#[test]
fn the_pattern_follows_the_brush_size() {
    // A quarter of the natural brush size is a pattern four times as fine
    let (stroke, fill) = (painted("cobblestone", 10, [194.0, 206.0]), fill_of("cobblestone", 4.0));
    let natural = fill_of("cobblestone", 1.0);
    let (mut fine, mut coarse) = (0.0_f32, 0.0_f32);
    for x in [197.0, 199.0, 201.0, 203.0] {
        let texel = texel(&stroke, x, 200.0);
        let painted = at(&stroke, Channel::BaseColor, texel);
        fine = fine.max((painted - at(&fill, Channel::BaseColor, texel)).abs());
        coarse = coarse.max((painted - at(&natural, Channel::BaseColor, texel)).abs());
    }
    assert!(fine < 0.02, "matches the pattern at 4x: {fine}");
    assert!(coarse > 0.02, "differs from the natural size: {coarse}");
}

#[test]
fn editing_a_brush_value_ends_the_pattern() {
    let mut s = session();
    execute(&mut s, "tool.material", &json!({"material": "cobblestone"})).unwrap();
    assert_eq!(s.tool.material.as_deref(), Some("cobblestone"));

    execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();

    assert_eq!(s.tool.material, None);
}

/// Add copper with `place` params (above, below, top, index)
fn apply(s: &mut Session, place: Value) -> LayerId {
    let mut params = json!({"material": "copper"});
    params.as_object_mut().unwrap().extend(place.as_object().unwrap().clone());
    LayerId(execute(s, "material.apply", &params).unwrap()["layer"].as_u64().unwrap())
}

#[test]
fn a_material_dropped_on_a_row_goes_directly_below_it_and_one_dropped_on_the_view_goes_on_top() {
    let mut s = session();
    let paint = stack(&s)[0];
    let upper = apply(&mut s, json!({}));
    let lower = apply(&mut s, json!({"index": 0}));
    assert_eq!(stack(&s), vec![lower, paint, upper]);

    let below_paint = apply(&mut s, json!({"below": paint.0}));
    assert_eq!(stack(&s), vec![lower, below_paint, paint, upper]);

    let below_bottom = apply(&mut s, json!({"below": lower.0}));
    assert_eq!(stack(&s)[0], below_bottom, "below the bottom row is the bottom");

    s.selected.insert(0, lower);
    let top = apply(&mut s, json!({"top": true}));
    assert_eq!(stack(&s).last(), Some(&top), "the top, wherever the selection is");
    assert_eq!(s.selected_layer(), Some(top));
    s.doc.project.validate().unwrap();
}

/// A 64² picture of vertical black and white stripes, 8 texels wide, imported as a resource
fn import_stripes(s: &mut Session, dir: &tempfile::TempDir) -> String {
    let path = dir.path().join("stripes.png");
    image::GrayImage::from_fn(64, 64, |x, _| image::Luma([if (x / 8) % 2 == 0 { 0 } else { 255 }])).save(&path).unwrap();
    execute(s, "resource.import", &json!({"path": path.to_str().unwrap()})).unwrap()["name"].as_str().unwrap().to_string()
}

fn picture_on(channel: Channel, name: &str) -> Value {
    json!({"channel": channel.id(), "source": {"Image": {"name": name}}})
}

#[test]
fn a_channel_picture_paints_its_pixels_without_a_material() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let name = import_stripes(&mut s, &dir);
    execute(&mut s, "tool.channel.source", &picture_on(Channel::Roughness, &name)).unwrap();

    let roughness = stroke_channel(&mut s, Channel::Roughness);
    assert!(spread(&roughness) > 0.3, "the stripes show in the roughness: {roughness:?}");
}

#[test]
fn a_material_or_a_value_for_the_channel_clears_its_picture() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let name = import_stripes(&mut s, &dir);
    execute(&mut s, "tool.channel.source", &picture_on(Channel::Roughness, &name)).unwrap();
    execute(&mut s, "tool.channel.source", &picture_on(Channel::BaseColor, &name)).unwrap();

    execute(&mut s, "tool.material", &json!({"channel": "roughness", "value": 0.5})).unwrap();
    assert!(!s.tool.channel_sources.contains_key(&Channel::Roughness), "a value replaces the channel's picture");
    assert!(s.tool.channel_sources.contains_key(&Channel::BaseColor), "other channels keep theirs");

    execute(&mut s, "tool.material", &json!({"material": "copper"})).unwrap();
    assert!(s.tool.channel_sources.is_empty(), "a material sets every channel");
}

#[test]
fn removing_unused_resources_keeps_a_channel_picture() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let name = import_stripes(&mut s, &dir);
    execute(&mut s, "tool.channel.source", &picture_on(Channel::Roughness, &name)).unwrap();

    execute(&mut s, "file.removeUnused", &json!({})).unwrap();

    assert!(s.images.contains_key(&name), "the brush still paints it");
}

#[test]
fn a_channel_source_must_be_a_present_picture_or_a_procedural() {
    let mut s = session();
    for source in [json!({"Uniform": [0.5, 0.5, 0.5]}), json!({"Image": {"name": "missing"}}), json!("nope")] {
        assert!(execute(&mut s, "tool.channel.source", &json!({"channel": "roughness", "source": source})).is_err(), "{source}");
    }
    assert!(execute(&mut s, "tool.channel.source", &json!({"source": null})).is_err(), "the channel is required");
    assert!(s.tool.channel_sources.is_empty());
}

/// `channel` along the stroke line after painting y = 200 over x 150..250 with brush size 40
fn stroke_channel(s: &mut Session, channel: Channel) -> Vec<f32> {
    execute(s, "tool.brush", &json!({"size": 40, "hardness": 100})).unwrap();
    execute(s, "tool.stroke", &json!({"points": [[150, 200], [250, 200]]})).unwrap();
    s.update();
    (0..24).map(|i| at(s, channel, texel(s, 170.0 + 3.0 * i as f32, 200.0))).collect()
}

fn spread(values: &[f32]) -> f32 {
    let (low, high) = values.iter().fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(*v), high.max(*v)));
    high - low
}

#[test]
fn a_renamed_picture_stays_on_its_channel_and_undo_renames_it_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let name = import_stripes(&mut s, &dir);
    execute(&mut s, "tool.channel.source", &picture_on(Channel::Roughness, &name)).unwrap();

    let renamed = execute(&mut s, "resource.rename", &json!({"name": name, "to": "bands"})).unwrap()["name"].as_str().unwrap().to_string();

    assert_eq!(s.tool.channel_sources[&Channel::Roughness].images(), vec![renamed.as_str()], "the channel follows the rename");
    s.undo().unwrap();
    assert_eq!(s.tool.channel_sources[&Channel::Roughness].images(), vec![name.as_str()], "and the undo");
}

#[test]
fn a_removed_picture_paints_the_channel_value_until_undo_brings_it_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let name = import_stripes(&mut s, &dir);
    execute(&mut s, "tool.channel.source", &picture_on(Channel::Roughness, &name)).unwrap();
    execute(&mut s, "resource.remove", &json!({"name": name})).unwrap();

    let without = stroke_channel(&mut s, Channel::Roughness);
    assert!(spread(&without) < 0.02, "a missing picture paints one value: {without:?}");

    s.undo().unwrap();
    s.undo().unwrap();
    let restored = stroke_channel(&mut s, Channel::Roughness);
    assert!(spread(&restored) > 0.3, "the stripes paint again once the picture is back: {restored:?}");
}

#[test]
fn the_material_picker_replaces_the_pictures_of_the_channels_it_picks() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let name = import_stripes(&mut s, &dir);
    execute(&mut s, "tool.channel.source", &picture_on(Channel::Roughness, &name)).unwrap();

    let picked = s.color_pick(Vec2::new(200.0, 200.0), s.viewport).unwrap();

    assert!(picked.contains_key(&Channel::Roughness));
    assert!(s.tool.channel_sources.is_empty(), "the picked value replaces the picture");
}

#[test]
fn a_picture_on_the_normal_channel_bends_the_normals() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let name = import_stripes(&mut s, &dir);
    execute(&mut s, "tool.channel.source", &picture_on(Channel::Normal, &name)).unwrap();

    let normals = stroke_channel(&mut s, Channel::Normal);
    assert!(spread(&normals) > 0.1, "the stripes show in the normals: {normals:?}");
}

#[test]
fn the_material_reply_names_the_channel_pictures_left() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    let name = import_stripes(&mut s, &dir);
    execute(&mut s, "tool.channel.source", &picture_on(Channel::Roughness, &name)).unwrap();
    execute(&mut s, "tool.channel.source", &picture_on(Channel::BaseColor, &name)).unwrap();

    let reply = execute(&mut s, "tool.material", &json!({"channel": "roughness", "value": 0.5})).unwrap();

    let left: Vec<&str> = reply["channelSources"].as_object().map(|sources| sources.keys().map(String::as_str).collect()).unwrap_or_default();
    assert_eq!(left, [Channel::BaseColor.id()], "{reply}");
}
