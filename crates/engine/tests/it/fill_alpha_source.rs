//! A library alpha as a fill channel's source through `layer.fill.set {alpha}`: its picture becomes one image resource the channel reads

use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, LayerId, LayerKind, Source};
use texturecraft_engine::fill_alpha::{library_alpha_of, resource_name};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::paint::alphas;
use texturecraft_engine::{Session, execute};

fn fill() -> (Session, LayerId) {
    let mut session = Session::new_project("t", primitives::sphere(1.0, 16, 8), "builtin:sphere", None, 128).unwrap();
    let layer = LayerId(execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap());
    (session, layer)
}

fn source(session: &Session, layer: LayerId, channel: Channel) -> Source {
    match &session.doc.project.layer(layer).unwrap().kind {
        LayerKind::Fill(fill) => fill.source(channel),
        other => panic!("not a fill: {other:?}"),
    }
}

#[test]
fn an_alpha_becomes_the_channels_image_once_and_its_set_is_one_undo_step() {
    let (mut session, layer) = fill();
    let scratches = alphas::find("scratches").unwrap();
    let name = resource_name(scratches);
    let set = |session: &mut Session, channel: &str, alpha: &str| {
        execute(session, "layer.fill.set", &json!({"layer": layer.0, "channel": channel, "alpha": alpha})).unwrap();
    };
    set(&mut session, "roughness", "Scratches");

    assert_eq!(source(&session, layer, Channel::Roughness), Source::image(name.clone()));
    assert!(session.doc.resources.contains_key(&name), "the alpha's picture is a project resource, so the project saves it");

    let image = session.images.get(&name).expect("the channel's image is decoded");
    assert_eq!((image.width, image.height), (alphas::BASE as u32, alphas::BASE as u32));
    assert_eq!(library_alpha_of(&name).map(|alpha| alpha.id.as_str()), Some("scratches"), "the slot can name the alpha it came from");
    assert!(library_alpha_of("scratches.png").is_none(), "an imported image is not a library alpha");

    let history = session.history_labels();
    set(&mut session, "roughness", "scratches");
    assert_eq!(session.history_labels(), history, "selecting an alpha whose resource is already present is a no-op");

    // One undo takes the source and the resource back together
    execute(&mut session, "edit.undo", &Value::Null).unwrap();

    assert_eq!(source(&session, layer, Channel::Roughness), Source::uniform_of(Channel::Roughness));
    assert!(!session.doc.resources.contains_key(&name), "undo takes the resource back with the source");

    // The same alpha on a second channel reads the same resource
    set(&mut session, "roughness", "Scratches");
    let count = session.doc.resources.len();
    set(&mut session, "metallic", "scratches");

    assert_eq!(source(&session, layer, Channel::Metallic), Source::image(name.clone()));
    assert_eq!(session.doc.resources.len(), count);
}

#[test]
fn restoring_a_missing_alpha_resource_is_an_undoable_fill_change() {
    let (mut session, layer) = fill();
    let alpha = alphas::find("scratches").unwrap();
    let name = resource_name(alpha);
    let set_alpha = |session: &mut Session| {
        execute(session, "layer.fill.set", &json!({"layer": layer.0, "channel": "roughness", "alpha": alpha.id})).unwrap();
    };

    set_alpha(&mut session);
    let original_source = source(&session, layer, Channel::Roughness);
    assert!(session.doc.resources.contains_key(&name));

    execute(&mut session, "resource.remove", &json!({"name": name})).unwrap();
    assert_eq!(source(&session, layer, Channel::Roughness), original_source, "removing the resource leaves the fill source in place");
    assert!(!session.doc.resources.contains_key(&name));

    let history = session.history_labels().len();
    set_alpha(&mut session);

    assert_eq!(source(&session, layer, Channel::Roughness), original_source, "the selected source need not change");
    assert!(session.doc.resources.contains_key(&name), "picking the alpha restores its image resource");
    assert_eq!(session.history_labels().len(), history + 1, "the restored resource is recorded as one undoable change");

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(source(&session, layer, Channel::Roughness), original_source);
    assert!(!session.doc.resources.contains_key(&name), "undo removes the restored resource");
}

#[test]
fn adding_the_canonical_alpha_is_undoable_when_a_numbered_alias_already_exists() {
    let (mut session, layer) = fill();
    let alpha = alphas::find("scratches").unwrap();
    let canonical = resource_name(alpha);
    let imported = texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[0.25; 4]).unwrap();
    session.doc.resources.insert(canonical.clone(), std::sync::Arc::new(imported));
    session.sync_images();

    execute(&mut session, "layer.fill.set", &json!({"layer": layer.0, "channel": "metallic", "image": canonical})).unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": layer.0, "channel": "roughness", "alpha": alpha.id})).unwrap();
    let alias = format!("alpha_{}.2.png", alpha.id);
    assert_eq!(source(&session, layer, Channel::Roughness), Source::image(alias.clone()));
    assert!(session.library_alpha(&alias).is_some());

    execute(&mut session, "resource.remove", &json!({"name": canonical})).unwrap();
    let history = session.history_labels().len();
    execute(&mut session, "layer.fill.set", &json!({"layer": layer.0, "channel": "metallic", "alpha": alpha.id})).unwrap();

    assert_eq!(source(&session, layer, Channel::Metallic), Source::image(canonical.clone()));
    assert!(session.library_alpha(&canonical).is_some(), "the newly inserted canonical name is recognized as the library alpha");
    assert_eq!(session.history_labels().len(), history + 1, "the added resource has an undo record even while its numbered alias exists");

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert!(!session.doc.resources.contains_key(&canonical), "undo removes just the newly restored canonical resource");
    assert_eq!(source(&session, layer, Channel::Metallic), Source::image(canonical));
}

#[test]
fn an_unknown_alpha_changes_nothing() {
    let (mut session, layer) = fill();
    let before = session.doc.resources.len();
    assert!(execute(&mut session, "layer.fill.set", &json!({"layer": layer.0, "channel": "roughness", "alpha": "no such alpha"})).is_err());

    assert_eq!(source(&session, layer, Channel::Roughness), Source::uniform_of(Channel::Roughness));
    assert_eq!(session.doc.resources.len(), before);

    // No undo step either: the next undo takes back the added layer
    execute(&mut session, "edit.undo", &Value::Null).unwrap();

    assert!(session.doc.project.layer(layer).is_err(), "the refused set added no undo step");
}

#[test]
fn an_import_and_a_legacy_resource_keep_their_own_pixels_when_picking_an_alpha() {
    let alpha = alphas::find("round_soft").unwrap();
    let reserved = resource_name(alpha);
    let image_bytes = texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[0.25; 4]).unwrap();

    for legacy in [true, false] {
        let (mut session, layer) = fill();
        let imported = if legacy {
            session.doc.resources.insert(reserved.clone(), std::sync::Arc::new(image_bytes.clone()));
            session.sync_images();
            reserved.clone()
        } else {
            session.import_resource_bytes(&reserved, image_bytes.clone()).unwrap()
        };
        execute(&mut session, "layer.fill.set", &json!({"layer": layer.0, "channel": "metallic", "image": imported})).unwrap();

        execute(&mut session, "layer.fill.set", &json!({"layer": layer.0, "channel": "roughness", "alpha": alpha.id})).unwrap();

        let Source::Image { name, .. } = source(&session, layer, Channel::Roughness) else { panic!("alpha image") };
        assert_ne!(name, imported, "the library picture must have a separate resource");
        assert_eq!(session.images[&name].width as usize, alphas::BASE);
        assert_eq!(session.doc.resources[&imported].as_slice(), image_bytes);
        assert_eq!(source(&session, layer, Channel::Metallic), Source::image(imported.clone()));

        let reopened = Session::from_project_file(session.project_file()).unwrap();

        assert!(reopened.library_alpha(&imported).is_none());
        assert_eq!(reopened.library_alpha(&name).unwrap().id, alpha.id);
    }
}
