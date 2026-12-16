//! History steps name the setting they changed ("Fill projection: Rotation"), and one drag stays one step

use serde_json::{Value, json};
use texturecraft_engine::core::LayerId;
use texturecraft_engine::{Session, execute};

use crate::filter_support::{add_filter, session};

fn fill_layer(s: &mut Session) -> LayerId {
    LayerId(execute(s, "layer.add.fill", &json!({"color": [0.5, 0.5, 0.5]})).unwrap()["layer"].as_u64().unwrap())
}

fn run(s: &mut Session, command: &str, params: Value) {
    execute(s, command, &params).unwrap();
}

/// The labels of the steps made by `edits`
fn new_steps(s: &mut Session, edits: impl FnOnce(&mut Session)) -> Vec<String> {
    let before = s.history_labels().len();
    edits(s);
    s.history_labels().split_off(before)
}

/// Two labels that differ, both naming `general` and a setting
fn assert_two_named_steps(steps: &[String], general: &str) {
    assert_eq!(steps.len(), 2, "two settings, two steps: {steps:?}");
    assert_ne!(steps[0], steps[1], "each step names its own setting");
    for step in steps {
        let named = step.strip_prefix(general).and_then(|rest| rest.strip_prefix(": "));
        assert!(named.is_some_and(|setting| !setting.is_empty()), "{step:?} names a setting of {general}");
    }
}

#[test]
fn a_fills_rotation_then_its_scale_are_two_named_steps() {
    let mut s = session();
    let layer = fill_layer(&mut s).0;

    let steps = new_steps(&mut s, |s| {
        run(s, "layer.fill.projection", json!({"layer": layer, "rotation": 30}));
        run(s, "layer.fill.projection", json!({"layer": layer, "scale": [2, 2]}));
    });

    assert_two_named_steps(&steps, "Fill projection");
}

#[test]
fn one_drag_is_one_step_named_after_its_setting() {
    let mut s = session();
    let layer = fill_layer(&mut s).0;

    let steps = new_steps(&mut s, |s| {
        for (frame, degrees) in [10, 10, 20, 30].into_iter().enumerate() {
            run(s, "layer.fill.projection", json!({"layer": layer, "rotation": degrees, "merge": frame > 0}));
        }
    });
    let separate = new_steps(&mut s, |s| run(s, "layer.fill.projection", json!({"layer": layer, "rotation": 40})));

    assert_eq!(steps.len(), 1, "a drag, a still frame included, is one step: {steps:?}");
    assert_eq!(steps, separate, "named like a single change of that setting");
    assert_ne!(steps[0], "Fill projection");
}

#[test]
fn a_change_of_several_settings_keeps_the_general_name() {
    let mut s = session();
    let layer = fill_layer(&mut s).0;

    let steps = new_steps(&mut s, |s| run(s, "layer.fill.projection", json!({"layer": layer, "rotation": 30, "scale": [2, 2]})));

    assert_eq!(steps, ["Fill projection"]);
}

#[test]
fn a_layers_opacity_then_its_blend_mode_are_two_named_steps() {
    let mut s = session();
    let layer = fill_layer(&mut s).0;

    let steps = new_steps(&mut s, |s| {
        run(s, "layer.blend", json!({"layer": layer, "channel": "baseColor", "opacity": 0.5}));
        run(s, "layer.blend", json!({"layer": layer, "channel": "baseColor", "mode": "multiply"}));
    });

    assert_two_named_steps(&steps, "Layer blending");
}

#[test]
fn an_effects_sliders_are_named_steps() {
    let mut s = session();
    fill_layer(&mut s);
    let blur = add_filter(&mut s, json!({"filter": "blur"})).0;

    let steps = new_steps(&mut s, |s| {
        run(s, "effect.set", json!({"effect": blur, "intensity": 0.6}));
        run(s, "effect.set", json!({"effect": blur, "opacity": 0.5}));
    });

    assert_two_named_steps(&steps, "Edit effect");
}

#[test]
fn texture_set_settings_are_named_steps() {
    let mut s = session();

    let steps = new_steps(&mut s, |s| {
        run(s, "textureSet.settings", json!({"heightStrength": 2.0}));
        run(s, "textureSet.settings", json!({"normalMixing": "replace"}));
    });

    assert_two_named_steps(&steps, "Texture set settings");
}

#[test]
fn every_texture_set_setting_names_its_step() {
    let mut s = session();
    let edits = [
        json!({"description": "Rusty"}),
        json!({"heightStrength": 2.0}),
        json!({"normalMixing": "replace"}),
        json!({"aoMixing": "none"}),
        json!({"heightToNormal": "sharp"}),
        json!({"uvPadding": "3d"}),
        json!({"normalFormat": "directX"}),
    ];

    let steps = new_steps(&mut s, |s| {
        for edit in &edits {
            run(s, "textureSet.settings", edit.clone());
        }
    });

    assert_eq!(steps.len(), edits.len(), "one step per setting: {steps:?}");
    for step in &steps {
        assert!(step.strip_prefix("Texture set settings: ").is_some_and(|setting| !setting.is_empty()), "{step:?} names its setting");
    }
}

#[test]
fn a_decals_rotation_then_its_size_are_two_named_steps() {
    let mut s = session();
    let layer = fill_layer(&mut s).0;
    run(&mut s, "layer.fill.projection", json!({"layer": layer, "projection": "planar"}));
    run(&mut s, "layer.decal.set", json!({"layer": layer}));

    let steps = new_steps(&mut s, |s| {
        run(s, "layer.decal.set", json!({"layer": layer, "rotation": 30}));
        run(s, "layer.decal.set", json!({"layer": layer, "size": [0.5, 0.5]}));
    });

    assert_two_named_steps(&steps, "Edit decal");
}
