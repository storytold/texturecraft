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

fn clone_session(height: f32) -> Session {
    let mut s = Session::new_project("Clone", primitives::plane(2.0, 4), "builtin:plane", None, 128).unwrap();
    add(&mut s, "layer.add.fill", json!({"height":height,"color":[0.8,0.6,0.4]}));
    execute(&mut s, "tool.brush", &json!({"size":5, "hardness":100})).unwrap();
    s.tool.enabled = [Channel::Height].into_iter().collect();
    s
}

fn paint_and_prepare_clone(s: &mut Session, height: f32) {
    s.tool.values.insert(Channel::Height, [height; 3]);
    execute(s, "tool.strokeUv", &json!({"points":[[0.25,0.5]]})).unwrap();
    s.update();
    execute(s, "tool.clone", &Value::Null).unwrap();
    execute(s, "tool.cloneSource", &json!({"uv":[0.25,0.5]})).unwrap();
}

fn assert_clone_sample(s: &mut Session, channel: Channel) {
    let read = |s: &Session, x| s.caches[0].composite.value(channel, x, 64);
    let sample = read(s, 32);
    assert!((sample[0] - read(s, 96)[0]).abs() > 0.01, "paint must change the source");
    let check = |s: &Session| {
        let cloned = read(s, 96);
        assert!(sample.iter().zip(cloned).all(|(a, b)| (a - b).abs() < 0.002), "{channel:?}: {cloned:?} vs {sample:?}");
    };

    s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap();
    s.update();
    check(s);
    s.end_stroke().unwrap();
    s.update();
    check(s);
}

#[test]
fn composite_clone_applies_folder_opacity_once_for_linked_multiply() {
    let mut s = clone_session(0.0);
    add(&mut s, "layer.add.group", Value::Null);
    execute(&mut s, "layer.blend", &json!({"channel":"all","opacity":0.5})).unwrap();
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    execute(&mut s, "layer.blend", &json!({"channel":"baseColor","mode":"Multiply"})).unwrap();
    add(&mut s, "layer.instance", json!({"layer":paint.0}));
    s.tool.enabled = [Channel::BaseColor].into_iter().collect();
    s.tool.values.insert(Channel::BaseColor, [0.5; 3]);

    paint_and_prepare_clone(&mut s, 0.0);
    assert_clone_sample(&mut s, Channel::BaseColor);
}

#[test]
fn composite_clone_inverts_partial_paint_effects_on_empty_and_painted_content() {
    for painted in [false, true] {
        let mut s = clone_session(0.2);
        add(&mut s, "layer.add.paint", Value::Null);
        if painted {
            s.tool.values.insert(Channel::Height, [0.5; 3]);
            execute(&mut s, "tool.strokeUv", &json!({"points":[[0.25,0.5],[0.75,0.5]]})).unwrap();
        }

        let effect = execute(&mut s, "effect.add.paint", &json!({"target":"content"})).unwrap()["effect"].clone();
        execute(&mut s, "effect.set", &json!({"effect":effect,"channel":"height","opacity":0.5,"blend":"Multiply"})).unwrap();

        paint_and_prepare_clone(&mut s, 0.4);
        assert_clone_sample(&mut s, Channel::Height);
    }
}

#[test]
fn composite_clone_recomputes_height_mask_for_the_candidate_paint() {
    let mut s = clone_session(0.0625);
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    execute(&mut s, "layer.blend", &json!({"channel":"baseColor","mode":"Multiply"})).unwrap();
    execute(&mut s, "effect.add.fill", &json!({"target":"mask","value":0.5})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer":paint.0})).unwrap();
    execute(&mut s, "layer.set", &json!({"heightMask":{"enabled":true,"contrast":1.0,"offset":0.0}})).unwrap();
    s.tool.enabled.insert(Channel::BaseColor);
    s.tool.values.insert(Channel::BaseColor, [0.5; 3]);

    paint_and_prepare_clone(&mut s, 0.25);
    assert_clone_sample(&mut s, Channel::Height);
    let read = |x| s.caches[0].composite.value(Channel::BaseColor, x, 64)[0];
    assert!((read(32) - read(96)).abs() < 0.002, "the mask also affects color");
}

#[test]
fn composite_clone_can_recover_negative_height_through_linked_multiply() {
    for opacity in [0.25, 0.75] {
        let mut s = clone_session(0.5);
        let paint = add(&mut s, "layer.add.paint", Value::Null);
        execute(&mut s, "layer.blend", &json!({"channel":"height","mode":"Multiply","opacity":opacity})).unwrap();
        add(&mut s, "layer.instance", json!({"layer":paint.0}));

        paint_and_prepare_clone(&mut s, -0.5);
        assert_clone_sample(&mut s, Channel::Height);
    }
}

#[test]
fn composite_clone_holds_the_destination_blend_until_release() {
    let mut s = clone_session(0.2);
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    paint_and_prepare_clone(&mut s, 0.4);
    let before = s.history_labels().len();
    let change = json!({"channel":"height","mode":"Normal"});
    s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap();

    let error = execute(&mut s, "layer.blend", &change).unwrap_err();
    assert!(error.to_string().contains("Clone"));
    assert!(s.stroke_active());
    assert_eq!(mode(&s, paint, Channel::Height), Some(BlendMode::LinearDodge));
    s.end_stroke().unwrap();
    s.update();
    let height = |x| s.caches[0].composite.value(Channel::Height, x, 64)[0];
    assert!((height(32) - height(96)).abs() < 0.002);

    execute(&mut s, "layer.blend", &change).unwrap();
    assert_eq!(s.history_labels().len(), before + 2);
    s.undo().unwrap();
    assert_eq!(mode(&s, paint, Channel::Height), Some(BlendMode::LinearDodge));
}

#[test]
fn composite_clone_uses_the_inner_folder_background_before_applying_opacity() {
    for linked in [false, true] {
        let mut s = clone_session(0.0);
        add(&mut s, "layer.add.group", Value::Null);
        execute(&mut s, "layer.blend", &json!({"channel":"all","opacity":0.5})).unwrap();
        add(&mut s, "layer.add.fill", json!({"color":[0.2,0.2,0.2]}));
        let paint = add(&mut s, "layer.add.paint", Value::Null);
        execute(&mut s, "layer.blend", &json!({"channel":"baseColor","mode":"Multiply"})).unwrap();
        if linked {
            add(&mut s, "layer.instance", json!({"layer":paint.0}));
        }

        s.tool.enabled = [Channel::BaseColor].into_iter().collect();
        s.tool.values.insert(Channel::BaseColor, [0.5; 3]);
        paint_and_prepare_clone(&mut s, 0.0);
        assert_clone_sample(&mut s, Channel::BaseColor);
    }
}

#[test]
fn composite_clone_uses_passthrough_height_for_the_color_mask() {
    let mut s = clone_session(0.25);
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    execute(&mut s, "layer.blend", &json!({"channel":"height","mode":"Normal"})).unwrap();
    execute(&mut s, "layer.blend", &json!({"channel":"baseColor","mode":"Multiply"})).unwrap();
    execute(&mut s, "effect.add.fill", &json!({"target":"mask","value":0.5})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer":paint.0})).unwrap();
    execute(&mut s, "layer.set", &json!({"heightMask":{"enabled":true}})).unwrap();
    s.tool.enabled.insert(Channel::BaseColor);
    s.tool.values.insert(Channel::BaseColor, [0.5; 3]);

    paint_and_prepare_clone(&mut s, 0.25);
    assert_clone_sample(&mut s, Channel::BaseColor);
}

fn masked_clone(contrast: f32) -> Session {
    let mut s = clone_session(0.25);
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    execute(&mut s, "layer.blend", &json!({"channel":"baseColor","mode":"Multiply"})).unwrap();
    execute(&mut s, "effect.add.fill", &json!({"target":"mask","value":0.5})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer":paint.0})).unwrap();
    execute(&mut s, "layer.set", &json!({"heightMask":{"enabled":true,"contrast":contrast}})).unwrap();
    s.tool.values.insert(Channel::BaseColor, [0.5; 3]);
    s
}

#[test]
fn composite_clone_uses_post_effect_height_for_a_color_only_dab() {
    let mut s = masked_clone(1.0);
    execute(&mut s, "effect.add.paint", &json!({"target":"content"})).unwrap();
    s.tool.values.insert(Channel::Height, [0.25; 3]);
    execute(&mut s, "tool.strokeUv", &json!({"points":[[0.25,0.5],[0.75,0.5]]})).unwrap();
    s.tool.enabled = [Channel::BaseColor].into_iter().collect();

    paint_and_prepare_clone(&mut s, 0.0);
    assert_clone_sample(&mut s, Channel::BaseColor);
}

#[test]
fn composite_clone_ignores_zero_opacity_height_in_the_color_mask() {
    let mut s = masked_clone(1.0);
    execute(&mut s, "layer.blend", &json!({"channel":"height","mode":"Normal","opacity":0.0})).unwrap();
    s.tool.enabled.insert(Channel::BaseColor);

    paint_and_prepare_clone(&mut s, 0.25);
    assert_clone_sample(&mut s, Channel::BaseColor);
}

#[test]
fn composite_clone_holds_the_mask_until_release_but_allows_a_rename() {
    let mut s = masked_clone(1.0);
    s.tool.enabled.insert(Channel::BaseColor);
    paint_and_prepare_clone(&mut s, 0.25);
    let change = json!({"heightMask":{"offset":-0.25}});
    s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap();

    execute(&mut s, "layer.rename", &json!({"name":"Renamed"})).unwrap();
    assert!(execute(&mut s, "layer.set", &change).is_err());
    s.end_stroke().unwrap();
    s.update();

    let read = |x| s.caches[0].composite.value(Channel::BaseColor, x, 64)[0];
    assert!((read(32) - read(96)).abs() < 0.002);
    execute(&mut s, "layer.set", &change).unwrap();
}

#[test]
fn composite_clone_holds_the_visible_background_until_release() {
    let mut s = clone_session(0.5);
    let lower = s.selected_layer().unwrap();
    add(&mut s, "layer.add.paint", Value::Null);
    paint_and_prepare_clone(&mut s, 0.125);
    let hide = json!({"layer":lower.0,"visible":false});
    s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap();

    assert!(execute(&mut s, "layer.visible", &hide).is_err());
    s.end_stroke().unwrap();
    s.update();

    let read = |x| s.caches[0].composite.value(Channel::Height, x, 64)[0];
    assert!((read(32) - read(96)).abs() < 0.002);
    execute(&mut s, "layer.visible", &hide).unwrap();
}

#[test]
fn composite_clone_keeps_the_paint_target_after_a_rejected_height_mask() {
    let mut s = clone_session(0.5);
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    paint_and_prepare_clone(&mut s, 0.125);
    let target = s.target;
    s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap();

    assert!(execute(&mut s, "mask.add.heightCombination", &Value::Null).is_err());
    assert_eq!(s.target, target);
    assert!(s.doc.project.layers[&paint].mask.is_none());
    s.end_stroke().unwrap();

    s.begin_stroke_uv([0.5, 0.5].into(), 1.0).unwrap();
    s.end_stroke().unwrap();
}

#[test]
fn composite_clone_keeps_the_whole_selection_when_rejecting_an_add() {
    let mut s = clone_session(0.25);
    let fill = s.selected_layer().unwrap();
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    paint_and_prepare_clone(&mut s, 0.25);
    execute(&mut s, "layer.select", &json!({"layers":[fill.0,paint.0],"layer":paint.0})).unwrap();
    let selection = s.selected_layers();
    assert_eq!(selection.len(), 2);

    s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap();
    assert!(execute(&mut s, "layer.add.paint", &Value::Null).is_err());
    assert_eq!(s.selected_layers(), selection);
    s.end_stroke().unwrap();
    let added = add(&mut s, "layer.add.paint", Value::Null);
    assert_eq!(s.selected_layers(), [added]);
}

#[test]
fn composite_clone_freezes_a_neutral_source_too() {
    let mut s = clone_session(0.0);
    execute(&mut s, "layer.visible", &json!({"visible":false})).unwrap();
    add(&mut s, "layer.add.paint", Value::Null);
    paint_and_prepare_clone(&mut s, 0.25);
    s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap();

    let fill = json!({"height":0.5});
    assert!(execute(&mut s, "layer.add.fill", &fill).is_err());
    execute(&mut s, "display.set", &json!({"rotation":37.0})).unwrap();
    s.end_stroke().unwrap();
    execute(&mut s, "layer.add.fill", &fill).unwrap();
}

#[test]
fn composite_clone_rejects_relighting_before_any_display_setting_changes() {
    let mut s = clone_session(0.2);
    execute(&mut s, "effect.add.filter", &json!({"target":"content","filter":"bakedLightingEnvironment"})).unwrap();
    add(&mut s, "layer.add.paint", Value::Null);
    paint_and_prepare_clone(&mut s, 0.25);
    s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap();

    let before = s.doc.project.display.clone();
    let turn = json!({"rotation":37.0,"exposure":2.0});
    assert!(execute(&mut s, "display.set", &turn).is_err());
    assert!(execute(&mut s, "display.set", &json!({"environment":"Night"})).is_err());
    assert_eq!(s.doc.project.display, before);
    execute(&mut s, "display.set", &json!({"rotation":before.env_rotation,"exposure":2.0})).unwrap();
    s.end_stroke().unwrap();
    execute(&mut s, "display.set", &turn).unwrap();
}

#[test]
fn composite_clone_keeps_the_unclipped_lower_height() {
    let mut s = clone_session(0.75);
    add(&mut s, "layer.add.fill", json!({"height":0.75}));
    add(&mut s, "layer.add.paint", Value::Null);
    paint_and_prepare_clone(&mut s, -0.75);
    assert_clone_sample(&mut s, Channel::Height);
}

#[test]
fn composite_clone_ignores_empty_paint_rows_above_the_target() {
    let mut s = clone_session(0.25);
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    for _ in 0..128 {
        add(&mut s, "layer.add.paint", Value::Null);
    }

    execute(&mut s, "layer.select", &json!({"layer":paint.0})).unwrap();
    paint_and_prepare_clone(&mut s, 0.25);
    assert_clone_sample(&mut s, Channel::Height);
}

#[test]
fn composite_clone_replays_replace_independently_of_paint_coverage() {
    let mut s = clone_session(0.25);
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    let upper = add(&mut s, "layer.add.paint", Value::Null);
    execute(&mut s, "layer.blend", &json!({"channel":"height","mode":"Replace","opacity":0.5})).unwrap();

    // Half-covered paint stores its Height premultiplied by coverage
    let image = s.doc.pixels.layer_mut(upper, Channel::Height, (128, 128));
    for x in [32, 96] {
        image.set(x, 64, &[texturecraft_engine::texel::to_u16_signed(0.75 * 0.5), texturecraft_engine::texel::to_u16(0.5)]);
    }
    s.caches[0].invalidate_all();

    execute(&mut s, "layer.select", &json!({"layer":paint.0})).unwrap();
    paint_and_prepare_clone(&mut s, 0.25);
    assert_clone_sample(&mut s, Channel::Height);
}

#[test]
fn composite_clone_replays_each_instanced_fill_at_its_own_scale() {
    replay_instanced_pattern(false);
}

#[test]
fn composite_clone_replays_each_instanced_mask_at_its_own_scale() {
    replay_instanced_pattern(true);
}

fn replay_instanced_pattern(mask: bool) {
    let mut s = clone_session(0.0);
    let bottom = s.selected_layer().unwrap();
    let folder = add(&mut s, "layer.add.group", Value::Null);
    if !mask {
        add(&mut s, "layer.add.fill", json!({"height":0.1}));
        execute(&mut s, "layer.fill.set", &json!({"channel":"height","procedural":"Clouds","seed":7,"low":[0.1,0.1,0.1],"high":[0.3,0.3,0.3]})).unwrap();
    }
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    if mask {
        let effect = execute(&mut s, "effect.add.fill", &json!({"target":"mask"})).unwrap();
        execute(&mut s, "layer.fill.set", &json!({"effect":effect["effect"],"procedural":"Clouds","seed":7,"scale":8.0})).unwrap();
    }

    execute(&mut s, "layer.select", &json!({"layer":bottom.0})).unwrap();
    let scaled = add(&mut s, "layer.add.group", Value::Null);
    add(&mut s, "layer.instance", json!({"layer":folder.0}));
    execute(&mut s, "folder.contents.set", &json!({"layer":scaled.0,"scale":2.5})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer":paint.0})).unwrap();
    paint_and_prepare_clone(&mut s, 0.125);
    assert_clone_sample(&mut s, Channel::Height);
}

#[test]
fn composite_clone_counts_the_height_above_the_destination_once() {
    let mut s = clone_session(0.5);
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    add(&mut s, "layer.add.fill", json!({"height":0.125}));
    execute(&mut s, "layer.select", &json!({"layer":paint.0})).unwrap();

    paint_and_prepare_clone(&mut s, 0.125);
    assert_clone_sample(&mut s, Channel::Height);
}

#[test]
fn composite_clone_accounts_for_the_tint_of_an_upper_fill() {
    let mut s = clone_session(0.0);
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    execute(&mut s, "layer.blend", &json!({"channel":"baseColor","mode":"Multiply"})).unwrap();
    add(&mut s, "layer.add.fill", json!({"color":[0.5,0.5,0.5]}));
    execute(&mut s, "layer.blend", &json!({"channel":"baseColor","mode":"Tint"})).unwrap();
    execute(&mut s, "layer.select", &json!({"layer":paint.0})).unwrap();
    s.tool.enabled = [Channel::BaseColor].into_iter().collect();
    s.tool.values.insert(Channel::BaseColor, [0.5; 3]);

    paint_and_prepare_clone(&mut s, 0.0);
    assert_clone_sample(&mut s, Channel::BaseColor);
}

#[test]
fn composite_clone_keeps_the_image_read_by_a_lower_fill() {
    let mut s = clone_session(0.0);
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([196, 128, 128, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let used = s.import_resource_bytes("lower.png", png.clone()).unwrap();
    let unused = s.import_resource_bytes("unused.png", png).unwrap();
    add(&mut s, "layer.add.image", json!({"name":used,"channel":"baseColor"}));
    add(&mut s, "layer.add.paint", Value::Null);
    execute(&mut s, "layer.blend", &json!({"channel":"baseColor","mode":"Multiply"})).unwrap();
    s.tool.enabled = [Channel::BaseColor].into_iter().collect();
    s.tool.values.insert(Channel::BaseColor, [0.5; 3]);
    paint_and_prepare_clone(&mut s, 0.0);
    s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap();

    execute(&mut s, "resource.remove", &json!({"name":unused})).unwrap();
    assert!(execute(&mut s, "resource.remove", &json!({"name":used})).is_err());
    assert!(s.doc.resources.contains_key(&used));
    s.end_stroke().unwrap();

    execute(&mut s, "resource.remove", &json!({"name":used})).unwrap();
}

#[test]
fn composite_clone_finds_negative_height_between_the_mask_clamps() {
    let mut s = masked_clone(16.0);
    paint_and_prepare_clone(&mut s, -1.0 / 64.0);
    let read = |s: &Session, x| s.caches[0].composite.value(Channel::Height, x, 64)[0];
    let expected = read(&s, 32);
    assert!(expected < read(&s, 96));

    s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap();
    s.end_stroke().unwrap();
    s.update();

    assert!((read(&s, 96) - expected).abs() < 0.0002);
}

#[test]
fn composite_clone_does_not_replay_instances_hidden_on_all_parts() {
    use texturecraft_engine::core::{Layer, LayerKind};

    let mut s = clone_session(0.5);
    let source = add(&mut s, "layer.add.paint", Value::Null);
    for _ in 0..128 {
        let id = s.doc.project.alloc_id();
        let mut layer = Layer::new(id, "hidden", LayerKind::Instance { source }, &[]);
        layer.geometry_mask = Some(Vec::new());
        s.doc.project.insert_layer(0, layer, Some(source), false).unwrap();
    }

    paint_and_prepare_clone(&mut s, 0.125);
    assert_clone_sample(&mut s, Channel::Height);
}

#[test]
fn composite_clone_limits_the_paint_after_reversing_an_add_effect() {
    clone_add_effect(false);
}

#[test]
fn composite_clone_searches_the_reachable_height_of_a_masked_add_effect() {
    clone_add_effect(true);
}

fn clone_add_effect(masked: bool) {
    let mut s = clone_session(0.0);
    let paint = add(&mut s, "layer.add.paint", Value::Null);
    if masked {
        execute(&mut s, "effect.add.fill", &json!({"target":"mask","value":0.5})).unwrap();
        execute(&mut s, "layer.select", &json!({"layer":paint.0})).unwrap();
        execute(&mut s, "layer.set", &json!({"heightMask":{"enabled":true}})).unwrap();
    }

    execute(&mut s, "layer.blend", &json!({"channel":"height","opacity":0.5})).unwrap();
    s.tool.values.insert(Channel::Height, [0.75; 3]);
    execute(&mut s, "tool.strokeUv", &json!({"points":[[0.25,0.5],[0.75,0.5]]})).unwrap();
    let effect = execute(&mut s, "effect.add.paint", &json!({"target":"content"})).unwrap()["effect"].clone();
    execute(&mut s, "effect.set", &json!({"effect":effect,"channel":"height","blend":"Add"})).unwrap();

    paint_and_prepare_clone(&mut s, 0.5);
    assert_clone_sample(&mut s, Channel::Height);
}

#[test]
fn composite_clone_bounds_nested_instances_before_painting() {
    use texturecraft_engine::core::{Layer, LayerKind};

    let mut s = clone_session(0.2);
    let folders: Vec<_> = (0..5).map(|_| add(&mut s, "layer.add.group", Value::Null)).collect();
    add(&mut s, "layer.add.paint", Value::Null);
    paint_and_prepare_clone(&mut s, 0.4);

    // Every folder and its two instances draw all the levels below them again
    let mut instances = Vec::new();
    for source in folders {
        for _ in 0..2 {
            let id = s.doc.project.alloc_id();
            let layer = Layer::new(id, "linked", LayerKind::Instance { source }, &[]);
            s.doc.project.insert_layer(0, layer, Some(source), false).unwrap();
            instances.push(id);
        }
    }

    let before = s.history_labels();
    let error = s.begin_stroke_uv([0.75, 0.5].into(), 1.0).unwrap_err();
    assert!(error.to_string().contains("instances"));
    assert!(!s.stroke_active());
    assert_eq!(s.history_labels(), before);

    for id in instances {
        s.doc.project.layer_mut(id).unwrap().visible = false;
    }
    assert_clone_sample(&mut s, Channel::Height);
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
    assert_eq!(s.doc.project.layers[&fill].blend(Channel::Height).unwrap().opacity, 0.4);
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
