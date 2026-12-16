//! Starting channel switches and blends for layers created by the editor.

use serde_json::{Value, json};
use texturecraft_engine::core::{BlendMode, Channel, LayerId};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

fn session() -> Session {
    Session::new_project("defaults", primitives::sphere(1.0, 16, 8), "builtin:sphere", None, 128).unwrap()
}

fn add(s: &mut Session, command: &str, params: Value) -> LayerId {
    LayerId(execute(s, command, &params).unwrap()["layer"].as_u64().unwrap())
}

fn mode(s: &Session, id: LayerId, channel: Channel) -> Option<BlendMode> {
    s.doc.project.layers[&id].blend(channel).map(|blend| blend.mode)
}

#[test]
fn paint_defaults_include_channels_added_later_and_folders_stay_passthrough() {
    let mut s = session();
    let initial = s.doc.project.texture_sets[0].stack[0];
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    let fill = add(&mut s, "layer.add.fill", Value::Null);
    let folder = add(&mut s, "layer.add.group", Value::Null);
    execute(&mut s, "textureSet.channel.add", &json!({"channel":"ambientOcclusion"})).unwrap();
    for id in [initial, paint] {
        assert_eq!(mode(&s, id, Channel::Height), Some(BlendMode::LinearDodge));
        assert_eq!(mode(&s, id, Channel::Normal), Some(BlendMode::NormalMapDetail));
        assert_eq!(mode(&s, id, Channel::BaseColor), Some(BlendMode::Normal));
        assert_eq!(mode(&s, id, Channel::AmbientOcclusion), Some(BlendMode::Multiply));
    }
    assert_eq!(mode(&s, fill, Channel::AmbientOcclusion), Some(BlendMode::Multiply));
    assert_eq!(mode(&s, folder, Channel::AmbientOcclusion), Some(BlendMode::Passthrough));
}

#[test]
fn plain_color_leaves_other_channels_alone_and_explicit_height_adds() {
    let mut s = session();
    execute(&mut s, "textureSet.channel.add", &json!({"channel":"ambientOcclusion"})).unwrap();
    let lower = add(&mut s, "layer.add.fill", json!({"roughness":0.2,"height":0.25}));
    execute(&mut s, "layer.fill.set", &json!({"channel":"normal","value":[0.8,0.5,0.9]})).unwrap();
    execute(&mut s, "layer.fill.set", &json!({"channel":"ambientOcclusion","value":0.5})).unwrap();
    assert_eq!(mode(&s, lower, Channel::Roughness), Some(BlendMode::Normal));
    let upper = add(&mut s, "layer.add.fill", json!({"color":"#ff0000"}));
    assert_eq!(s.doc.project.layers[&upper].channels.len(), 1);
    assert_eq!(mode(&s, upper, Channel::BaseColor), Some(BlendMode::Normal));
    s.update();
    assert!((s.caches[0].composite.value(Channel::Roughness, 64, 64)[0] - 0.2).abs() < 0.002);
    execute(&mut s, "layer.fill.set", &json!({"channel":"height","value":0.125})).unwrap();
    s.update();
    assert!((s.caches[0].composite.value(Channel::Height, 64, 64)[0] - 0.375).abs() < 0.002);
    execute(&mut s, "layer.blend", &json!({"channel":"normal","enabled":true})).unwrap();
    assert_eq!(mode(&s, upper, Channel::Normal), Some(BlendMode::NormalMapDetail));
    execute(&mut s, "layer.fill.set", &json!({"channel":"ambientOcclusion","value":0.8})).unwrap();
    s.update();
    let composite = &s.caches[0].composite;
    assert!((composite.value(Channel::Normal, 64, 64)[0] - 0.8).abs() < 0.002, "a flat detail keeps the underlying tilt");
    assert!((composite.value(Channel::AmbientOcclusion, 64, 64)[0] - 0.4).abs() < 0.002);
}

#[test]
fn composite_clone_preserves_the_sample_in_preview_and_after_painting() {
    for target in ["layer", "effect", "instance"] {
        check_clone(target);
    }
}

fn check_clone(target: &str) {
    let mut s = Session::new_project("Clone", primitives::plane(2.0, 4), "builtin:plane", None, 128).unwrap();
    execute(&mut s, "textureSet.channel.add", &json!({"channel":"ambientOcclusion"})).unwrap();
    add(&mut s, "layer.add.fill", json!({"height":0.2}));
    execute(&mut s, "layer.fill.set", &json!({"channel":"ambientOcclusion","value":0.8})).unwrap();
    execute(&mut s, "layer.fill.set", &json!({"channel":"normal","value":[0.8,0.5,0.9]})).unwrap();
    if target == "instance" {
        let source = s.doc.project.texture_sets[0].stack[0];
        execute(&mut s, "layer.visible", &json!({"layer":source.0, "visible":false})).unwrap();
        add(&mut s, "layer.instance", json!({"layer":source.0}));
    } else {
        add(&mut s, "layer.add.paint", Value::Null);
        if target == "effect" {
            execute(&mut s, "effect.add.paint", &json!({"target":"content"})).unwrap();
        }
    }
    execute(&mut s, "tool.brush", &json!({"size":10, "hardness":100})).unwrap();
    s.tool.enabled = [Channel::Height, Channel::AmbientOcclusion, Channel::Normal].into_iter().collect();
    s.tool.values.insert(Channel::Height, [0.25; 3]);
    s.tool.values.insert(Channel::AmbientOcclusion, [0.5; 3]);
    execute(&mut s, "tool.strokeUv", &json!({"points":[[0.25,0.5]]})).unwrap();
    s.update();

    let sample = |s: &Session, x| {
        let read = |channel| s.caches[0].composite.value(channel, x, 64)[0];
        [read(Channel::Height), read(Channel::AmbientOcclusion), read(Channel::Normal)]
    };
    let source = sample(&s, 32);
    let background = sample(&s, 96);
    assert!(source[0] > background[0] && source[1] < background[1], "ordinary paint still adds and multiplies");
    let check = |s: &Session| {
        let cloned = sample(s, 96);
        assert!(cloned.iter().zip(source).all(|(a, b)| (a - b).abs() < 0.002), "{target}: {cloned:?} vs {source:?}");
    };

    execute(&mut s, "tool.clone", &Value::Null).unwrap();
    execute(&mut s, "tool.cloneSource", &json!({"uv":[0.25,0.5]})).unwrap();
    for _ in 0..2 {
        s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap();
        s.update();
        check(&s);
        s.end_stroke().unwrap();
        s.update();
        check(&s);
    }
}

#[test]
fn composite_clone_accounts_for_the_draws_using_the_painted_pixels() {
    for case in ["instance", "opacity", "mask", "folder", "short normal", "folder instance", "geometry"] {
        let mut s = Session::new_project("Clone", primitives::plane(2.0, 4), "builtin:plane", None, 128).unwrap();
        add(&mut s, "layer.add.fill", json!({"height":0.2,"color":[0.8,0.6,0.4]}));
        execute(&mut s, "layer.fill.set", &json!({"channel":"normal","value":[0.9,0.5,0.8]})).unwrap();
        if case == "short normal" {
            execute(&mut s, "layer.blend", &json!({"channel":"normal","opacity":0.5})).unwrap();
        }
        let folder = if matches!(case, "folder" | "folder instance") {
            let folder = add(&mut s, "layer.add.group", Value::Null);
            if case == "folder" {
                execute(&mut s, "layer.blend", &json!({"channel":"all","opacity":0.5})).unwrap();
            }
            Some(folder)
        } else {
            None
        };
        let paint = add(&mut s, "layer.add.paint", Value::Null);
        execute(&mut s, "layer.blend", &json!({"channel":"baseColor","mode":"Multiply"})).unwrap();
        match case {
            "instance" | "geometry" => {
                add(&mut s, "layer.instance", json!({"layer":paint.0}));
                if case == "geometry" {
                    execute(&mut s, "layer.set", &json!({"layer":paint.0,"geometryMask":[]})).unwrap();
                }
            }
            "folder instance" => {
                let bottom = s.doc.project.texture_sets[0].stack[0];
                execute(&mut s, "layer.select", &json!({"layer":bottom.0})).unwrap();
                let instance = add(&mut s, "layer.instance", json!({"layer":folder.unwrap().0}));
                execute(&mut s, "layer.move", &json!({"layer":instance.0,"above":folder.unwrap().0})).unwrap();
                execute(&mut s, "layer.select", &json!({"layer":paint.0})).unwrap();
            }
            "opacity" => {
                execute(&mut s, "layer.blend", &json!({"channel":"all","opacity":0.5})).unwrap();
            }
            "mask" => {
                execute(&mut s, "effect.add.fill", &json!({"target":"mask","value":0.5})).unwrap();
                execute(&mut s, "layer.select", &json!({"layer":paint.0})).unwrap();
            }
            _ => {}
        }

        execute(&mut s, "tool.brush", &json!({"size":10, "hardness":100})).unwrap();
        let channels = [Channel::Height, Channel::BaseColor, Channel::Normal];
        s.tool.enabled = channels.into_iter().collect();
        s.tool.values.insert(Channel::Height, [0.125; 3]);
        s.tool.values.insert(Channel::BaseColor, [0.9, 0.6, 0.7]);
        s.tool.values.insert(Channel::Normal, [0.5, 0.56, 1.0]);
        execute(&mut s, "tool.strokeUv", &json!({"points":[[0.75,0.5]]})).unwrap();
        s.tool.values.insert(Channel::Height, [0.25; 3]);
        s.tool.values.insert(Channel::BaseColor, [0.7, 0.8, 0.9]);
        s.tool.values.insert(Channel::Normal, [0.5, 0.5, 1.0]);
        execute(&mut s, "tool.strokeUv", &json!({"points":[[0.25,0.5]]})).unwrap();
        s.update();

        let read = |s: &Session, x| channels.map(|channel| s.caches[0].composite.value(channel, x, 64));
        let sample = read(&s, 32);
        assert!(sample[0][0] > read(&s, 96)[0][0], "{case}");
        let check = |s: &Session| {
            let cloned = read(s, 96);
            for (channel, (actual, expected)) in channels.into_iter().zip(cloned.into_iter().zip(sample)) {
                assert!(actual.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.002), "{case} {channel:?}: {actual:?} vs {expected:?}");
            }
        };
        execute(&mut s, "tool.clone", &Value::Null).unwrap();
        execute(&mut s, "tool.cloneSource", &json!({"uv":[0.25,0.5]})).unwrap();
        s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap();
        s.update();
        check(&s);
        s.end_stroke().unwrap();
        s.update();
        check(&s);
    }
}

#[test]
fn image_and_material_drops_use_the_supplied_channels() {
    let mut s = session();
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([128, 128, 255, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let image = s.import_resource_bytes("detail.png", png).unwrap();
    let normal = add(&mut s, "layer.add.image", json!({"name":image,"channel":"normal"}));
    assert_eq!(s.doc.project.layers[&normal].channels.len(), 1);
    assert_eq!(mode(&s, normal, Channel::Normal), Some(BlendMode::NormalMapDetail));
    let material = add(&mut s, "material.apply", json!({"material":"copper_hammered"}));
    assert_eq!(mode(&s, material, Channel::Height), Some(BlendMode::LinearDodge));
    let fill = add(&mut s, "layer.add.fill", Value::Null);
    execute(&mut s, "layer.fill.material", &json!({"material":"copper_hammered"})).unwrap();
    assert_eq!(mode(&s, fill, Channel::Height), Some(BlendMode::LinearDodge));
}

#[test]
fn saved_normal_blending_and_channel_switches_survive_reopening() {
    let mut s = session();
    let fill = add(&mut s, "layer.add.fill", Value::Null);
    assert_eq!(s.doc.project.layers[&fill].channels.len(), 1);
    execute(&mut s, "layer.blend", &json!({"channel":"height","enabled":true,"mode":"Normal","opacity":0.4})).unwrap();
    execute(&mut s, "layer.fill.set", &json!({"channel":"height","value":0.2})).unwrap();
    assert_eq!(mode(&s, fill, Channel::Height), Some(BlendMode::Normal));
    let reopened = Session::from_project_bytes(&s.to_project_bytes().unwrap()).unwrap();
    assert_eq!(reopened.doc.project.layers[&fill].channels, s.doc.project.layers[&fill].channels);
}

#[test]
fn adding_a_present_channel_preserves_switched_off_layers() {
    let mut s = session();
    let fill = add(&mut s, "layer.add.fill", Value::Null);
    execute(&mut s, "layer.blend", &json!({"channel":"roughness","enabled":false})).unwrap();
    execute(&mut s, "textureSet.channel.add", &json!({"channel":"roughness"})).unwrap();
    assert_eq!(mode(&s, fill, Channel::Roughness), None);
}
