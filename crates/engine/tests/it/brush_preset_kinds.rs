//! Tool and material presets (`brush.preset.store {kind}`): a tool preset brings back the whole tool, a material preset only the
//! material, and brush files saved before kinds existed still load as brushes

use serde_json::{Value, json};
use texturecraft_engine::brush_preset_cmds::PresetKind;
use texturecraft_engine::core::Channel;
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

fn session() -> Session {
    Session::new_project("t", primitives::material_ball(), "builtin:material_ball", None, 128).unwrap()
}

fn run(s: &mut Session, id: &str, params: Value) -> Value {
    execute(s, id, &params).unwrap_or_else(|error| panic!("{id} {params}: {error:?}"))
}

fn png() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 200, 200, 255]));
    let mut bytes = Vec::new();
    image.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
    bytes
}

/// A session whose tool has a stencil placement, a shelf material with a picture on roughness, a varying alpha and roughness only
fn dressed_tool() -> Session {
    let mut s = session();
    let picture = s.import_resource_bytes("rough.png", png()).unwrap();
    run(
        &mut s,
        "tool.brush",
        json!({"size": 40, "hardness": 30, "alphaVariation": {"order": "inOrderPerStamp", "alphas": [{"shape": "Star"}, {"shape": "Square"}]}}),
    );
    run(&mut s, "tool.material", json!({"material": "cobblestone"}));
    run(&mut s, "tool.channel.source", json!({"channel": "roughness", "source": {"Image": {"name": picture}}}));
    run(&mut s, "tool.stencil", json!({"image": picture, "center": [0.3, -0.2], "scale": 1.5, "rotation": 30}));
    s.tool.enabled = [Channel::BaseColor, Channel::Roughness].into_iter().collect();
    s
}

/// A fresh session holding `from`'s saved presets, with `picture` imported under the same name when given
fn with_presets_of(from: &Session, picture: bool) -> Session {
    let mut s = session();
    if picture {
        s.import_resource_bytes("rough.png", png()).unwrap();
    }
    s.brush_presets.list = from.brush_presets.list.clone();
    s
}

#[test]
fn a_tool_preset_brings_back_the_brush_stencil_placement_and_material() {
    let mut saved = dressed_tool();
    run(&mut saved, "brush.preset.store", json!({"name": "Rough stamp", "kind": "tool"}));
    let mut s = with_presets_of(&saved, true);
    run(&mut s, "tool.stencil", json!({"image": "rough.png"}));

    let reply = run(&mut s, "brush.preset.apply", json!({"preset": "Rough stamp"}));

    assert_eq!(s.tool.brush, saved.tool.brush, "the brush, its alpha variation included");
    assert_eq!(
        s.tool.stencil.as_ref().map(|stencil| stencil.look()),
        saved.tool.stencil.as_ref().map(|stencil| stencil.look()),
        "the stencil moves where it was"
    );
    assert_eq!((&s.tool.material, &s.tool.values, &s.tool.channel_sources), (&saved.tool.material, &saved.tool.values, &saved.tool.channel_sources));
    assert_eq!(s.tool.enabled, saved.tool.enabled);
    assert!(reply.get("skipped").is_none(), "{reply}");
}

#[test]
fn a_material_preset_leaves_the_brush_alone() {
    let mut saved = dressed_tool();
    run(&mut saved, "brush.preset.store", json!({"name": "Cobbles", "kind": "material"}));
    let mut s = with_presets_of(&saved, true);
    run(&mut s, "tool.brush", json!({"size": 7, "hardness": 90}));
    let brush = s.tool.brush.clone();
    let stencil_look = s.tool.stencil_look;

    run(&mut s, "brush.preset.apply", json!({"preset": "Cobbles"}));

    assert_eq!(s.tool.brush, brush, "the stroke stays");
    assert_eq!(s.tool.stencil_look, stencil_look);
    assert_eq!((&s.tool.material, &s.tool.channel_sources), (&saved.tool.material, &saved.tool.channel_sources), "the material comes back");
    assert_eq!(s.tool.enabled, saved.tool.enabled);
}

#[test]
fn pictures_missing_from_the_project_are_left_out_and_named() {
    let mut saved = dressed_tool();
    run(&mut saved, "tool.brush", json!({"alphaVariation": {"order": "inOrderPerStamp", "alphas": [{"shape": "Star"}, {"image": "rough.png"}]}}));
    run(&mut saved, "brush.preset.store", json!({"name": "Rough stamp", "kind": "tool"}));
    let mut s = with_presets_of(&saved, false);

    let reply = run(&mut s, "brush.preset.apply", json!({"preset": "Rough stamp"}));

    assert_eq!(reply["skipped"], json!(["rough.png", "rough.png"]), "the roughness picture and the varied alpha");
    assert!(s.tool.channel_sources.is_empty());
    assert_eq!(s.tool.brush.alpha_variation.alphas.len(), 1);
    assert_eq!(s.tool.material, saved.tool.material, "the rest of the material still applies");
}

#[test]
fn names_are_shared_by_every_kind_and_the_list_tells_the_kinds_apart() {
    let mut s = dressed_tool();
    for (name, kind) in [("Tool one", "tool"), ("Brush one", "brush"), ("Material one", "material")] {
        run(&mut s, "brush.preset.store", json!({"name": name, "kind": kind}));
    }
    assert!(execute(&mut s, "brush.preset.store", &json!({"name": "tool ONE", "kind": "material"})).is_err(), "one name, one file");
    assert!(execute(&mut s, "brush.preset.store", &json!({"name": "Other", "kind": "sometimes"})).is_err());

    let listed = run(&mut s, "brush.preset.list", json!({}));
    let kind_of = |name: &str| listed.as_array().unwrap().iter().find(|preset| preset["id"] == name).map(|preset| preset["kind"].clone());
    assert_eq!([kind_of("Tool one"), kind_of("Brush one"), kind_of("Material one")], [Some(json!("tool")), Some(json!("brush")), Some(json!("material"))]);
}

#[test]
fn saved_kinds_come_back_from_the_folder_and_from_a_loaded_file() {
    let dir = std::env::temp_dir().join(format!("tc-preset-kinds-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut saved = dressed_tool();
    assert!(saved.load_brush_presets(dir.clone()).is_empty());
    run(&mut saved, "brush.preset.store", json!({"name": "Cobbles", "kind": "material"}));
    let file = std::env::temp_dir().join(format!("tc-preset-kinds-{}.tcbrush", std::process::id()));
    run(&mut saved, "brush.preset.export", json!({"name": "Cobbles", "path": file.to_str().unwrap()}));

    let mut restarted = session();
    restarted.import_resource_bytes("rough.png", png()).unwrap();
    assert!(restarted.load_brush_presets(dir.clone()).is_empty());
    assert_eq!(restarted.brush_presets.list.iter().map(|preset| preset.kind).collect::<Vec<_>>(), [PresetKind::Material]);

    let brush = restarted.tool.brush.clone();
    run(&mut restarted, "brush.preset.load", json!({"path": file.to_str().unwrap()}));
    assert_eq!(restarted.tool.brush, brush, "a loaded material file applies as a material");
    assert_eq!(restarted.tool.channel_sources, saved.tool.channel_sources);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn brush_files_saved_before_kinds_load_as_brushes() {
    let dir = std::env::temp_dir().join(format!("tc-preset-old-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = dressed_tool();
    run(&mut s, "brush.preset.store", json!({"name": "Old"}));
    let mut old = serde_json::to_value(&s.brush_presets.list[0]).unwrap();
    assert!(old.get("kind").is_none() && old.get("material").is_none(), "a brush is written as before: {old}");
    old.as_object_mut().unwrap().remove("channels");
    std::fs::write(dir.join("Old.tcbrush"), serde_json::to_vec(&old).unwrap()).unwrap();

    let mut fresh = session();
    assert!(fresh.load_brush_presets(dir.clone()).is_empty());
    run(&mut fresh, "brush.preset.apply", json!({"preset": "Old"}));

    assert_eq!(fresh.tool.brush, s.tool.brush);
    assert!(fresh.tool.material.is_none(), "an old brush brings no material");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn brush_files_saved_before_alpha_resolution_paint_as_auto() {
    let dir = std::env::temp_dir().join(format!("tc-preset-resolution-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = session();
    run(&mut s, "brush.preset.store", json!({"name": "Old"}));
    let mut old = serde_json::to_value(&s.brush_presets.list[0]).unwrap();
    old["brush"].as_object_mut().unwrap().remove("alpha_resolution");
    let file = dir.join("Old.tcbrush");
    std::fs::write(&file, serde_json::to_vec(&old).unwrap()).unwrap();

    let mut fresh = session();
    assert!(fresh.load_brush_presets(dir.clone()).is_empty());
    run(&mut fresh, "brush.preset.apply", json!({"preset": "Old"}));
    assert_eq!(run(&mut fresh, "tool.brush", json!({}))["alphaResolution"], "auto", "applied: the live brush gets the Auto the band shows");

    let mut loaded = session();
    run(&mut loaded, "brush.preset.load", json!({"path": file.to_str().unwrap()}));
    assert_eq!(run(&mut loaded, "tool.brush", json!({}))["alphaResolution"], "auto", "loaded from a file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_material_file_paints_its_values_within_the_brush_ranges() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = session();
    run(&mut s, "brush.preset.store", json!({"name": "Edited", "kind": "material"}));
    let mut edited = serde_json::to_value(&s.brush_presets.list[0]).unwrap();
    for value in edited["material"]["values"].as_object_mut().unwrap().values_mut() {
        *value = json!([40.0, -40.0, 40.0]);
    }
    let file = dir.path().join("Edited.tcbrush");
    std::fs::write(&file, serde_json::to_vec(&edited).unwrap()).unwrap();

    run(&mut s, "brush.preset.load", json!({"path": file.to_str().unwrap()}));

    let in_range = |channel: &Channel, component: &f32| if *channel == Channel::Height { component.abs() <= 1.0 } else { (0.0..=1.0).contains(component) };
    assert!(s.tool.values.iter().all(|(channel, value)| value.iter().all(|component| in_range(channel, component))), "{:?}", s.tool.values);
}
