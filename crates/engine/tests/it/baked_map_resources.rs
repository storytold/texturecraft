//! Baked mesh maps appear as live project image resources after baking, update in place on rebake,
//! survive removing unused resources, and disappear when cleared or undone

use serde_json::{Value, json};
use texturecraft_engine::core::{BakedMap, Channel, EffectKind, LayerId, LayerKind, Source};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, StencilState, execute};

const RESOLUTION: u32 = 128;

fn plane_session() -> Session {
    Session::new_project("Baked resources", primitives::plane(2.0, 1), "builtin:plane", None, RESOLUTION).unwrap()
}

fn material_ball_session() -> Session {
    Session::new_project("Ball", primitives::material_ball(), "builtin:material_ball", None, RESOLUTION).unwrap()
}

fn listed_names(session: &mut Session) -> Vec<String> {
    execute(session, "resource.list", &Value::Null).unwrap().as_array().unwrap().iter().map(|entry| entry["name"].as_str().unwrap().to_string()).collect()
}

#[test]
fn baking_exposes_each_sets_maps_in_resource_list_and_image_pickers() {
    let mut session = material_ball_session();
    assert!(listed_names(&mut session).is_empty());
    assert!(session.image_resource_names().is_empty());

    execute(&mut session, "bake.run", &json!({"ts": "all", "resolution": 32, "maps": ["ambientOcclusion", "curvature"], "dilation": 0, "ao": {"rays": 4}}))
        .unwrap();

    let expected = ["Ball_ambientOcclusion", "Ball_curvature", "Base_ambientOcclusion", "Base_curvature"];
    let listed = execute(&mut session, "resource.list", &Value::Null).unwrap();
    let names = listed_names(&mut session);
    assert_eq!(names, expected);
    assert_eq!(session.image_resource_names(), expected);
    for entry in listed.as_array().unwrap() {
        assert_eq!(entry["baked"], json!(true));
        assert_eq!(entry["width"], json!(32));
        assert_eq!(entry["height"], json!(32));
        let name = entry["name"].as_str().unwrap();
        assert!(session.images.contains_key(name), "picker image store holds {name}");
    }

    // Reopening a saved project keeps the same baked map resources
    let mut reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    assert_eq!(listed_names(&mut reopened), expected);
    assert_eq!(reopened.image_resource_names(), expected);
}

#[test]
fn a_fill_channel_reads_a_baked_map_and_follows_rebakes_without_duplicates() {
    let mut session = plane_session();
    let low = session.mesh.as_ref().clone();

    // Bake height from low poly (flat 0.5)
    execute(&mut session, "bake.run", &json!({"resolution": 32, "maps": ["height"], "dilation": 0})).unwrap();
    let resource = session.baked_map_resource_name(0, BakedMap::Height).expect("height map resource").to_string();

    let layer = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": "roughness", "image": resource})).unwrap();
    session.update();
    let before = session.caches[0].composite.value(Channel::Roughness, RESOLUTION / 2, RESOLUTION / 2)[0];

    // Add a raised high poly and rebake height so its value shifts upward
    let mut high_obj = String::from("o High\n");
    for position in &low.positions {
        high_obj += &format!("v {} {} {}\n", position.x, position.y + 0.04, position.z);
    }
    for triangle in low.indices.as_chunks::<3>().0 {
        high_obj += &format!("f {} {} {}\n", triangle[0] + 1, triangle[1] + 1, triangle[2] + 1);
    }
    session.add_high_poly_bytes("high.obj", high_obj.into_bytes()).unwrap();
    execute(&mut session, "bake.run", &json!({"resolution": 32, "maps": ["height"], "dilation": 0, "maxFrontal": 0.1})).unwrap();
    session.update();
    let after = session.caches[0].composite.value(Channel::Roughness, RESOLUTION / 2, RESOLUTION / 2)[0];

    assert_eq!(listed_names(&mut session), [resource.as_str()], "rebake keeps one resource per map");
    assert!((after - before).abs() > 0.1, "fill channel updates live after rebake: before={before} after={after}");
}

#[test]
fn removing_unused_resources_keeps_baked_maps_and_clearing_or_undo_removes_them() {
    let mut session = plane_session();
    let png = texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[0.5; 4]).unwrap();
    let unused = session.import_resource_bytes("unused.png", png).unwrap();
    execute(&mut session, "bake.run", &json!({"resolution": 32, "maps": ["position", "id"], "dilation": 0})).unwrap();
    let position = session.baked_map_resource_name(0, BakedMap::Position).unwrap().to_string();
    let id = session.baked_map_resource_name(0, BakedMap::Id).unwrap().to_string();

    let removed = execute(&mut session, "file.removeUnused", &Value::Null).unwrap();
    assert_eq!(removed["removed"], json!([unused]), "only the unused imported image goes");
    assert_eq!(listed_names(&mut session), [id.as_str(), position.as_str()]);
    assert!(execute(&mut session, "resource.remove", &json!({"name": position})).is_err(), "baked maps cannot be deleted as resources");
    assert!(execute(&mut session, "resource.rename", &json!({"name": position, "to": "other"})).is_err(), "baked maps cannot be renamed directly");

    // Clearing a mesh map removes its resource; undo restores it
    execute(&mut session, "textureSet.meshMap.clear", &json!({"map": "position"})).unwrap();
    assert_eq!(listed_names(&mut session), [id.as_str()]);
    assert!(!session.images.contains_key(&position));

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(listed_names(&mut session), [id.as_str(), position.as_str()]);
    assert!(session.images.contains_key(&position));
}

#[test]
fn renaming_a_texture_set_moves_baked_map_resource_references_and_export_writes_png() {
    let mut session = plane_session();
    execute(&mut session, "bake.run", &json!({"resolution": 32, "maps": ["id"], "dilation": 0})).unwrap();
    let original = session.baked_map_resource_name(0, BakedMap::Id).unwrap().to_string();
    execute(&mut session, "layer.add.image", &json!({"name": original})).unwrap();
    execute(&mut session, "viewport.view", &json!({"mode": "image", "image": original})).unwrap();

    execute(&mut session, "textureSet.rename", &json!({"ts": 0, "name": "Renamed"})).unwrap();
    let renamed = session.baked_map_resource_name(0, BakedMap::Id).unwrap().to_string();
    assert_eq!(renamed, "Renamed_id");
    assert_eq!(listed_names(&mut session), [renamed.as_str()]);
    assert_eq!(session.view_image.as_deref(), Some(renamed.as_str()));

    let path = std::env::temp_dir().join(format!("texturecraft-baked-export-{}.png", std::process::id()));
    execute(&mut session, "resource.export", &json!({"name": renamed, "path": path.to_str().unwrap()})).unwrap();
    let exported = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();

    use image::ImageDecoder as _;
    let reader = image::ImageReader::new(std::io::Cursor::new(&exported)).with_guessed_format().unwrap();
    assert_eq!(reader.format(), Some(image::ImageFormat::Png), "baked map export must write a PNG");
    let decoder = reader.into_decoder().unwrap();
    assert_eq!(decoder.color_type(), image::ColorType::Rgb16, "baked ID map export must be 16-bit RGB PNG");
    assert_eq!(decoder.dimensions(), (32, 32));
    let decoded = texturecraft_engine::formats::decode_image(&exported).unwrap();
    assert_eq!((decoded.width, decoded.height), (32, 32));

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), Some(original.as_str()));
    assert_eq!(session.view_image.as_deref(), Some(original.as_str()));
}

fn fill_image_name(session: &Session, layer_id: u64, channel: Channel) -> Option<&str> {
    let LayerKind::Fill(fill) = &session.doc.project.layers.get(&LayerId(layer_id))?.kind else { return None };
    match fill.sources.get(&channel)? {
        Source::Image { name, .. } => Some(name.as_str()),
        _ => None,
    }
}

#[test]
fn removing_a_colliding_resource_retargets_baked_map_references_and_undoes() {
    let mut session = plane_session();
    execute(&mut session, "textureSet.rename", &json!({"ts": 0, "name": "Set"})).unwrap();
    let imported_png = texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[0.1; 4]).unwrap();
    let imported = session.import_resource_bytes("Set_id", imported_png).unwrap();
    assert_eq!(imported, "Set_id");

    execute(&mut session, "bake.run", &json!({"resolution": 32, "maps": ["id"], "dilation": 0})).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), Some("2_Set_id"));

    let layer = execute(&mut session, "layer.add.image", &json!({"name": "2_Set_id"})).unwrap()["layer"].as_u64().unwrap();
    session.update();
    let baked_color = session.caches[0].composite.value(Channel::BaseColor, RESOLUTION / 2, RESOLUTION / 2);
    let imported_pixel = session.images["Set_id"].sample_nearest(0.5, 0.5);
    assert_ne!(baked_color, [imported_pixel[0], imported_pixel[1], imported_pixel[2]], "baked ID map differs from the dark imported PNG");

    execute(&mut session, "resource.remove", &json!({"name": "Set_id"})).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), Some("Set_id"));
    assert_eq!(listed_names(&mut session), ["Set_id"]);
    assert_eq!(fill_image_name(&session, layer, Channel::BaseColor), Some("Set_id"));
    session.update();
    assert_eq!(session.caches[0].composite.value(Channel::BaseColor, RESOLUTION / 2, RESOLUTION / 2), baked_color);

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert!(session.doc.resources.contains_key("Set_id"));
    assert_eq!(session.images["Set_id"].sample_nearest(0.5, 0.5), imported_pixel, "undo restores the imported resource's own pixels");
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), Some("2_Set_id"));
    assert_eq!(fill_image_name(&session, layer, Channel::BaseColor), Some("2_Set_id"));
    session.update();
    assert_eq!(session.caches[0].composite.value(Channel::BaseColor, RESOLUTION / 2, RESOLUTION / 2), baked_color);

    execute(&mut session, "edit.redo", &Value::Null).unwrap();
    assert!(!session.doc.resources.contains_key("Set_id"));
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), Some("Set_id"));
    assert_eq!(fill_image_name(&session, layer, Channel::BaseColor), Some("Set_id"));
    session.update();
    assert_eq!(session.caches[0].composite.value(Channel::BaseColor, RESOLUTION / 2, RESOLUTION / 2), baked_color);
}

#[test]
fn renaming_a_colliding_resource_retargets_baked_references_and_tool_selections() {
    let mut session = plane_session();
    execute(&mut session, "textureSet.rename", &json!({"ts": 0, "name": "Set"})).unwrap();
    let imported_png = texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[0.1; 4]).unwrap();
    let imported = session.import_resource_bytes("Set_id", imported_png).unwrap();
    assert_eq!(imported, "Set_id");

    execute(&mut session, "bake.run", &json!({"resolution": 32, "maps": ["id"], "dilation": 0})).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), Some("2_Set_id"));

    let imported_layer = execute(&mut session, "layer.add.image", &json!({"name": "Set_id"})).unwrap()["layer"].as_u64().unwrap();
    let baked_layer = execute(&mut session, "layer.add.image", &json!({"name": "2_Set_id"})).unwrap()["layer"].as_u64().unwrap();
    session.tool.brush.alpha_image = Some("Set_id".to_string());
    execute(&mut session, "viewport.view", &json!({"mode": "image", "image": "2_Set_id"})).unwrap();
    let imported_pixel = session.images["Set_id"].sample_nearest(0.5, 0.5);
    let baked_pixel = session.images["2_Set_id"].sample_nearest(0.5, 0.5);

    execute(&mut session, "resource.rename", &json!({"name": "Set_id", "to": "Imported"})).unwrap();
    assert_eq!(fill_image_name(&session, imported_layer, Channel::BaseColor), Some("Imported"));
    assert_eq!(fill_image_name(&session, baked_layer, Channel::BaseColor), Some("Set_id"));
    assert_eq!(session.tool.brush.alpha_image.as_deref(), Some("Imported"));
    assert_eq!(session.view_image.as_deref(), Some("Set_id"));
    assert_eq!(session.images["Imported"].sample_nearest(0.5, 0.5), imported_pixel);
    assert_eq!(session.images["Set_id"].sample_nearest(0.5, 0.5), baked_pixel);

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(fill_image_name(&session, imported_layer, Channel::BaseColor), Some("Set_id"));
    assert_eq!(fill_image_name(&session, baked_layer, Channel::BaseColor), Some("2_Set_id"));
    assert_eq!(session.tool.brush.alpha_image.as_deref(), Some("Set_id"));
    assert_eq!(session.view_image.as_deref(), Some("2_Set_id"));

    execute(&mut session, "edit.redo", &Value::Null).unwrap();
    assert_eq!(fill_image_name(&session, imported_layer, Channel::BaseColor), Some("Imported"));
    assert_eq!(fill_image_name(&session, baked_layer, Channel::BaseColor), Some("Set_id"));
    assert_eq!(session.tool.brush.alpha_image.as_deref(), Some("Imported"));
    assert_eq!(session.view_image.as_deref(), Some("Set_id"));
}

#[test]
fn tool_selections_follow_baked_map_identity_through_occupied_names_and_cascades() {
    let mut session = material_ball_session();
    execute(&mut session, "textureSet.rename", &json!({"ts": 0, "name": "X"})).unwrap();
    execute(&mut session, "textureSet.rename", &json!({"ts": 1, "name": "Y"})).unwrap();
    let imported_png = texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[0.5; 4]).unwrap();
    let imported = session.import_resource_bytes("Imported.png", imported_png).unwrap();

    execute(&mut session, "bake.run", &json!({"ts": "all", "resolution": 32, "maps": ["id"], "dilation": 0})).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), Some("X_id"));
    assert_eq!(session.baked_map_resource_name(1, BakedMap::Id), Some("Y_id"));

    // Set 0 (`X_id`) will take `Y_id` while set 1 (`Y_id`) shifts to `2_Y_id`
    session.tool.stencil = Some(StencilState::with_look("Y_id", session.tool.stencil_look));
    session.tool.mask_image = Some("Y_id".to_string());
    execute(&mut session, "viewport.view", &json!({"mode": "image", "image": "X_id"})).unwrap();
    session.tool.brush.alpha_image = Some(imported.clone());

    execute(&mut session, "textureSet.rename", &json!({"ts": 0, "name": "Y"})).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), Some("Y_id"));
    assert_eq!(session.baked_map_resource_name(1, BakedMap::Id), Some("2_Y_id"));
    assert_eq!(session.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some("2_Y_id"));
    assert_eq!(session.tool.mask_image.as_deref(), Some("2_Y_id"));
    assert_eq!(session.view_image.as_deref(), Some("Y_id"), "X_id -> Y_id must not cascade into 2_Y_id");
    assert_eq!(session.tool.brush.alpha_image.as_deref(), Some(imported.as_str()), "imported resource stays put");

    // Undo reverses the cascade (`2_Y_id` -> `Y_id` and `Y_id` -> `X_id`) without cascading `2_Y_id` into `X_id`
    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), Some("X_id"));
    assert_eq!(session.baked_map_resource_name(1, BakedMap::Id), Some("Y_id"));
    assert_eq!(session.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some("Y_id"));
    assert_eq!(session.tool.mask_image.as_deref(), Some("Y_id"));
    assert_eq!(session.view_image.as_deref(), Some("X_id"));
    assert_eq!(session.tool.brush.alpha_image.as_deref(), Some(imported.as_str()));

    execute(&mut session, "edit.redo", &Value::Null).unwrap();
    assert_eq!(session.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some("2_Y_id"));
    assert_eq!(session.tool.mask_image.as_deref(), Some("2_Y_id"));
    assert_eq!(session.view_image.as_deref(), Some("Y_id"));
    assert_eq!(session.tool.brush.alpha_image.as_deref(), Some(imported.as_str()));

    // Both sets are named `Y`: set 0 has `Y_id` and set 1 has `2_Y_id` (different ID colors)
    execute(&mut session, "textureSet.select", &json!({"ts": 0})).unwrap();
    let set0_fill = execute(&mut session, "layer.add.image", &json!({"name": "Y_id"})).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "textureSet.select", &json!({"ts": 1})).unwrap();
    let set1_fill = execute(&mut session, "layer.add.image", &json!({"name": "2_Y_id"})).unwrap()["layer"].as_u64().unwrap();
    session.tool.stencil = Some(StencilState::with_look("Y_id", session.tool.stencil_look));
    let set0_pixel = session.images["Y_id"].sample_nearest(0.5, 0.5);
    let set1_pixel = session.images["2_Y_id"].sample_nearest(0.5, 0.5);
    assert_ne!(set0_pixel, set1_pixel, "the two texture sets have distinct baked ID colors");
    session.update();
    let set0_fill_before = session.caches[0].composite.value(Channel::BaseColor, RESOLUTION / 2, RESOLUTION / 2);
    let set1_fill_before = session.caches[1].composite.value(Channel::BaseColor, RESOLUTION / 2, RESOLUTION / 2);

    // Clearing set 0's ID map lets set 1 take `Y_id`: set 0's references must unbind instead of binding to set 1
    execute(&mut session, "textureSet.meshMap.clear", &json!({"ts": 0, "map": "id"})).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), None);
    assert_eq!(session.baked_map_resource_name(1, BakedMap::Id), Some("Y_id"));
    assert_eq!(fill_image_name(&session, set0_fill, Channel::BaseColor), None, "cleared set 0 reference must not bind to set 1");
    assert_eq!(fill_image_name(&session, set1_fill, Channel::BaseColor), Some("Y_id"), "surviving set 1 reference follows its rename");
    assert!(session.tool.stencil.is_none(), "stencil referencing cleared map must unbind instead of sampling set 1");
    assert_eq!(session.tool.mask_image.as_deref(), Some("Y_id"), "surviving mask image follows set 1");
    assert_eq!(session.view_image, None, "image view of cleared map must drop instead of showing set 1");
    assert_eq!(session.view, texturecraft_engine::ViewMode::Material);
    session.update();
    let set0_fill_cleared = session.caches[0].composite.value(Channel::BaseColor, RESOLUTION / 2, RESOLUTION / 2);
    assert_ne!(set0_fill_cleared, set1_fill_before, "old fill must not sample set 1's ID map");
    assert_eq!(
        session.caches[1].composite.value(Channel::BaseColor, RESOLUTION / 2, RESOLUTION / 2),
        set1_fill_before,
        "surviving fill keeps sampling set 1's ID map"
    );

    // Undo restores set 0's ID map, its name, and both fills' references
    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), Some("Y_id"));
    assert_eq!(session.baked_map_resource_name(1, BakedMap::Id), Some("2_Y_id"));
    assert_eq!(fill_image_name(&session, set0_fill, Channel::BaseColor), Some("Y_id"));
    assert_eq!(fill_image_name(&session, set1_fill, Channel::BaseColor), Some("2_Y_id"));
    assert_eq!(session.tool.mask_image.as_deref(), Some("2_Y_id"));
    session.update();
    assert_eq!(session.caches[0].composite.value(Channel::BaseColor, RESOLUTION / 2, RESOLUTION / 2), set0_fill_before);
    assert_eq!(session.caches[1].composite.value(Channel::BaseColor, RESOLUTION / 2, RESOLUTION / 2), set1_fill_before);
}

#[test]
fn clearing_a_shared_sets_ao_map_unbinds_its_reference_before_surviving_map_takes_its_name() {
    let mut session = material_ball_session();
    execute(&mut session, "textureSet.rename", &json!({"ts": 0, "name": "Shared"})).unwrap();
    execute(&mut session, "textureSet.rename", &json!({"ts": 1, "name": "Shared"})).unwrap();
    execute(&mut session, "bake.run", &json!({"ts": "all", "resolution": 32, "maps": ["ambientOcclusion"], "dilation": 0, "ao": {"rays": 4}})).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::AmbientOcclusion), Some("Shared_ambientOcclusion"));
    assert_eq!(session.baked_map_resource_name(1, BakedMap::AmbientOcclusion), Some("2_Shared_ambientOcclusion"));

    let set0_fill = execute(&mut session, "layer.add.image", &json!({"name": "Shared_ambientOcclusion"})).unwrap()["layer"].as_u64().unwrap();
    let set1_fill = execute(&mut session, "layer.add.image", &json!({"name": "2_Shared_ambientOcclusion"})).unwrap()["layer"].as_u64().unwrap();

    execute(&mut session, "textureSet.meshMap.clear", &json!({"ts": 0, "map": "ambientOcclusion"})).unwrap();
    assert_eq!(session.baked_map_resource_name(1, BakedMap::AmbientOcclusion), Some("Shared_ambientOcclusion"));
    assert_eq!(fill_image_name(&session, set0_fill, Channel::BaseColor), None);
    assert_eq!(fill_image_name(&session, set1_fill, Channel::BaseColor), Some("Shared_ambientOcclusion"));

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::AmbientOcclusion), Some("Shared_ambientOcclusion"));
    assert_eq!(session.baked_map_resource_name(1, BakedMap::AmbientOcclusion), Some("2_Shared_ambientOcclusion"));
    assert_eq!(fill_image_name(&session, set0_fill, Channel::BaseColor), Some("Shared_ambientOcclusion"));
    assert_eq!(fill_image_name(&session, set1_fill, Channel::BaseColor), Some("2_Shared_ambientOcclusion"));
}

#[test]
fn saving_a_smart_material_with_a_baked_map_fill_carries_its_pixels_to_a_fresh_project() {
    let mut source = plane_session();
    execute(&mut source, "textureSet.rename", &json!({"ts": 0, "name": "Body"})).unwrap();
    execute(&mut source, "bake.run", &json!({"resolution": 32, "maps": ["id"], "dilation": 0})).unwrap();
    assert_eq!(source.baked_map_resource_name(0, BakedMap::Id), Some("Body_id"));

    let layer = LayerId(execute(&mut source, "layer.add.image", &json!({"name": "Body_id"})).unwrap()["layer"].as_u64().unwrap());
    source.update();
    let expected = source.caches[0].composite.value(Channel::BaseColor, RESOLUTION / 2, RESOLUTION / 2);

    let tcmat = source.smart_material_bytes(layer, "Body ID Fill").unwrap();

    let mut fresh = plane_session();
    assert!(fresh.doc.baked.is_empty() && fresh.doc.resources.is_empty());
    let loaded = fresh.add_smart_material_bytes(&tcmat).unwrap();
    assert!(fresh.doc.resources.contains_key("Body_id"), "baked image is snapshotted as an ordinary resource");
    assert!(fresh.images.contains_key("Body_id"));
    assert_eq!(fill_image_name(&fresh, loaded.0, Channel::BaseColor), Some("Body_id"));

    fresh.update();
    let actual = fresh.caches[0].composite.value(Channel::BaseColor, RESOLUTION / 2, RESOLUTION / 2);
    for (channel, (want, got)) in expected.into_iter().zip(actual).enumerate() {
        assert!((want - got).abs() < 1e-3, "channel {channel} mismatch after smart material round-trip: expected {expected:?}, got {actual:?}");
    }
}

#[test]
fn importing_a_replacement_mesh_map_retargets_references_and_undoes() {
    let mut session = plane_session();
    execute(&mut session, "bake.run", &json!({"resolution": 32, "maps": ["ambientOcclusion"], "dilation": 0, "ao": {"rays": 4}})).unwrap();
    let original = session.baked_map_resource_name(0, BakedMap::AmbientOcclusion).unwrap().to_string();

    let layer = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": "roughness", "image": original})).unwrap();
    session.tool.stencil = Some(StencilState::with_look(&original, session.tool.stencil_look));
    session.update();
    let baked_roughness = session.caches[0].composite.value(Channel::Roughness, RESOLUTION / 2, RESOLUTION / 2)[0];

    let dir = std::env::temp_dir().join(format!("texturecraft-baked-import-retarget-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{original}.png"));
    let imported_gray: u8 = if baked_roughness > 0.5 { 40 } else { 220 };
    image::RgbaImage::from_pixel(16, 16, image::Rgba([imported_gray, imported_gray, imported_gray, 255])).save(&path).unwrap();

    execute(&mut session, "textureSet.meshMap.import", &json!({"files": [{"path": path.to_str().unwrap()}]})).unwrap();
    std::fs::remove_dir_all(&dir).ok();

    let imported_name = format!("{original}.png");
    assert_eq!(fill_image_name(&session, layer, Channel::Roughness), Some(imported_name.as_str()));
    assert_eq!(session.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some(imported_name.as_str()));
    assert!(!session.is_baked_map_resource(&original));
    session.update();
    let imported_roughness = session.caches[0].composite.value(Channel::Roughness, RESOLUTION / 2, RESOLUTION / 2)[0];
    let expected_imported = f32::from(imported_gray) / 255.0;
    assert!((imported_roughness - expected_imported).abs() < 0.02, "fill must sample the imported pixels: got {imported_roughness}, want {expected_imported}");

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::AmbientOcclusion), Some(original.as_str()));
    assert_eq!(fill_image_name(&session, layer, Channel::Roughness), Some(original.as_str()));
    assert_eq!(session.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some(original.as_str()));
    session.update();
    let restored_roughness = session.caches[0].composite.value(Channel::Roughness, RESOLUTION / 2, RESOLUTION / 2)[0];
    assert!((restored_roughness - baked_roughness).abs() < 1e-4, "undo restores the old baked pixels: got {restored_roughness}, want {baked_roughness}");
}

#[test]
fn importing_a_tiled_replacement_mesh_map_upgrades_fill_to_image_tiles_and_undoes() {
    let mut session = Session::new_project("Tiled", primitives::udim_plane(), "builtin:udim_plane", None, RESOLUTION).unwrap();
    execute(&mut session, "bake.run", &json!({"resolution": 32, "maps": ["ambientOcclusion"], "dilation": 0, "ao": {"rays": 4}})).unwrap();
    let original = session.baked_map_resource_name(0, BakedMap::AmbientOcclusion).unwrap().to_string();

    let layer = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": layer, "channel": "roughness", "image": original})).unwrap();
    session.update();
    let width = session.caches[0].size.0;
    let height = session.caches[0].size.1;
    let before_left = session.caches[0].composite.value(Channel::Roughness, width / 4, height / 2)[0];

    let dir = std::env::temp_dir().join(format!("texturecraft-tiled-import-retarget-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tile_1001 = dir.join("Plane_ao.1001.png");
    let tile_1002 = dir.join("Plane_ao.1002.png");
    image::RgbaImage::from_pixel(16, 16, image::Rgba([30, 30, 30, 255])).save(&tile_1001).unwrap();
    image::RgbaImage::from_pixel(16, 16, image::Rgba([220, 220, 220, 255])).save(&tile_1002).unwrap();

    execute(&mut session, "textureSet.meshMap.import", &json!({"files": [{"path": tile_1001.to_str().unwrap()}, {"path": tile_1002.to_str().unwrap()}]}))
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();

    let LayerKind::Fill(fill) = &session.doc.project.layers[&LayerId(layer)].kind else { panic!("expected fill layer") };
    let Some(Source::ImageTiles { tiles, .. }) = fill.sources.get(&Channel::Roughness) else {
        panic!("tiled replacement must upgrade fill source to ImageTiles: {:?}", fill.sources.get(&Channel::Roughness));
    };
    assert_eq!(tiles.get(&1001).map(String::as_str), Some("Plane_ao.1001.png"));
    assert_eq!(tiles.get(&1002).map(String::as_str), Some("Plane_ao.1002.png"));

    session.update();
    let left = session.caches[0].composite.value(Channel::Roughness, width / 4, height / 2)[0];
    let right = session.caches[0].composite.value(Channel::Roughness, 3 * width / 4, height / 2)[0];
    assert!((left - 30.0 / 255.0).abs() < 0.02, "tile 1001 samples its imported file: {left}");
    assert!((right - 220.0 / 255.0).abs() < 0.02, "tile 1002 samples its imported file: {right}");

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(fill_image_name(&session, layer, Channel::Roughness), Some(original.as_str()));
    session.update();
    let restored_left = session.caches[0].composite.value(Channel::Roughness, width / 4, height / 2)[0];
    assert!((restored_left - before_left).abs() < 1e-4, "undo restores original baked fill: got {restored_left}, want {before_left}");
}

/// Two-set UDIM mesh: `SetA` on tiles 1001 and 1002, `SetB` on tile 1003
fn two_set_udim_session() -> Session {
    let mut mesh = primitives::udim_plane();
    mesh.materials[0] = "SetA".into();

    let mut set_b = primitives::plane(2.0, 16);
    set_b.materials[0] = "SetB".into();
    for position in &mut set_b.positions {
        position.x += 4.0;
    }
    for uv in &mut set_b.uvs {
        uv.x += 2.0;
    }
    mesh.append(&set_b);

    Session::new_project("TwoSetUdim", mesh, "builtin:two_set_udim", None, RESOLUTION).unwrap()
}

#[test]
fn importing_a_tiled_replacement_preserves_a_whole_atlas_for_other_sets() {
    let mut session = two_set_udim_session();
    assert_eq!(session.doc.project.texture_sets[0].uv_tiles, [1001, 1002]);
    assert_eq!(session.doc.project.texture_sets[1].uv_tiles, [1003]);

    execute(&mut session, "bake.run", &json!({"ts": 0, "resolution": 32, "maps": ["ambientOcclusion"], "dilation": 0, "ao": {"rays": 4}})).unwrap();
    let original = session.baked_map_resource_name(0, BakedMap::AmbientOcclusion).unwrap().to_string();

    execute(&mut session, "textureSet.select", &json!({"ts": 0})).unwrap();
    let set_a_fill = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": set_a_fill, "channel": "roughness", "image": original})).unwrap();

    execute(&mut session, "textureSet.select", &json!({"ts": 1})).unwrap();
    let set_b_fill = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": set_b_fill, "channel": "roughness", "image": original})).unwrap();

    let dir = std::env::temp_dir().join(format!("texturecraft-tiled-cross-set-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tile_1001 = dir.join("SetA_ao.1001.png");
    let tile_1002 = dir.join("SetA_ao.1002.png");
    image::RgbaImage::from_pixel(16, 16, image::Rgba([40, 40, 40, 255])).save(&tile_1001).unwrap();
    image::RgbaImage::from_pixel(16, 16, image::Rgba([220, 220, 220, 255])).save(&tile_1002).unwrap();

    execute(&mut session, "textureSet.meshMap.import", &json!({"files": [{"path": tile_1001.to_str().unwrap()}, {"path": tile_1002.to_str().unwrap()}]}))
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();

    let LayerKind::Fill(fill_a) = &session.doc.project.layers[&LayerId(set_a_fill)].kind else { panic!("expected fill on SetA") };
    assert!(
        matches!(fill_a.sources.get(&Channel::Roughness), Some(Source::ImageTiles { tiles, .. }) if tiles.contains_key(&1001) && tiles.contains_key(&1002)),
        "owning set upgrades to ImageTiles: {:?}",
        fill_a.sources.get(&Channel::Roughness)
    );

    let set_b_image = fill_image_name(&session, set_b_fill, Channel::Roughness).expect("other set keeps a single whole-atlas image reference").to_string();
    assert!(session.doc.resources.contains_key(&set_b_image), "whole-atlas resource is stored for SetB");
    assert!(session.images.contains_key(&set_b_image), "whole-atlas resource is decoded");
    assert!(!session.is_baked_map_resource(&original), "file-backed slot is no longer a live baked map resource");

    session.update();
    let (width_a, height_a) = session.caches[0].size;
    let left_a = session.caches[0].composite.value(Channel::Roughness, width_a / 4, height_a / 2)[0];
    let right_a = session.caches[0].composite.value(Channel::Roughness, 3 * width_a / 4, height_a / 2)[0];
    assert!((left_a - 40.0 / 255.0).abs() < 0.02, "SetA tile 1001 samples its imported file: {left_a}");
    assert!((right_a - 220.0 / 255.0).abs() < 0.02, "SetA tile 1002 samples its imported file: {right_a}");

    // SetB sits on tile 1003: reading the preserved whole-atlas resource gives real coverage across its tile
    let (width_b, height_b) = session.caches[1].size;
    let left_b = session.caches[1].composite.value(Channel::Roughness, width_b / 4, height_b / 2)[0];
    let right_b = session.caches[1].composite.value(Channel::Roughness, 3 * width_b / 4, height_b / 2)[0];
    assert!((left_b - 40.0 / 255.0).abs() < 0.02, "SetB left half reads whole atlas tile 1001: {left_b}");
    assert!((right_b - 220.0 / 255.0).abs() < 0.02, "SetB right half reads whole atlas tile 1002: {right_b}");

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(fill_image_name(&session, set_a_fill, Channel::Roughness), Some(original.as_str()));
    assert_eq!(fill_image_name(&session, set_b_fill, Channel::Roughness), Some(original.as_str()));
    assert!(session.is_baked_map_resource(&original));
    assert!(session.doc.resources.is_empty());
}

#[test]
fn reusing_a_shared_baked_buffer_keeps_the_current_slot_identity() {
    let mut session = material_ball_session();
    execute(&mut session, "textureSet.rename", &json!({"ts": 0, "name": "X"})).unwrap();
    execute(&mut session, "textureSet.rename", &json!({"ts": 1, "name": "Y"})).unwrap();
    execute(&mut session, "bake.run", &json!({"ts": 0, "resolution": 16, "maps": ["id"], "dilation": 0})).unwrap();

    // Share the exact same baked Arc<Vec<f32>> buffer across both sets
    let shared_baked = session.doc.baked[&0].clone();
    session.doc.baked.insert(1, shared_baked);
    session.doc.project.texture_sets[1].baked.insert(BakedMap::Id);
    session.sync_images();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), Some("X_id"));
    assert_eq!(session.baked_map_resource_name(1, BakedMap::Id), Some("Y_id"));

    // Renaming set 0 to `Y` gives set 0 `Y_id` (previously set 1's key) and shifts set 1 to `2_Y_id`
    execute(&mut session, "textureSet.rename", &json!({"ts": 0, "name": "Y"})).unwrap();
    assert_eq!(session.baked_map_resource_name(0, BakedMap::Id), Some("Y_id"));
    assert_eq!(session.baked_map_resource_name(1, BakedMap::Id), Some("2_Y_id"));

    let listed = execute(&mut session, "resource.list", &Value::Null).unwrap();
    let by_name: std::collections::BTreeMap<&str, u64> =
        listed.as_array().unwrap().iter().map(|entry| (entry["name"].as_str().unwrap(), entry["ts"].as_u64().unwrap())).collect();
    assert_eq!(by_name.get("Y_id"), Some(&0));
    assert_eq!(by_name.get("2_Y_id"), Some(&1));
}

#[test]
fn tool_stencil_accepts_live_baked_images_from_decoded_store() {
    let mut session = plane_session();
    execute(&mut session, "bake.run", &json!({"resolution": 32, "maps": ["id"], "dilation": 0})).unwrap();
    let baked = session.baked_map_resource_name(0, BakedMap::Id).unwrap().to_string();

    execute(&mut session, "tool.stencil", &json!({"image": baked})).unwrap();
    assert_eq!(session.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some(baked.as_str()));
    assert!(!session.doc.resources.contains_key(&baked), "selecting a baked map stencil does not duplicate it into doc.resources");
}

#[test]
fn smart_material_reserves_referenced_names_when_baked_names_converge() {
    let mut source = material_ball_session();
    execute(&mut source, "textureSet.rename", &json!({"ts": 0, "name": "Set/One"})).unwrap();
    execute(&mut source, "textureSet.rename", &json!({"ts": 1, "name": "Set_One"})).unwrap();
    execute(&mut source, "bake.run", &json!({"ts": "all", "resolution": 16, "maps": ["id"], "dilation": 0})).unwrap();
    assert_eq!(source.baked_map_resource_name(0, BakedMap::Id), Some("Set/One_id"));
    assert_eq!(source.baked_map_resource_name(1, BakedMap::Id), Some("Set_One_id"));

    let slash_pixel = source.images["Set/One_id"].sample_nearest(0.5, 0.5);
    let underscore_pixel = source.images["Set_One_id"].sample_nearest(0.5, 0.5);
    assert_ne!(slash_pixel, underscore_pixel, "the two sets have distinct ID colors");

    // Reference `Set/One_id` on BaseColor and `Set_One_id` on Emissive so `Set/One_id` is visited first
    execute(&mut source, "textureSet.select", &json!({"ts": 0})).unwrap();
    execute(&mut source, "textureSet.channels", &json!({"ts": 0, "add": ["emissive"]})).unwrap();
    let layer = LayerId(execute(&mut source, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap());
    execute(&mut source, "layer.fill.set", &json!({"layer": layer.0, "channel": "baseColor", "image": "Set/One_id"})).unwrap();
    execute(&mut source, "layer.fill.set", &json!({"layer": layer.0, "channel": "emissive", "image": "Set_One_id"})).unwrap();

    let tcmat = source.smart_material_bytes(layer, "ConvergingNames").unwrap();

    let mut fresh = plane_session();
    execute(&mut fresh, "textureSet.channels", &json!({"ts": 0, "add": ["emissive"]})).unwrap();
    let loaded = fresh.add_smart_material_bytes(&tcmat).unwrap();
    let base_name = fill_image_name(&fresh, loaded.0, Channel::BaseColor).unwrap().to_string();
    let emissive_name = fill_image_name(&fresh, loaded.0, Channel::Emissive).unwrap().to_string();
    assert_ne!(base_name, emissive_name, "converging sanitized names must not share one resource");
    assert_eq!(emissive_name, "Set_One_id");

    let loaded_slash = fresh.images[&base_name].sample_nearest(0.5, 0.5);
    let loaded_underscore = fresh.images[&emissive_name].sample_nearest(0.5, 0.5);
    for channel in 0..3 {
        assert!((loaded_slash[channel] - slash_pixel[channel]).abs() < 1e-3);
        assert!((loaded_underscore[channel] - underscore_pixel[channel]).abs() < 1e-3);
    }
}

#[test]
fn smart_material_save_rejects_baked_maps_wider_than_importer_limit() {
    let mut session = plane_session();
    let oversized_width = texturecraft_engine::formats::MAX_IMAGE_SIZE + 1;
    let mut baked = texturecraft_engine::compose::BakedMaps::default();
    baked.resolution = oversized_width;
    baked.maps.insert(BakedMap::AmbientOcclusion, std::sync::Arc::new(vec![0.5; oversized_width as usize]));
    session.doc.baked.insert(0, baked);
    session.doc.project.texture_sets[0].baked.insert(BakedMap::AmbientOcclusion);
    session.sync_images();

    let map_name = session.baked_map_resource_name(0, BakedMap::AmbientOcclusion).unwrap().to_string();
    let layer = LayerId(execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap());
    execute(&mut session, "layer.fill.set", &json!({"layer": layer.0, "channel": "roughness", "image": map_name})).unwrap();

    let error = session.smart_material_bytes(layer, "TooWide").unwrap_err().to_string();
    assert!(error.contains(&map_name), "error must name the oversized map: {error}");
    assert!(error.contains(&oversized_width.to_string()), "error must include the map width: {error}");
}

#[test]
fn failed_edit_rollback_does_not_retarget_live_selections() {
    let mut session = material_ball_session();
    execute(&mut session, "textureSet.rename", &json!({"ts": 0, "name": "X"})).unwrap();
    execute(&mut session, "textureSet.rename", &json!({"ts": 1, "name": "Y"})).unwrap();
    execute(&mut session, "bake.run", &json!({"ts": "all", "resolution": 16, "maps": ["id"], "dilation": 0})).unwrap();
    execute(&mut session, "viewport.view", &json!({"mode": "image", "image": "Y_id"})).unwrap();

    let result: texturecraft_engine::Result<()> = session.edit("Failing rename", |session| {
        session.doc.project.texture_sets[0].name = "Y".into();
        Err(texturecraft_engine::EngineError::Other("rejected".into()))
    });
    assert!(result.is_err());
    assert_eq!(session.view, texturecraft_engine::ViewMode::Image);
    assert_eq!(session.view_image.as_deref(), Some("Y_id"), "rolled-back edit must leave the live selection on Y_id");
}

#[test]
fn triplanar_fill_renders_unchanged_after_two_tile_replacement() {
    let mut session = Session::new_project("TriplanarTiled", primitives::udim_plane(), "builtin:udim_plane", None, RESOLUTION).unwrap();
    execute(&mut session, "bake.run", &json!({"resolution": 16, "maps": ["ambientOcclusion"], "dilation": 0, "ao": {"rays": 4}})).unwrap();
    let original = session.baked_map_resource_name(0, BakedMap::AmbientOcclusion).unwrap().to_string();

    // Give the two UDIM halves distinct values (left 1001 = 40/255, right 1002 = 220/255)
    let tile_width = 16usize;
    let atlas_width = tile_width * 2;
    let atlas_height = 16usize;
    let low_value = 40.0 / 255.0;
    let high_value = 220.0 / 255.0;
    let mut atlas = vec![0.0f32; atlas_width * atlas_height];
    for y in 0..atlas_height {
        for x in 0..atlas_width {
            atlas[y * atlas_width + x] = if x < tile_width { low_value } else { high_value };
        }
    }
    let baked = session.doc.baked.get_mut(&0).unwrap();
    baked.resolution = atlas_width as u32;
    baked.maps.insert(BakedMap::AmbientOcclusion, std::sync::Arc::new(atlas));
    session.sync_images();

    // Scale 2.0 makes the triplanar projection sample both halves of the whole atlas inside each UDIM tile
    let layer = execute(&mut session, "layer.add.image", &json!({"name": original, "channel": "roughness", "projection": "triplanar", "scale": 2.0})).unwrap()
        ["layer"]
        .as_u64()
        .unwrap();
    session.update();

    let (width, height) = session.caches[0].size;
    let capture = |session: &Session| -> Vec<f32> {
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                pixels.push(session.caches[0].composite.value(Channel::Roughness, x, y)[0]);
            }
        }
        pixels
    };
    let before = capture(&session);
    let before_slice = before.as_slice();
    let tile_1001_pixels = (0..height).flat_map(|y| (0..width / 2).map(move |x| before_slice[(y * width + x) as usize]));
    assert!(
        tile_1001_pixels.clone().any(|value| value < 0.3) && tile_1001_pixels.clone().any(|value| value > 0.7),
        "triplanar projection must sample both halves of the atlas within tile 1001"
    );

    let dir = std::env::temp_dir().join(format!("texturecraft-triplanar-tiled-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tile_1001 = dir.join("Plane_ao.1001.png");
    let tile_1002 = dir.join("Plane_ao.1002.png");
    image::RgbaImage::from_pixel(16, 16, image::Rgba([40, 40, 40, 255])).save(&tile_1001).unwrap();
    image::RgbaImage::from_pixel(16, 16, image::Rgba([220, 220, 220, 255])).save(&tile_1002).unwrap();

    execute(&mut session, "textureSet.meshMap.import", &json!({"files": [{"path": tile_1001.to_str().unwrap()}, {"path": tile_1002.to_str().unwrap()}]}))
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();

    let preserved_name = fill_image_name(&session, layer, Channel::Roughness).expect("triplanar fill keeps a whole-atlas Source::Image").to_string();
    assert!(session.doc.resources.contains_key(&preserved_name), "preserved whole-atlas resource is stored");
    assert!(session.images.contains_key(&preserved_name), "preserved whole-atlas resource is decoded");

    session.update();
    let after = capture(&session);
    let max_diff = before.iter().zip(&after).map(|(want, got)| (want - got).abs()).fold(0.0f32, f32::max);
    assert!(max_diff < 1e-3, "triplanar fill output changed after two-tile replacement: max diff {max_diff}");

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(fill_image_name(&session, layer, Channel::Roughness), Some(original.as_str()));
    assert!(session.is_baked_map_resource(&original));
    session.update();
    let undone = capture(&session);
    let undo_diff = before.iter().zip(&undone).map(|(want, got)| (want - got).abs()).fold(0.0f32, f32::max);
    assert!(undo_diff < 1e-4, "undo restores the original triplanar output: max diff {undo_diff}");
}

#[test]
fn smart_material_import_disambiguates_colliding_snapshots_and_reuses_identical_ones() {
    let make_material = |gray: f32, label: &str| -> Vec<u8> {
        let mut source = plane_session();
        execute(&mut source, "textureSet.rename", &json!({"ts": 0, "name": "Body"})).unwrap();
        let mut baked = texturecraft_engine::compose::BakedMaps::default();
        baked.resolution = 16;
        baked.maps.insert(BakedMap::AmbientOcclusion, std::sync::Arc::new(vec![gray; 16 * 16]));
        source.doc.baked.insert(0, baked);
        source.doc.project.texture_sets[0].baked.insert(BakedMap::AmbientOcclusion);
        source.sync_images();
        assert_eq!(source.baked_map_resource_name(0, BakedMap::AmbientOcclusion), Some("Body_ambientOcclusion"));

        let layer = LayerId(execute(&mut source, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap());
        execute(&mut source, "layer.fill.set", &json!({"layer": layer.0, "channel": "roughness", "image": "Body_ambientOcclusion"})).unwrap();
        source.smart_material_bytes(layer, label).unwrap()
    };

    let dark_material = make_material(0.2, "DarkAO");
    let identical_dark_material = make_material(0.2, "DarkAOCopy");
    let bright_material = make_material(0.8, "BrightAO");

    let mut target = plane_session();
    let first = target.add_smart_material_bytes(&dark_material).unwrap();
    assert_eq!(fill_image_name(&target, first.0, Channel::Roughness), Some("Body_ambientOcclusion"));
    assert_eq!(target.doc.resources.len(), 1);

    // Identical snapshot bytes reuse the existing resource without duplicating it
    let reused = target.add_smart_material_bytes(&identical_dark_material).unwrap();
    assert_eq!(fill_image_name(&target, reused.0, Channel::Roughness), Some("Body_ambientOcclusion"));
    assert_eq!(target.doc.resources.len(), 1, "identical snapshot reuses existing resource");

    // Different snapshot pixels import under a unique name and remap only the incoming layer
    let colliding = target.add_smart_material_bytes(&bright_material).unwrap();
    assert_eq!(fill_image_name(&target, first.0, Channel::Roughness), Some("Body_ambientOcclusion"));
    assert_eq!(fill_image_name(&target, reused.0, Channel::Roughness), Some("Body_ambientOcclusion"));
    let remapped = fill_image_name(&target, colliding.0, Channel::Roughness).expect("incoming layer references remapped snapshot").to_string();
    assert_eq!(remapped, "2_Body_ambientOcclusion");
    assert_eq!(target.doc.resources.len(), 2);

    let first_pixel = target.images["Body_ambientOcclusion"].sample_nearest(0.5, 0.5)[0];
    let second_pixel = target.images[&remapped].sample_nearest(0.5, 0.5)[0];
    assert!((first_pixel - 0.2).abs() < 1e-3, "existing snapshot keeps its pixels: {first_pixel}");
    assert!((second_pixel - 0.8).abs() < 1e-3, "incoming snapshot keeps its own pixels: {second_pixel}");

    // Applying a smart material whose snapshot collides with a live baked map preserves the baked map's name
    let mut with_baked = plane_session();
    execute(&mut with_baked, "textureSet.rename", &json!({"ts": 0, "name": "Body"})).unwrap();
    execute(&mut with_baked, "bake.run", &json!({"resolution": 16, "maps": ["ambientOcclusion"], "dilation": 0, "ao": {"rays": 4}})).unwrap();
    assert_eq!(with_baked.baked_map_resource_name(0, BakedMap::AmbientOcclusion), Some("Body_ambientOcclusion"));
    let baked_layer = execute(&mut with_baked, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut with_baked, "layer.fill.set", &json!({"layer": baked_layer, "channel": "roughness", "image": "Body_ambientOcclusion"})).unwrap();

    let added = with_baked.add_smart_material_bytes(&dark_material).unwrap();
    assert_eq!(with_baked.baked_map_resource_name(0, BakedMap::AmbientOcclusion), Some("Body_ambientOcclusion"));
    assert_eq!(fill_image_name(&with_baked, baked_layer, Channel::Roughness), Some("Body_ambientOcclusion"));
    assert_eq!(fill_image_name(&with_baked, added.0, Channel::Roughness), Some("2_Body_ambientOcclusion"));
    assert!((with_baked.images["2_Body_ambientOcclusion"].sample_nearest(0.5, 0.5)[0] - 0.2).abs() < 1e-3);
}

#[test]
fn tool_and_view_selections_follow_sanitized_and_disambiguated_preserved_atlas() {
    let mut session = Session::new_project("SanitizedTiled", primitives::udim_plane(), "builtin:udim_plane", None, RESOLUTION).unwrap();
    execute(&mut session, "textureSet.rename", &json!({"ts": 0, "name": "Set/A"})).unwrap();

    // Occupy the sanitized name so the preserved atlas must both sanitize `/` -> `_` and disambiguate to `2_Set_A_ambientOcclusion`
    let existing_png = texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[0.1; 4]).unwrap();
    let occupied = session.import_resource_bytes("Set_A_ambientOcclusion", existing_png).unwrap();
    assert_eq!(occupied, "Set_A_ambientOcclusion");

    execute(&mut session, "bake.run", &json!({"resolution": 16, "maps": ["ambientOcclusion"], "dilation": 0, "ao": {"rays": 4}})).unwrap();
    let original = session.baked_map_resource_name(0, BakedMap::AmbientOcclusion).unwrap().to_string();
    assert_eq!(original, "Set/A_ambientOcclusion");

    // A triplanar fill keeps the whole-atlas image preserved during the two-tile replacement
    let layer = execute(&mut session, "layer.add.image", &json!({"name": original, "channel": "roughness", "projection": "triplanar"})).unwrap()["layer"]
        .as_u64()
        .unwrap();

    session.tool.stencil = Some(StencilState::with_look(&original, session.tool.stencil_look));
    session.tool.brush.alpha_image = Some(original.clone());
    session.tool.mask_image = Some(original.clone());
    execute(&mut session, "viewport.view", &json!({"mode": "image", "image": original})).unwrap();

    let dir = std::env::temp_dir().join(format!("texturecraft-tiled-tool-follow-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tile_1001 = dir.join("ao.1001.png");
    let tile_1002 = dir.join("ao.1002.png");
    image::RgbaImage::from_pixel(16, 16, image::Rgba([40, 40, 40, 255])).save(&tile_1001).unwrap();
    image::RgbaImage::from_pixel(16, 16, image::Rgba([220, 220, 220, 255])).save(&tile_1002).unwrap();

    execute(&mut session, "textureSet.meshMap.import", &json!({"files": [{"path": tile_1001.to_str().unwrap()}, {"path": tile_1002.to_str().unwrap()}]}))
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();

    let saved = "2_Set_A_ambientOcclusion";
    assert_eq!(fill_image_name(&session, layer, Channel::Roughness), Some(saved));
    assert_eq!(session.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some(saved));
    assert_eq!(session.tool.brush.alpha_image.as_deref(), Some(saved));
    assert_eq!(session.tool.mask_image.as_deref(), Some(saved));
    assert_eq!(session.view, texturecraft_engine::ViewMode::Image);
    assert_eq!(session.view_image.as_deref(), Some(saved));

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert_eq!(fill_image_name(&session, layer, Channel::Roughness), Some(original.as_str()));
    assert_eq!(session.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some(original.as_str()));
    assert_eq!(session.tool.brush.alpha_image.as_deref(), Some(original.as_str()));
    assert_eq!(session.tool.mask_image.as_deref(), Some(original.as_str()));
    assert_eq!(session.view, texturecraft_engine::ViewMode::Image);
    assert_eq!(session.view_image.as_deref(), Some(original.as_str()));

    execute(&mut session, "edit.redo", &Value::Null).unwrap();
    assert_eq!(fill_image_name(&session, layer, Channel::Roughness), Some(saved));
    assert_eq!(session.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some(saved));
    assert_eq!(session.tool.brush.alpha_image.as_deref(), Some(saved));
    assert_eq!(session.tool.mask_image.as_deref(), Some(saved));
    assert_eq!(session.view, texturecraft_engine::ViewMode::Image);
    assert_eq!(session.view_image.as_deref(), Some(saved));
}

#[test]
fn live_selection_only_preserves_two_tile_atlas_through_import_and_undo_redo() {
    // Plain name, no layer referencing the two-tile AO bake: only stencil and image view hold it
    let mut session = Session::new_project("LiveSelectionTiled", primitives::udim_plane(), "builtin:udim_plane", None, RESOLUTION).unwrap();
    execute(&mut session, "bake.run", &json!({"resolution": 16, "maps": ["ambientOcclusion"], "dilation": 0, "ao": {"rays": 4}})).unwrap();
    let original = session.baked_map_resource_name(0, BakedMap::AmbientOcclusion).unwrap().to_string();

    session.tool.stencil = Some(StencilState::with_look(&original, session.tool.stencil_look));
    execute(&mut session, "viewport.view", &json!({"mode": "image", "image": original})).unwrap();

    let dir = std::env::temp_dir().join(format!("texturecraft-live-selection-tiled-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tile_1001 = dir.join("ao.1001.png");
    let tile_1002 = dir.join("ao.1002.png");
    image::RgbaImage::from_pixel(16, 16, image::Rgba([40, 40, 40, 255])).save(&tile_1001).unwrap();
    image::RgbaImage::from_pixel(16, 16, image::Rgba([220, 220, 220, 255])).save(&tile_1002).unwrap();

    execute(&mut session, "textureSet.meshMap.import", &json!({"files": [{"path": tile_1001.to_str().unwrap()}, {"path": tile_1002.to_str().unwrap()}]}))
        .unwrap();

    assert_eq!(session.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some(original.as_str()));
    assert_eq!(session.view, texturecraft_engine::ViewMode::Image);
    assert_eq!(session.view_image.as_deref(), Some(original.as_str()));
    assert!(session.doc.resources.contains_key(&original), "whole-atlas PNG is preserved for live selections");
    assert!(session.images.contains_key(&original), "preserved whole-atlas PNG is decoded");
    assert!(!session.is_baked_map_resource(&original));
    let left = session.images[&original].sample_nearest(0.25, 0.5)[0];
    let right = session.images[&original].sample_nearest(0.75, 0.5)[0];
    assert!((left - 40.0 / 255.0).abs() < 0.02, "preserved left half matches tile 1001: {left}");
    assert!((right - 220.0 / 255.0).abs() < 0.02, "preserved right half matches tile 1002: {right}");

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    assert!(session.is_baked_map_resource(&original));
    assert!(!session.doc.resources.contains_key(&original));
    assert_eq!(session.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some(original.as_str()));
    assert_eq!(session.view, texturecraft_engine::ViewMode::Image);
    assert_eq!(session.view_image.as_deref(), Some(original.as_str()));

    execute(&mut session, "edit.redo", &Value::Null).unwrap();
    assert!(!session.is_baked_map_resource(&original));
    assert!(session.doc.resources.contains_key(&original));
    assert!(session.images.contains_key(&original));
    assert_eq!(session.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some(original.as_str()));
    assert_eq!(session.view, texturecraft_engine::ViewMode::Image);
    assert_eq!(session.view_image.as_deref(), Some(original.as_str()));

    // Disambiguated sanitized name, still with no layer referencing it: undo/redo restore both selections
    let mut sanitized = Session::new_project("LiveSelectionSanitized", primitives::udim_plane(), "builtin:udim_plane", None, RESOLUTION).unwrap();
    execute(&mut sanitized, "textureSet.rename", &json!({"ts": 0, "name": "Set/A"})).unwrap();
    let occupied_png = texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[0.1; 4]).unwrap();
    assert_eq!(sanitized.import_resource_bytes("Set_A_ambientOcclusion", occupied_png).unwrap(), "Set_A_ambientOcclusion");
    execute(&mut sanitized, "bake.run", &json!({"resolution": 16, "maps": ["ambientOcclusion"], "dilation": 0, "ao": {"rays": 4}})).unwrap();
    let slash_name = sanitized.baked_map_resource_name(0, BakedMap::AmbientOcclusion).unwrap().to_string();
    assert_eq!(slash_name, "Set/A_ambientOcclusion");

    sanitized.tool.stencil = Some(StencilState::with_look(&slash_name, sanitized.tool.stencil_look));
    execute(&mut sanitized, "viewport.view", &json!({"mode": "image", "image": slash_name})).unwrap();

    execute(&mut sanitized, "textureSet.meshMap.import", &json!({"files": [{"path": tile_1001.to_str().unwrap()}, {"path": tile_1002.to_str().unwrap()}]}))
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();

    let saved = "2_Set_A_ambientOcclusion";
    assert!(sanitized.doc.resources.contains_key(saved));
    assert!(sanitized.images.contains_key(saved));
    assert_eq!(sanitized.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some(saved));
    assert_eq!(sanitized.view, texturecraft_engine::ViewMode::Image);
    assert_eq!(sanitized.view_image.as_deref(), Some(saved));

    execute(&mut sanitized, "edit.undo", &Value::Null).unwrap();
    assert!(sanitized.is_baked_map_resource(&slash_name));
    assert_eq!(sanitized.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some(slash_name.as_str()));
    assert_eq!(sanitized.view, texturecraft_engine::ViewMode::Image);
    assert_eq!(sanitized.view_image.as_deref(), Some(slash_name.as_str()));

    execute(&mut sanitized, "edit.redo", &Value::Null).unwrap();
    assert!(sanitized.doc.resources.contains_key(saved));
    assert!(sanitized.images.contains_key(saved));
    assert_eq!(sanitized.tool.stencil.as_ref().map(|stencil| stencil.image.as_str()), Some(saved));
    assert_eq!(sanitized.view, texturecraft_engine::ViewMode::Image);
    assert_eq!(sanitized.view_image.as_deref(), Some(saved));
}

#[test]
fn smart_material_import_reserves_missing_destination_and_incoming_references() {
    let solid_png = |gray: f32| texturecraft_engine::formats::mcmat::mesh_map_png(2, 1, &[gray; 4]).unwrap();

    // Destination holds `grain.png` (dark) plus a fill referencing a removed `2_grain.png`
    let mut target = plane_session();
    let dark_grain = solid_png(0.2);
    assert_eq!(target.import_resource_bytes("grain.png", dark_grain.clone()).unwrap(), "grain.png");
    assert_eq!(target.import_resource_bytes("2_grain.png", solid_png(0.5)).unwrap(), "2_grain.png");
    let dest_existing = execute(&mut target, "layer.add.image", &json!({"name": "grain.png"})).unwrap()["layer"].as_u64().unwrap();
    let dest_missing = execute(&mut target, "layer.add.image", &json!({"name": "2_grain.png"})).unwrap()["layer"].as_u64().unwrap();
    execute(&mut target, "resource.remove", &json!({"name": "2_grain.png"})).unwrap();
    assert_eq!(fill_image_name(&target, dest_missing, Channel::BaseColor), Some("2_grain.png"));
    assert!(!target.doc.resources.contains_key("2_grain.png"));

    // Incoming smart material holds `grain.png` (bright) on BaseColor and references a removed `3_grain.png` on Roughness
    let mut source = plane_session();
    assert_eq!(source.import_resource_bytes("grain.png", solid_png(0.8)).unwrap(), "grain.png");
    assert_eq!(source.import_resource_bytes("3_grain.png", solid_png(0.5)).unwrap(), "3_grain.png");
    let src_layer = LayerId(execute(&mut source, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap());
    execute(&mut source, "layer.fill.set", &json!({"layer": src_layer.0, "channel": "baseColor", "image": "grain.png"})).unwrap();
    execute(&mut source, "layer.fill.set", &json!({"layer": src_layer.0, "channel": "roughness", "image": "3_grain.png"})).unwrap();
    execute(&mut source, "resource.remove", &json!({"name": "3_grain.png"})).unwrap();
    let incoming_tcmat = source.smart_material_bytes(src_layer, "IncomingGrain").unwrap();

    let added = target.add_smart_material_bytes(&incoming_tcmat).unwrap();
    assert_eq!(fill_image_name(&target, dest_existing, Channel::BaseColor), Some("grain.png"));
    assert_eq!(fill_image_name(&target, dest_missing, Channel::BaseColor), Some("2_grain.png"));
    assert_eq!(fill_image_name(&target, added.0, Channel::Roughness), Some("3_grain.png"), "incoming missing reference stays missing");
    assert_eq!(fill_image_name(&target, added.0, Channel::BaseColor), Some("4_grain.png"), "collision skips both destination and incoming missing references");
    assert!(!target.doc.resources.contains_key("2_grain.png") && !target.images.contains_key("2_grain.png"));
    assert!(!target.doc.resources.contains_key("3_grain.png") && !target.images.contains_key("3_grain.png"));
    assert!((target.images["grain.png"].sample_nearest(0.5, 0.5)[0] - 0.2).abs() < 1e-3);
    assert!((target.images["4_grain.png"].sample_nearest(0.5, 0.5)[0] - 0.8).abs() < 1e-3);

    // Identical-byte reuse of an existing destination resource still works
    let mut identical_source = plane_session();
    assert_eq!(identical_source.import_resource_bytes("grain.png", dark_grain).unwrap(), "grain.png");
    let identical_layer = LayerId(execute(&mut identical_source, "layer.add.image", &json!({"name": "grain.png"})).unwrap()["layer"].as_u64().unwrap());
    let identical_tcmat = identical_source.smart_material_bytes(identical_layer, "SameGrain").unwrap();
    let resources_before = target.doc.resources.len();
    let reused = target.add_smart_material_bytes(&identical_tcmat).unwrap();
    assert_eq!(fill_image_name(&target, reused.0, Channel::BaseColor), Some("grain.png"));
    assert_eq!(target.doc.resources.len(), resources_before, "identical bytes reuse existing resource");

    // A destination layer referencing a missing `orphan.png` blocks an incoming `orphan.png` from taking that exact name
    assert_eq!(target.import_resource_bytes("orphan.png", solid_png(0.3)).unwrap(), "orphan.png");
    let dest_orphan = execute(&mut target, "layer.add.image", &json!({"name": "orphan.png"})).unwrap()["layer"].as_u64().unwrap();
    execute(&mut target, "resource.remove", &json!({"name": "orphan.png"})).unwrap();
    let mut orphan_source = plane_session();
    assert_eq!(orphan_source.import_resource_bytes("orphan.png", solid_png(0.9)).unwrap(), "orphan.png");
    let orphan_layer = LayerId(execute(&mut orphan_source, "layer.add.image", &json!({"name": "orphan.png"})).unwrap()["layer"].as_u64().unwrap());
    let orphan_tcmat = orphan_source.smart_material_bytes(orphan_layer, "IncomingOrphan").unwrap();
    let added_orphan = target.add_smart_material_bytes(&orphan_tcmat).unwrap();
    assert_eq!(fill_image_name(&target, dest_orphan, Channel::BaseColor), Some("orphan.png"));
    assert_eq!(fill_image_name(&target, added_orphan.0, Channel::BaseColor), Some("2_orphan.png"));
    assert!(!target.doc.resources.contains_key("orphan.png") && !target.images.contains_key("orphan.png"));
}

#[test]
fn triplanar_generator_texture_keeps_whole_atlas_after_two_tile_replacement() {
    let mut session = Session::new_project("TriplanarGeneratorTiled", primitives::udim_plane(), "builtin:udim_plane", None, RESOLUTION).unwrap();
    execute(&mut session, "bake.run", &json!({"resolution": 16, "maps": ["ambientOcclusion"], "dilation": 0, "ao": {"rays": 4}})).unwrap();
    let original = session.baked_map_resource_name(0, BakedMap::AmbientOcclusion).unwrap().to_string();

    // Give the two UDIM halves distinct values (left 1001 = 40/255, right 1002 = 220/255)
    let tile_width = 16usize;
    let atlas_width = tile_width * 2;
    let atlas_height = 16usize;
    let low_value = 40.0 / 255.0;
    let high_value = 220.0 / 255.0;
    let mut atlas = vec![0.0f32; atlas_width * atlas_height];
    for y in 0..atlas_height {
        for x in 0..atlas_width {
            atlas[y * atlas_width + x] = if x < tile_width { low_value } else { high_value };
        }
    }
    let baked = session.doc.baked.get_mut(&0).unwrap();
    baked.resolution = atlas_width as u32;
    baked.maps.insert(BakedMap::AmbientOcclusion, std::sync::Arc::new(atlas));
    session.sync_images();

    // UV fill on Metallic still converts to ImageTiles; generator triplanar texture on BaseColor mask keeps Source::Image
    let uv_layer = execute(&mut session, "layer.add.image", &json!({"name": original, "channel": "metallic"})).unwrap()["layer"].as_u64().unwrap();

    let base = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": base, "channel": "baseColor", "color": [0.0, 0.0, 0.0]})).unwrap();

    let masked = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": masked, "channel": "baseColor", "color": [1.0, 1.0, 1.0]})).unwrap();
    execute(&mut session, "mask.add.black", &json!({"layer": masked})).unwrap();
    let effect = execute(&mut session, "effect.add.generator", &json!({"layer": masked, "generator": "ambientOcclusion"})).unwrap()["effect"].as_u64().unwrap();
    execute(
        &mut session,
        "effect.set",
        &json!({
            "effect": effect,
            "useTexture": true,
            "textureOpacity": 1.0,
            "textureBlend": "normal",
            "textureTriplanar": true,
            "textureScale": 2.0,
            "input": "texture",
            "inputImage": original
        }),
    )
    .unwrap();
    session.update();

    let (width, height) = session.caches[0].size;
    let capture = |session: &Session| -> Vec<f32> {
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                pixels.push(session.caches[0].composite.value(Channel::BaseColor, x, y)[0]);
            }
        }
        pixels
    };
    let before = capture(&session);
    let before_slice = before.as_slice();
    let tile_1001_pixels = (0..height).flat_map(|y| (0..width / 2).map(move |x| before_slice[(y * width + x) as usize]));
    assert!(
        tile_1001_pixels.clone().any(|value| value < 0.3) && tile_1001_pixels.clone().any(|value| value > 0.7),
        "triplanar generator texture must sample both halves of the atlas within tile 1001"
    );

    let dir = std::env::temp_dir().join(format!("texturecraft-triplanar-gen-tiled-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tile_1001 = dir.join("Plane_ao.1001.png");
    let tile_1002 = dir.join("Plane_ao.1002.png");
    image::RgbaImage::from_pixel(16, 16, image::Rgba([40, 40, 40, 255])).save(&tile_1001).unwrap();
    image::RgbaImage::from_pixel(16, 16, image::Rgba([220, 220, 220, 255])).save(&tile_1002).unwrap();

    execute(&mut session, "textureSet.meshMap.import", &json!({"files": [{"path": tile_1001.to_str().unwrap()}, {"path": tile_1002.to_str().unwrap()}]}))
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();

    let EffectKind::Generator(generator) = &session.doc.project.effect(LayerId(effect)).unwrap().1.kind else {
        panic!("expected generator effect");
    };
    let Some(Source::Image { name: preserved_name, .. }) = generator.texture.as_ref().and_then(|texture| texture.source.as_ref()) else {
        panic!("triplanar generator texture must keep Source::Image: {:?}", generator.texture);
    };
    let preserved_name = preserved_name.clone();
    assert!(session.doc.resources.contains_key(&preserved_name), "preserved whole-atlas resource is stored");
    assert!(session.images.contains_key(&preserved_name), "preserved whole-atlas resource is decoded");

    let LayerKind::Fill(uv_fill) = &session.doc.project.layers[&LayerId(uv_layer)].kind else { panic!("expected UV fill") };
    assert!(
        matches!(uv_fill.sources.get(&Channel::Metallic), Some(Source::ImageTiles { tiles, .. }) if tiles.contains_key(&1001) && tiles.contains_key(&1002)),
        "UV fill still upgrades to ImageTiles: {:?}",
        uv_fill.sources.get(&Channel::Metallic)
    );

    session.update();
    let after = capture(&session);
    let max_diff = before.iter().zip(&after).map(|(want, got)| (want - got).abs()).fold(0.0f32, f32::max);
    assert!(max_diff < 1e-3, "triplanar generator mask output changed after two-tile replacement: max diff {max_diff}");

    execute(&mut session, "edit.undo", &Value::Null).unwrap();
    let EffectKind::Generator(undone_generator) = &session.doc.project.effect(LayerId(effect)).unwrap().1.kind else {
        panic!("expected generator effect");
    };
    assert_eq!(undone_generator.texture.as_ref().and_then(|texture| texture.source.as_ref()), Some(&Source::image(original.clone())));
    assert!(session.is_baked_map_resource(&original));
    session.update();
    let undone = capture(&session);
    let undo_diff = before.iter().zip(&undone).map(|(want, got)| (want - got).abs()).fold(0.0f32, f32::max);
    assert!(undo_diff < 1e-4, "undo restores the original triplanar generator output: max diff {undo_diff}");
}

#[test]
fn fresh_bake_on_two_tile_udim_exposes_one_resource_and_samples_each_tile() {
    let mut session = Session::new_project("TwoTileFresh", primitives::udim_plane(), "builtin:udim_plane", None, RESOLUTION).unwrap();
    assert_eq!(session.doc.project.texture_sets[0].uv_tiles, [1001, 1002]);

    // Build a stepped high-poly mesh: recessed over tile 1001 (x < 0) and raised over tile 1002 (x > 0)
    let low = session.source_mesh();
    let mut high_obj = String::from("o High\n");
    for position in &low.positions {
        let offset_y = if position.x < 0.0 { -0.06 } else { 0.06 };
        high_obj += &format!("v {} {} {}\n", position.x, position.y + offset_y, position.z);
    }
    for triangle in low.indices.as_chunks::<3>().0 {
        high_obj += &format!("f {} {} {}\n", triangle[0] + 1, triangle[1] + 1, triangle[2] + 1);
    }
    session.add_high_poly_bytes("stepped.obj", high_obj.into_bytes()).unwrap();

    execute(&mut session, "bake.run", &json!({"resolution": 32, "maps": ["height", "position"], "dilation": 0, "maxFrontal": 0.1, "maxRear": 0.1})).unwrap();

    // Each baked map shows up once in resource.list and in the picker store, not once per tile
    let expected = ["Plane_height", "Plane_position"];
    assert_eq!(listed_names(&mut session), expected);
    assert_eq!(session.image_resource_names(), expected);
    assert_eq!(session.images.len(), expected.len());

    let (width, height) = session.caches[0].size;
    let block_scales = session.doc.project.texture_sets[0].block_scales();
    let baked = session.baked(0).expect("baked maps exist").clone();
    let sample_points = [
        ("tile 1001 left quarter", width / 8, height / 2),
        ("tile 1001 right quarter", 3 * width / 8, height / 2),
        ("tile 1002 left quarter", 5 * width / 8, height / 2),
        ("tile 1002 center", 3 * width / 4, height / 2),
        ("tile 1002 right quarter", 7 * width / 8, height / 2),
    ];
    let baked_1001 = baked.sample_working(BakedMap::Height, width / 8, height / 2, (width, height), &block_scales).unwrap()[0];
    let baked_1002 = baked.sample_working(BakedMap::Height, 5 * width / 8, height / 2, (width, height), &block_scales).unwrap()[0];
    assert!(baked_1002 - baked_1001 > 0.4, "baked height must clearly separate tiles 1001 ({baked_1001}) and 1002 ({baked_1002})");

    // Fill layer using the baked resources samples the matching tile for every part of the mesh
    let fill = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": fill, "channel": "roughness", "image": "Plane_height"})).unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": fill, "channel": "baseColor", "image": "Plane_position"})).unwrap();
    session.update();
    for (label, x, y) in sample_points {
        let want_height = baked.sample_working(BakedMap::Height, x, y, (width, height), &block_scales).unwrap()[0];
        let got_height = session.caches[0].composite.value(Channel::Roughness, x, y)[0];
        assert!((got_height - want_height).abs() < 0.03, "fill roughness at {label}: got {got_height}, want {want_height}");

        // Position is stored linear, while BaseColor linearizes sRGB-flagged images; compare the red channel's tile side
        let got_red = session.caches[0].composite.value(Channel::BaseColor, x, y)[0];
        if x < width / 2 {
            assert!(got_red < 0.25, "fill baseColor position X at {label} must stay on tile 1001: got {got_red}");
        } else {
            assert!(got_red > 0.25, "fill baseColor position X at {label} must stay on tile 1002: got {got_red}");
        }
    }

    // Reopening a saved project keeps one resource per map and per-tile sampling
    let mut reopened = Session::from_project_bytes(&session.to_project_bytes().unwrap()).unwrap();
    assert_eq!(listed_names(&mut reopened), expected);
    assert_eq!(reopened.image_resource_names(), expected);
    reopened.update();
    let reopened_1001 = reopened.caches[0].composite.value(Channel::Roughness, 3 * width / 8, height / 2)[0];
    let reopened_1002 = reopened.caches[0].composite.value(Channel::Roughness, 5 * width / 8, height / 2)[0];
    assert!((reopened_1001 - baked_1001).abs() < 0.03, "reopened fill roughness on tile 1001: got {reopened_1001}, want {baked_1001}");
    assert!((reopened_1002 - baked_1002).abs() < 0.03, "reopened fill roughness on tile 1002: got {reopened_1002}, want {baked_1002}");

    // Mask fill, filter input, and generator input picking the baked map also read the matching tile
    let base = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": base, "channel": "baseColor", "color": [0.0, 0.0, 0.0]})).unwrap();

    let masked = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "layer.fill.set", &json!({"layer": masked, "channel": "baseColor", "color": [1.0, 1.0, 1.0]})).unwrap();
    execute(&mut session, "mask.add.bitmap", &json!({"layer": masked, "image": "Plane_height"})).unwrap();
    session.update();
    let mask_1001 = session.caches[0].composite.value(Channel::BaseColor, 3 * width / 8, height / 2)[0];
    let mask_1002 = session.caches[0].composite.value(Channel::BaseColor, 5 * width / 8, height / 2)[0];
    assert!((mask_1001 - baked_1001).abs() < 0.03, "bitmap mask on tile 1001: got {mask_1001}, want {baked_1001}");
    assert!((mask_1002 - baked_1002).abs() < 0.03, "bitmap mask on tile 1002: got {mask_1002}, want {baked_1002}");

    // Filter custom input (Grayscale Conversion) reading the baked map
    let filter_layer = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "mask.add.white", &json!({"layer": filter_layer})).unwrap();
    let filter_effect =
        execute(&mut session, "effect.add.filter", &json!({"layer": filter_layer, "target": "mask", "filter": "grayscale", "channelInput": "customInput"}))
            .unwrap()["effect"]
            .as_u64()
            .unwrap();
    execute(&mut session, "layer.fill.set", &json!({"effect": filter_effect, "input": "customInput", "image": "Plane_height"})).unwrap();
    session.update();
    let filter_1001 = session.mask_at(LayerId(filter_layer), &[(3 * width / 8, height / 2)]).unwrap()[0];
    let filter_1002 = session.mask_at(LayerId(filter_layer), &[(5 * width / 8, height / 2)]).unwrap()[0];
    assert!(filter_1002 - filter_1001 > 0.3, "filter input must sample tile 1002 ({filter_1002}) higher than tile 1001 ({filter_1001})");

    // Generator mesh-map override input reading the baked map
    let gen_layer = execute(&mut session, "layer.add.fill", &Value::Null).unwrap()["layer"].as_u64().unwrap();
    execute(&mut session, "mask.add.black", &json!({"layer": gen_layer})).unwrap();
    let gen_effect =
        execute(&mut session, "effect.add.generator", &json!({"layer": gen_layer, "generator": "ambientOcclusion", "invert": false})).unwrap()["effect"]
            .as_u64()
            .unwrap();
    execute(&mut session, "effect.set", &json!({"effect": gen_effect, "input": "ambientOcclusion", "inputImage": "Plane_height"})).unwrap();
    session.update();
    let gen_1001 = session.mask_at(LayerId(gen_layer), &[(3 * width / 8, height / 2)]).unwrap()[0];
    let gen_1002 = session.mask_at(LayerId(gen_layer), &[(5 * width / 8, height / 2)]).unwrap()[0];
    assert!(gen_1002 - gen_1001 > 0.3, "generator input must sample tile 1002 ({gen_1002}) higher than tile 1001 ({gen_1001})");
}
