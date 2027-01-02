//! Copies of a folder read the anchor points and instance sources inside the copy, not those of the original.

use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, LayerId, LayerKind, Source};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

fn session() -> Session {
    Session::new_project("t", primitives::material_ball().unwrap(), "builtin:material_ball", None, 256).unwrap()
}

fn id(value: Value, key: &str) -> LayerId {
    LayerId(value[key].as_u64().unwrap())
}

/// A folder with a fill at height 0.4 that holds an anchor point, and above it a fill that reads the anchor's height as its
/// roughness and in its mask, with an instance of the lower fill on top.
fn folder(s: &mut Session) -> LayerId {
    let low = id(execute(s, "layer.add.fill", &json!({"height": 0.4})).unwrap(), "layer");
    let anchor = id(execute(s, "effect.add.anchor", &json!({"layer": low.0})).unwrap(), "effect");
    let reader = id(execute(s, "layer.add.fill", &Value::Null).unwrap(), "layer");
    execute(s, "layer.blend", &json!({"layer": reader.0, "channel": "all", "enabled": false})).unwrap();
    execute(s, "layer.fill.set", &json!({"layer": reader.0, "channel": "roughness", "anchor": anchor.0, "anchorChannel": "height"})).unwrap();
    execute(s, "effect.add.fill", &json!({"layer": reader.0, "target": "mask", "anchor": anchor.0, "anchorChannel": "height"})).unwrap();
    let instance = id(execute(s, "layer.instance", &json!({"layer": low.0})).unwrap(), "layer");
    execute(s, "layer.visible", &json!({"layer": instance.0, "visible": false})).unwrap();
    id(execute(s, "layer.group", &json!({"layers": [instance.0, reader.0, low.0]})).unwrap(), "layer")
}

/// Every link in folder `root` leads to a layer or an anchor point in it; the number of links.
fn links_inside(s: &Session, root: LayerId) -> usize {
    let project = &s.doc.project;
    let inside = project.layer(root).unwrap().children().to_vec();
    let mut links = 0;
    for &child in &inside {
        let layer = project.layer(child).unwrap();
        if let LayerKind::Instance { source } = layer.kind {
            assert!(inside.contains(&source), "the instance draws layer {} outside {inside:?}", source.0);
            links += 1;
        }

        let in_fill = match &layer.kind {
            LayerKind::Fill(fill) => fill
                .sources
                .values()
                .filter_map(|source| match source {
                    Source::Anchor { anchor, .. } => Some(*anchor),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let in_mask = layer.mask.iter().flat_map(|mask| &mask.effects).flat_map(|effect| effect.kind.anchors_read()).map(|(anchor, _)| anchor);
        for anchor in in_fill.into_iter().chain(in_mask) {
            let owner = project.effect(anchor).map(|(owner, _)| owner);
            assert!(owner.is_some_and(|owner| inside.contains(&owner)), "anchor {} is on {owner:?}, outside {inside:?}", anchor.0);
            links += 1;
        }
    }
    links
}

/// Roughness in the middle of texture set `ts`, where only the readers write it.
fn roughness(s: &mut Session, ts: usize) -> f32 {
    s.update();
    let (width, height) = s.caches[ts].size;
    s.caches[ts].composite.value(Channel::Roughness, width / 2, height / 2)[0]
}

#[test]
fn a_smart_material_keeps_the_links_between_its_layers() {
    let mut s = session();
    let original = folder(&mut s);
    assert_eq!(links_inside(&s, original), 3);
    let saved = s.smart_material_bytes(original, "Linked").unwrap();

    // Another project, where the numbers of the saved layers belong to other layers
    let mut other = session();
    for _ in 0..3 {
        let layer = id(execute(&mut other, "layer.add.fill", &json!({"height": 0.9})).unwrap(), "layer");
        execute(&mut other, "effect.add.anchor", &json!({"layer": layer.0})).unwrap();
        execute(&mut other, "layer.blend", &json!({"layer": layer.0, "channel": "roughness", "enabled": false})).unwrap();
    }

    let loaded = other.add_smart_material_bytes(&saved).unwrap();
    assert_eq!(links_inside(&other, loaded), 3);
    let (first, loaded) = (roughness(&mut s, 0), roughness(&mut other, 0));
    assert!(first > 0.0 && (first - loaded).abs() < 2e-3, "looks the same: {first}, loaded {loaded}");
}

#[test]
fn a_copied_folder_reads_its_own_anchor_points() {
    let mut s = session();
    let original = folder(&mut s);
    let copy = id(execute(&mut s, "layer.duplicate", &json!({"layer": original.0})).unwrap(), "layer");
    assert_eq!(links_inside(&s, copy), 3);
    assert_eq!(links_inside(&s, original), 3, "the original keeps its links");

    let copies = execute(&mut s, "layer.instantiateAll", &json!({"layer": original.0, "copy": true})).unwrap();
    for copy in copies["layers"].as_array().unwrap() {
        assert_eq!(links_inside(&s, LayerId(copy.as_u64().unwrap())), 3);
    }
    let (first, copied) = (roughness(&mut s, 0), roughness(&mut s, 1));
    assert!(first > 0.0 && (first - copied).abs() < 2e-3, "looks the same: {first}, copied {copied}");
}

/// A link to something outside the copied layers still leads there.
#[test]
fn a_copied_layer_keeps_reading_an_anchor_point_outside_it() {
    let mut s = session();
    let original = folder(&mut s);
    let reader = s.doc.project.layer(original).unwrap().children()[1];
    let copy = id(execute(&mut s, "layer.duplicate", &json!({"layer": reader.0})).unwrap(), "layer");
    let anchors = |layer: LayerId| s.doc.project.layer(layer).unwrap().mask.as_ref().unwrap().effects[0].kind.anchors_read();
    assert_eq!(anchors(copy), anchors(reader));
}
