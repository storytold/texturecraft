//! Pattern looks through engine commands: picking a kind gives its look, `look` edits it, and patterns saved before keep drawing as they did

use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, EffectKind, LayerId, LayerKind, PatternLook, Procedural, ProceduralKind, Source};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

fn session() -> Session {
    Session::new_project("t", primitives::sphere(1.0, 16, 8), "builtin:sphere", None, 128).unwrap()
}

/// A fill layer whose roughness reads `kind` as a user picks it, and its id
fn pattern_fill(session: &mut Session, kind: &str) -> u64 {
    let layer = execute(session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(session, "layer.fill.set", &json!({"channel": "roughness", "procedural": kind})).unwrap();
    layer
}

fn roughness_pattern(session: &Session, layer: u64) -> Procedural {
    let LayerKind::Fill(fill) = &session.doc.project.layer(LayerId(layer)).unwrap().kind else { panic!("not a fill layer") };
    let Source::Procedural { pattern, .. } = fill.source(Channel::Roughness) else { panic!("the roughness is not a pattern") };
    pattern
}

/// A mask fill effect on a fresh paint layer reading `kind`, and its id
fn mask_pattern_fill(session: &mut Session, kind: &str) -> u64 {
    let layer = execute(session, "layer.add.paint", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(session, "effect.add.fill", &json!({"layer": layer, "target": "mask", "procedural": kind})).unwrap()["effect"].as_u64().unwrap()
}

fn mask_pattern(session: &Session, effect: u64) -> Procedural {
    let Some((_, effect)) = session.doc.project.effect(LayerId(effect)) else { panic!("no effect {effect}") };
    let EffectKind::Fill { source: Source::Procedural { pattern, .. }, .. } = &effect.kind else { panic!("the mask fill reads no pattern") };
    pattern.clone()
}

/// A fill layer whose roughness reads Clouds as saved before Clouds had a look, and its id
fn earlier_clouds_fill(session: &mut Session) -> u64 {
    let layer = pattern_fill(session, "Perlin noise");
    let LayerKind::Fill(fill) = &mut session.doc.project.layer_mut(LayerId(layer)).unwrap().kind else { panic!("not a fill layer") };
    let earlier = Source::Procedural { pattern: Procedural::new(ProceduralKind::Clouds), low: [0.2; 3], high: [0.7; 3], ramp: Vec::new() };
    fill.sources.insert(Channel::Roughness, earlier);
    layer
}

#[test]
fn picking_a_kind_gives_its_look_and_inspect_reports_it() {
    let mut session = session();
    let layer = pattern_fill(&mut session, "Clouds");
    let effect = mask_pattern_fill(&mut session, "Soft clouds");

    assert_eq!(roughness_pattern(&session, layer), Procedural::with_look(ProceduralKind::Clouds));
    assert_eq!(mask_pattern(&session, effect).look, PatternLook::default_for(ProceduralKind::SoftClouds));

    let report = execute(&mut session, "project.inspect", &Value::Null).unwrap().to_string();
    assert!(report.contains("\"look\":{\"disorder\":0.0}"), "project.inspect shows the look's controls: {report}");
}

#[test]
fn look_alone_edits_a_layer_fill_and_a_mask_fill_in_range() {
    let mut session = session();
    let layer = pattern_fill(&mut session, "Dark clouds");
    let effect = mask_pattern_fill(&mut session, "Clouds");

    execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "look": {"disorder": 0.4}})).unwrap();
    execute(&mut session, "effect.set", &json!({"effect": effect, "look": {"disorder": 3.0}})).unwrap();

    assert_eq!(roughness_pattern(&session, layer).look, Some(PatternLook::Clouds { disorder: 0.4 }));
    assert_eq!(mask_pattern(&session, effect).look, Some(PatternLook::Clouds { disorder: 1.0 }), "out of range is clamped");
    assert!(execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "look": {"crumple": 1.0}})).is_err(), "unknown control");

    let lookless = ProceduralKind::ALL.into_iter().find(|kind| PatternLook::default_for(*kind).is_none()).expect("a kind without a look");
    let without = pattern_fill(&mut session, lookless.label());
    assert!(
        execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": without, "look": {"disorder": 0.5}})).is_err(),
        "{lookless:?} has no look"
    );
}

#[test]
fn a_look_without_controls_reports_none_and_takes_no_edits() {
    let mut session = session();
    let layer = pattern_fill(&mut session, "Cells");

    let report = execute(&mut session, "project.inspect", &Value::Null).unwrap().to_string();
    assert!(report.contains("\"look\":{}"), "project.inspect shows a look with no controls: {report}");
    execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "look": {}})).unwrap();
    assert_eq!(roughness_pattern(&session, layer).look, Some(PatternLook::Cells));
    let refused = execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "look": {"disorder": 0.5}}));
    assert!(refused.unwrap_err().to_string().contains("unknown look control `disorder`"));
}

#[test]
fn look_edits_whole_number_and_toggle_controls() {
    let mut session = session();
    let layer = pattern_fill(&mut session, "Brushed lines");

    let look = json!({"rows": 9999, "vertical": true});
    execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "look": look})).unwrap();
    let Some(PatternLook::Brushed { length, rows, vertical }) = roughness_pattern(&session, layer).look else { panic!("a Brushed look") };

    assert_eq!((rows, vertical), (512, true), "rows past the range are clamped");
    let Some(PatternLook::Brushed { length: default_length, .. }) = PatternLook::default_for(ProceduralKind::Brushed) else { panic!("Brushed has a look") };
    assert_eq!(length, default_length, "a control not given stays");

    let look = json!({"rows": 64.0, "length": 0.0});
    execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "look": look})).unwrap();
    let Some(PatternLook::Brushed { length, rows, .. }) = roughness_pattern(&session, layer).look else { panic!("a Brushed look") };
    assert_eq!(
        (length, rows),
        (PatternLook::SHORTEST_STREAK, 64),
        "a whole-number control takes a number written as a float, and a length below the range is clamped"
    );
}

#[test]
fn a_signed_whole_number_control_crosses_zero_both_ways() {
    let mut session = session();
    let layer = pattern_fill(&mut session, "Stripes");
    let slant = |session: &Session| match roughness_pattern(session, layer).look {
        Some(PatternLook::Stripes { slant, .. }) => slant,
        look => panic!("a Stripes look, not {look:?}"),
    };

    execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "look": {"slant": 0}})).unwrap();
    execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "look": {"slant": -2}})).unwrap();
    assert_eq!(slant(&session), -2, "a negative slant takes after an upright one");

    execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "look": {"slant": 2.0}})).unwrap();
    assert_eq!(slant(&session), 2, "a slant written as a float takes after a negative one");
}

#[test]
fn a_pattern_saved_before_its_look_refuses_look_until_look_defaults() {
    let mut session = session();
    let layer = earlier_clouds_fill(&mut session);

    let refused = execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "look": {"disorder": 0.5}}));
    assert!(refused.is_err_and(|error| error.to_string().contains("lookDefaults")), "the error names the way to switch");

    execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "procedural": "Clouds", "lookDefaults": true, "scale": 4.3}))
        .unwrap();
    let LayerKind::Fill(fill) = &session.doc.project.layer(LayerId(layer)).unwrap().kind else { panic!("not a fill layer") };
    let Source::Procedural { pattern, low, high, .. } = fill.source(Channel::Roughness) else { panic!("the roughness is not a pattern") };

    assert_eq!(pattern.look, PatternLook::default_for(ProceduralKind::Clouds));
    assert_eq!(pattern.scale, 4.0, "a scale beside lookDefaults applies after it, as whole repeats");
    assert_eq!((low, high), ([0.2; 3], [0.7; 3]), "switching keeps the two values");
}

#[test]
fn a_scale_on_a_look_is_rounded_into_its_range() {
    let mut session = session();
    let layer = pattern_fill(&mut session, "Clouds");

    execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "scale": 4.3})).unwrap();
    assert_eq!(roughness_pattern(&session, layer).scale, 4.0);

    execute(&mut session, "layer.fill.set", &json!({"channel": "roughness", "layer": layer, "scale": 40.0})).unwrap();
    assert_eq!(roughness_pattern(&session, layer).scale, 8.0);
}

#[test]
fn built_in_smart_masks_materials_and_finishes_keep_the_earlier_drawing() {
    let mut session = session();
    let layer = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "mask.smart.apply", &json!({"name": "dust_cavities", "layer": layer})).unwrap();
    execute(&mut session, "effect.add.filter", &json!({"filter": "MatFinish Raw"})).unwrap();
    execute(&mut session, "material.apply", &json!({"material": "brass"})).unwrap();

    let saved = serde_json::to_string(&session.doc.project).unwrap();
    assert!(saved.contains("Clouds"), "the built-ins read Clouds");
    assert!(!saved.contains("\"look\""), "no built-in pattern has a look");
}

#[test]
fn a_filter_input_picks_a_kind_with_its_look() {
    let mut session = session();
    execute(&mut session, "layer.add.fill", &json!({"color": [0.5, 0.5, 0.5]})).unwrap();
    let effect = crate::filter_support::add_filter(&mut session, json!({"filter": "warp"}));

    execute(&mut session, "layer.fill.set", &json!({"effect": effect.0, "input": "customNoise", "procedural": "Fine noise"})).unwrap();

    let (_, warp) = session.doc.project.effect(effect).unwrap();
    let Some(Source::Procedural { pattern, .. }) = warp.inputs.get("customNoise") else { panic!("the custom noise reads no pattern") };
    assert_eq!(*pattern, Procedural::with_look(ProceduralKind::Noise));
}

#[test]
fn a_mask_pattern_saved_before_its_look_switches_on_look_defaults_and_keeps_its_values() {
    let mut session = session();
    let effect = mask_pattern_fill(&mut session, "Perlin noise");
    let earlier = Source::Procedural { pattern: Procedural::new(ProceduralKind::Clouds), low: [0.2; 3], high: [0.7; 3], ramp: Vec::new() };
    let EffectKind::Fill { source, .. } = &mut session.doc.project.effect_mut(LayerId(effect)).unwrap().kind else { panic!("not a fill effect") };
    *source = earlier;

    let refused = execute(&mut session, "effect.set", &json!({"effect": effect, "look": {"disorder": 0.5}}));
    assert!(refused.is_err_and(|error| error.to_string().contains("lookDefaults")), "the error names the way to switch");
    assert_eq!(mask_pattern(&session, effect), Procedural::new(ProceduralKind::Clouds), "a refused edit changes nothing");

    execute(&mut session, "effect.set", &json!({"effect": effect, "procedural": "Clouds", "lookDefaults": true})).unwrap();

    assert_eq!(mask_pattern(&session, effect), Procedural::with_look(ProceduralKind::Clouds), "the kind's look at its own scale");
    let (_, fill) = session.doc.project.effect(LayerId(effect)).unwrap();
    let EffectKind::Fill { source: Source::Procedural { low, high, .. }, .. } = &fill.kind else { panic!("the mask fill reads no pattern") };
    assert_eq!((*low, *high), ([0.2; 3], [0.7; 3]), "switching keeps the two values");
}
