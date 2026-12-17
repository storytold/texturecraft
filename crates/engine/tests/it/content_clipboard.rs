//! Paint and content effects can be pasted without replacing layer metadata.

use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, LayerId};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};
use texturecraft_texel::TileImage;

#[test]
fn content_paste_preserves_target_and_undoes_in_one_step() {
    let mut session = Session::new_project("Clipboard", primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
    let add = |session: &mut Session| LayerId(execute(session, "layer.add.paint", &Value::Null).unwrap()["layer"].as_u64().unwrap());
    let source = add(&mut session);
    let mut paint = TileImage::new(128, 128, 4);
    paint.set(12, 14, &[65535, 0, 0, 65535]);
    session.doc.pixels.layers.insert((source, Channel::BaseColor), paint);
    execute(&mut session, "effect.add.paint", &json!({"layer": source.0, "target": "content"})).unwrap();
    execute(&mut session, "layer.copyContent", &json!({"layer": source.0})).unwrap();
    let target = add(&mut session);
    execute(&mut session, "mask.add.black", &json!({"layer": target.0})).unwrap();
    let before = session.doc.project.layer(target).unwrap().clone();
    let steps = session.history_labels().len();

    execute(&mut session, "layer.pasteContent", &json!({"layer": target.0})).unwrap();

    let after = session.doc.project.layer(target).unwrap();
    assert_eq!(after.name, before.name);
    assert_eq!(after.channels, before.channels);
    assert_eq!(after.mask, before.mask);
    assert_eq!(after.geometry_mask, before.geometry_mask);
    assert_eq!(after.content_effects.len(), 1);
    assert_ne!(after.content_effects[0].id, session.doc.project.layer(source).unwrap().content_effects[0].id);
    assert_eq!(session.doc.pixels.layer(target, Channel::BaseColor).unwrap().get(12, 14), [65535, 0, 0, 65535]);
    assert_eq!(session.history_labels().len(), steps + 1);

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(session.doc.project.layer(target).unwrap(), &before);
    assert!(session.doc.pixels.layer(target, Channel::BaseColor).is_none());
    assert!(session.doc.pixels.layer(source, Channel::BaseColor).is_some());
}

#[test]
fn replaced_image_resource_refuses_paste_without_an_edit() {
    let mut session = Session::new_project("Clipboard", primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
    let add = |session: &mut Session| LayerId(execute(session, "layer.add.paint", &Value::Null).unwrap()["layer"].as_u64().unwrap());
    let source = add(&mut session);
    execute(&mut session, "mask.add.bitmap", &json!({"layer": source.0, "alpha": "scratches"})).unwrap();
    let image = session.doc.resources.keys().next().unwrap().clone();
    execute(&mut session, "effect.add.paint", &json!({"layer": source.0, "target": "content"})).unwrap();
    let effect = &mut session.doc.project.layer_mut(source).unwrap().content_effects[0];
    effect.inputs.insert("test".into(), texturecraft_engine::core::Source::image(&image));
    execute(&mut session, "layer.copyContent", &json!({"layer": source.0})).unwrap();
    let target = add(&mut session);
    session.doc.resources.insert(image, std::sync::Arc::new(vec![1, 2, 3]));
    let before = session.doc.project.layer(target).unwrap().clone();
    let steps = session.history_labels().len();

    assert!(execute(&mut session, "layer.pasteContent", &json!({"layer": target.0})).is_err());
    assert_eq!(session.doc.project.layer(target).unwrap(), &before);
    assert_eq!(session.history_labels().len(), steps);
}

#[test]
fn external_anchor_is_checked_at_the_destination_before_paste() {
    use texturecraft_engine::core::{Channel, Source};

    let mut session = Session::new_project("Clipboard", primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
    let add = |session: &mut Session| LayerId(execute(session, "layer.add.paint", &Value::Null).unwrap()["layer"].as_u64().unwrap());
    let below = add(&mut session);
    let anchor_layer = add(&mut session);
    let anchor = execute(&mut session, "effect.add.anchor", &json!({"layer": anchor_layer.0, "target": "content"})).unwrap()["effect"].as_u64().unwrap();
    let source = add(&mut session);
    execute(&mut session, "effect.add.paint", &json!({"layer": source.0, "target": "content"})).unwrap();
    session.doc.project.layer_mut(source).unwrap().content_effects[0]
        .inputs
        .insert("test".into(), Source::Anchor { anchor: LayerId(anchor), channel: Channel::Height, ramp: Vec::new() });
    execute(&mut session, "layer.copyContent", &json!({"layer": source.0})).unwrap();
    let above = add(&mut session);
    let before = session.doc.project.layer(below).unwrap().clone();
    let steps = session.history_labels().len();

    assert!(execute(&mut session, "layer.pasteContent", &json!({"layer": below.0})).is_err());
    assert_eq!(session.doc.project.layer(below).unwrap(), &before);
    assert_eq!(session.history_labels().len(), steps);

    execute(&mut session, "layer.pasteContent", &json!({"layer": above.0})).unwrap();
    assert_eq!(session.doc.project.layer(above).unwrap().content_effects[0].inputs["test"].anchor(), Some(LayerId(anchor)));
    let before_anchor = session.doc.project.layer(anchor_layer).unwrap().clone();
    let steps = session.history_labels().len();
    assert!(execute(&mut session, "layer.pasteContent", &json!({"layer": anchor_layer.0})).is_err());
    assert_eq!(session.doc.project.layer(anchor_layer).unwrap(), &before_anchor);
    assert_eq!(session.history_labels().len(), steps);
}

#[test]
fn copied_anchor_gets_a_fresh_id_without_redirecting_external_readers() {
    use texturecraft_engine::core::EffectKind;

    let mut session = Session::new_project("Clipboard", primitives::material_ball(), "builtin:material_ball", None, 128).unwrap();
    let add = |session: &mut Session| LayerId(execute(session, "layer.add.paint", &Value::Null).unwrap()["layer"].as_u64().unwrap());
    let source = add(&mut session);
    let anchor = LayerId(execute(&mut session, "effect.add.anchor", &json!({"layer": source.0, "target": "content"})).unwrap()["effect"].as_u64().unwrap());
    let reader = add(&mut session);
    execute(&mut session, "mask.add.black", &json!({"layer": reader.0})).unwrap();
    let read = LayerId(
        execute(&mut session, "effect.add.fill", &json!({"layer": reader.0, "target": "mask", "anchor": anchor.0})).unwrap()["effect"].as_u64().unwrap(),
    );
    execute(&mut session, "layer.copyContent", &json!({"layer": source.0})).unwrap();
    let target = add(&mut session);
    let before = session.doc.project.layer(target).unwrap().clone();
    let reader_before = session.doc.project.effect(read).unwrap().1.clone();
    let steps = session.history_labels().len();

    execute(&mut session, "layer.pasteContent", &json!({"layer": target.0})).unwrap();

    let copied = &session.doc.project.layer(target).unwrap().content_effects[0];
    assert!(matches!(copied.kind, EffectKind::Anchor));
    assert_ne!(copied.id, anchor);
    assert_eq!(session.doc.project.effect(read).unwrap().1, &reader_before);
    assert!(reader_before.reads(Some(anchor)));
    assert_eq!(session.history_labels().len(), steps + 1);
    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(session.doc.project.layer(target).unwrap(), &before);
    assert_eq!(session.doc.project.effect(read).unwrap().1, &reader_before);
}
