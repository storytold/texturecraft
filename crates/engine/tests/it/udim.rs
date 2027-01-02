//! UV tiles (UDIM): one atlas of `resolution²` blocks per texture set.

use serde_json::{Value, json};
use texturecraft_engine::core::{BakedMap, Channel};
use texturecraft_engine::geom::glam::{Vec2, Vec3};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

const RES: u32 = 128;

/// The UDIM plane (tile 1001 at x < 0, 1002 at x > 0) seen from above.
fn session() -> Session {
    let mut s = Session::new_project("t", primitives::udim_plane().unwrap(), "builtin:udim_plane", None, RES).unwrap();
    s.viewport = Vec2::new(400.0, 400.0);
    s.camera.yaw = 0.0;
    s.camera.pitch = 1.3;
    s.update();
    s
}

fn screen(s: &Session, p: Vec3) -> Vec2 {
    let n = s.camera.project(p, 1.0).unwrap();
    Vec2::new((n.x * 0.5 + 0.5) * s.viewport.x, (0.5 - n.y * 0.5) * s.viewport.y)
}

/// Red texels in the atlas block of tile 1001 (left) and 1002 (right).
fn red_per_tile(s: &Session) -> [usize; 2] {
    let c = &s.caches[0].composite;
    let mut n = [0; 2];
    for y in 0..RES {
        for x in 0..2 * RES {
            let v = c.value(Channel::BaseColor, x, y);
            if v[0] > 0.5 && v[1] < 0.2 {
                n[(x / RES) as usize] += 1;
            }
        }
    }
    n
}

fn paint_red_at(s: &mut Session, p: Vec3) {
    execute(s, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();
    execute(s, "tool.brush", &json!({"size": 10, "hardness": 90})).unwrap();
    let (a, b) = (screen(s, p - Vec3::X * 0.2), screen(s, p + Vec3::X * 0.2));
    execute(s, "tool.stroke", &json!({"points": [[a.x, a.y], [b.x, b.y]]})).unwrap();
    s.update();
}

#[test]
fn tile_details_end_the_pending_stroke_before_their_undo_step() {
    let mut s = session();
    execute(&mut s, "tool.material", &json!({"channel": "baseColor", "color": [1.0, 0.0, 0.0]})).unwrap();
    execute(&mut s, "tool.brush", &json!({"size": 10, "hardness": 90})).unwrap();
    for (field, hit) in [("name", false), ("description", true)] {
        let before = s.history_labels().len();
        let start = if hit { screen(&s, Vec3::X) } else { -s.viewport };
        assert_eq!(s.begin_stroke(start, s.viewport, 1.0).unwrap(), hit);
        assert!(s.stroke_active());

        execute(&mut s, "textureSet.tile.details", &json!({"tile": 1001, (field): "Sleeve"})).unwrap();
        assert!(!s.stroke_active());
        s.end_stroke().unwrap();

        assert_eq!(s.history_labels().len(), before + 1 + usize::from(hit));
        let tile = &execute(&mut s, "textureSet.inspect", &Value::Null).unwrap()["tiles"][0];
        assert_eq!(tile[field], "Sleeve");
        s.undo().unwrap();
        assert!(execute(&mut s, "textureSet.inspect", &Value::Null).unwrap()["tiles"][0].get(field).is_none());
        if hit {
            s.update();
            assert!(red_per_tile(&s)[1] > 0);
            s.undo().unwrap();
            s.update();
            assert_eq!(red_per_tile(&s)[1], 0);
        }
    }
}

fn check_materialx_folder(folder: &str, reserved: &[&str]) {
    let mut s = session();
    execute(&mut s, "textureSet.rename", &json!({"ts": 0, "name": "Body"})).unwrap();
    execute(&mut s, "textureSet.tile.details", &json!({"tile": 1001, "name": "custom"})).unwrap();
    let mut preset = texturecraft_engine::formats::builtin_preset("OpenPBR (separate maps)").unwrap();
    preset.maps.truncate(1);
    let dir = tempfile::tempdir().unwrap();
    preset.maps[0].file = format!("{folder}/$uvTileName");
    let params = json!({"ts": 0, "dir": dir.path(), "preset": preset, "materialX": true, "reservedNames": reserved});

    let result = execute(&mut s, "file.exportTextures", &params).unwrap();

    assert!(dir.path().join(folder).join("custom.1001.png").is_file());
    let material = std::fs::read_to_string(dir.path().join("udim_plane_Body.mtlx")).unwrap();
    let pattern = result["materialUdimPatterns"].as_array().unwrap().iter().filter_map(Value::as_str).find(|pattern| pattern.contains("base_color")).unwrap();
    assert!(material.contains(&pattern.replace("<UDIM>", "&lt;UDIM&gt;")));
    for tile in ["1001", "1002"] {
        assert!(dir.path().join(pattern.replace("<UDIM>", tile)).is_file());
    }
}

#[test]
fn a_named_tile_folder_does_not_abort_the_materialx_export() {
    let mut s = session();
    execute(&mut s, "textureSet.rename", &json!({"ts": 0, "name": "Body"})).unwrap();
    let folder = "udim_plane_Body.mtlx";
    execute(&mut s, "textureSet.tile.details", &json!({"tile": 1001, "name": folder})).unwrap();
    let mut preset = texturecraft_engine::formats::builtin_preset("OpenPBR (separate maps)").unwrap();
    preset.maps.truncate(1);
    preset.maps[0].file = "$uvTileName/custom".into();
    let dir = tempfile::tempdir().unwrap();
    let mut export = |reserved: &[&str]| {
        let params = json!({"ts": 0, "dir": dir.path(), "preset": preset, "materialX": true, "reservedNames": reserved});
        let result = execute(&mut s, "file.exportTextures", &params).unwrap();
        assert!(dir.path().join(folder).join("custom.1001.png").is_file());
        let files = result["files"].as_array().unwrap().iter().filter_map(Value::as_str);
        let documents: Vec<_> = files.filter(|file| file.ends_with(".mtlx")).map(std::path::Path::new).collect();
        assert_eq!(documents.len(), 1, "{result}");
        let path = documents[0];
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(!name.eq_ignore_ascii_case(folder));
        assert_eq!(path.parent(), Some(dir.path()));
        let material = std::fs::read_to_string(path).unwrap();
        assert!(material.contains("nodename=\"image_base_color\""));
        let mut warnings = result["warnings"].as_array().unwrap().iter().filter_map(Value::as_str);
        assert!(warnings.any(|text| text.contains(folder) && text.contains(name)));
        path.to_owned()
    };

    let occupied = export(&[]);
    std::fs::write(&occupied, "existing").unwrap();
    let next = export(&[]);
    assert_eq!(std::fs::read_to_string(&occupied).unwrap(), "existing");

    std::fs::remove_file(&next).unwrap();
    let reserved = next.file_name().unwrap().to_str().unwrap().to_uppercase();
    let last = export(&[&reserved]);
    assert!(!last.file_name().unwrap().to_str().unwrap().eq_ignore_ascii_case(&reserved));
}

#[test]
fn materialx_companions_leave_named_tile_folders_intact() {
    check_materialx_folder("udim_plane_Body_base_color.1001.png", &[]);
}

#[test]
fn renamed_materialx_companions_leave_named_tile_folders_intact() {
    check_materialx_folder("mtlx_0_1_base_color.1001.png", &["udim_plane_Body_base_color.1001.png"]);
}

#[test]
fn materialx_companions_avoid_named_tiles_from_earlier_export_commands() {
    let mut s = session();
    execute(&mut s, "textureSet.rename", &json!({"ts": 0, "name": "Body"})).unwrap();
    let mut preset = texturecraft_engine::formats::builtin_preset("OpenPBR (separate maps)").unwrap();
    preset.maps.truncate(1);
    preset.maps[0].file = "$mesh_$textureSet_custom".into();
    for tile in ["1001", "1003"] {
        let dir = tempfile::tempdir().unwrap();
        let earlier = format!("udim_plane_Body_base_color.{tile}.png");
        let params = json!({"ts": 0, "dir": dir.path(), "preset": preset, "materialX": true, "reservedNames": [earlier]});

        let result = execute(&mut s, "file.exportTextures", &params).unwrap();

        let material = std::fs::read_to_string(dir.path().join("udim_plane_Body.mtlx")).unwrap();
        assert!(material.contains("nodename=\"image_base_color\""), "{result}");
        let pattern =
            result["materialUdimPatterns"].as_array().unwrap().iter().filter_map(Value::as_str).find(|pattern| pattern.contains("base_color")).unwrap();
        assert_ne!(pattern.replace("<UDIM>", tile), earlier);
        assert!(material.contains(&pattern.replace("<UDIM>", "&lt;UDIM&gt;")));
        for written in ["1001", "1002"] {
            assert!(dir.path().join(pattern.replace("<UDIM>", written)).is_file());
        }
    }
}

#[test]
fn a_tile_label_cannot_displace_one_tile_of_a_materialx_companion() {
    let mut s = session();
    execute(&mut s, "textureSet.rename", &json!({"ts": 0, "name": "Body"})).unwrap();
    execute(&mut s, "textureSet.tile.details", &json!({"tile": 1001, "name": "udim_plane_Body_base_color"})).unwrap();
    let mut preset = texturecraft_engine::formats::builtin_preset("OpenPBR (separate maps)").unwrap();
    preset.maps.truncate(1);
    preset.maps[0].file = "$uvTileName".into();
    let mut reserved = Vec::new();
    for _ in 0..2 {
        let dir = tempfile::tempdir().unwrap();
        let params = json!({"ts": 0, "dir": dir.path(), "preset": preset, "materialX": true, "reservedNames": reserved});

        let result = execute(&mut s, "file.exportTextures", &params).unwrap();

        assert!(dir.path().join("udim_plane_Body_base_color.1001.png").is_file());
        assert!(dir.path().join("1002.1002.png").is_file());
        let material = std::fs::read_to_string(dir.path().join("udim_plane_Body.mtlx")).unwrap();
        assert!(material.contains("nodename=\"image_base_color\""), "{result}");
        let pattern =
            result["materialUdimPatterns"].as_array().unwrap().iter().filter_map(Value::as_str).find(|pattern| pattern.contains("base_color")).unwrap();
        assert!(!reserved.iter().any(|prior| prior == pattern));
        assert!(material.contains(&pattern.replace("<UDIM>", "&lt;UDIM&gt;")));
        for tile in ["1001", "1002"] {
            let file = pattern.replace("<UDIM>", tile);
            assert_ne!(file, "udim_plane_Body_base_color.1001.png");
            assert!(dir.path().join(file).is_file());
        }
        reserved.push(pattern.to_owned());
    }
}

#[test]
fn named_tiles_warn_about_unbound_usd_maps_and_keep_materialx_companions() {
    let mut s = session();
    execute(&mut s, "textureSet.tile.details", &json!({"tile": 1001, "name": "Sleeve"})).unwrap();
    let mut preset = texturecraft_engine::formats::builtin_preset("OpenPBR (separate maps)").unwrap();
    preset.maps.truncate(1);
    preset.maps[0].file = "$uvTileName_base_color".into();
    let dir = tempfile::tempdir().unwrap();
    let export = json!({"ts": 0, "dir": dir.path(), "preset": preset, "usdAsset": true, "materialX": true});

    let result = execute(&mut s, "file.exportTextures", &export).unwrap();

    let files = result["files"].as_array().unwrap().iter().filter_map(Value::as_str).collect::<Vec<_>>();
    assert!(files.iter().any(|file| file.ends_with(".usd")), "{result}");
    assert!(dir.path().join("Sleeve_base_color.1001.png").is_file());
    let material = std::fs::read_to_string(files.iter().find(|file| file.ends_with(".mtlx")).unwrap()).unwrap();
    assert!(material.contains("_base_color.&lt;UDIM&gt;.png"), "{material}");
    let warnings = result["warnings"].as_array().unwrap().iter().filter_map(Value::as_str);
    assert_eq!(warnings.filter(|text| text.contains("USD asset") && text.contains("Sleeve_base_color") && text.contains("<UDIM>")).count(), 1, "{result}");
}

#[test]
fn tile_details_survive_save_undo_and_template_export() {
    let mut s = session();
    let cmd = "textureSet.tile.details";
    let params = json!({"tile": 1002, "name": " Arm/Left ", "description": "Outer sleeve"});
    let before = s.history_labels().len();
    for bad in [
        json!({"tile": 1001.8, "name": "X"}),
        json!({"tile": 1003, "name": "X"}),
        json!({"tile": 1001, "name": 42}),
        json!({"tile": 1002, "name": "x".repeat(129)}),
    ] {
        assert!(execute(&mut s, cmd, &bad).is_err());
    }
    execute(&mut s, cmd, &params).unwrap();
    execute(&mut s, cmd, &params).unwrap();
    assert_eq!(s.history_labels().len(), before + 1);
    let mut reopened = Session::from_project_bytes(&s.to_project_bytes().unwrap()).unwrap();
    let tiles = &execute(&mut reopened, "textureSet.inspect", &Value::Null).unwrap()["tiles"];
    assert_eq!(tiles[1]["name"], "Arm/Left");
    assert_eq!(tiles[1]["description"], "Outer sleeve");
    assert!(tiles[0].get("name").is_none());
    s.undo().unwrap();
    assert!(execute(&mut s, "textureSet.inspect", &Value::Null).unwrap()["tiles"][1].get("name").is_none());

    let dir = tempfile::tempdir().unwrap();
    let export = json!({"ts": 0, "dir": dir.path(), "preset": {"name": "Tiles", "maps": [
        {"file": "Part_$uvTileName.$udim", "format": "Png", "bit_depth": 8, "channels": [["L", {"Channel": {"channel": "Roughness"}}]]}
    ]}});
    let plan = execute(&mut reopened, "export.plan", &export).unwrap();
    assert_eq!(plan[0]["file"], "Part_1001.1001.png");
    assert_eq!(plan[1]["file"], "Part_Arm_Left.1002.png");
    assert!(plan.as_array().unwrap().iter().all(|entry| entry["udimPattern"].is_null()));
    execute(&mut reopened, "file.exportTextures", &export).unwrap();
    assert!(dir.path().join("Part_Arm_Left.1002.png").is_file());
    let cleared = execute(&mut reopened, cmd, &json!({"tile": 1002, "name": ""})).unwrap();
    assert_eq!(cleared["description"], "Outer sleeve");
    execute(&mut reopened, "textureSet.uvTiles", &json!({"enabled": false})).unwrap();
    execute(&mut reopened, "textureSet.uvTiles", &json!({"enabled": true})).unwrap();
    assert!(execute(&mut reopened, "textureSet.inspect", &Value::Null).unwrap()["tiles"][1].get("description").is_none());
}

#[test]
fn uv_tiles_are_detected_and_inspected() {
    let mut session = session();
    let set = execute(&mut session, "textureSet.inspect", &Value::Null).unwrap();
    assert_eq!(set["uvTiles"], json!([1001, 1002]));
    assert_eq!(set["size"], json!([2 * RES, RES]));
    assert_eq!(
        set["tiles"],
        json!([{ "udim": 1001, "block": [0, 0], "resolution": RES, "bakeEnabled": true }, { "udim": 1002, "block": [1, 0], "resolution": RES, "bakeEnabled": true }])
    );
    assert_eq!(session.caches[0].size, (2 * RES, RES));

    // Explicit modes: classic on the UDIM plane, one tile on a 0..1 mesh
    execute(&mut session, "project.new", &json!({"mesh": "udim_plane", "resolution": RES, "uvTiles": false})).unwrap();
    assert!(session.doc.project.texture_sets[0].uv_tiles.is_empty());
    execute(&mut session, "project.new", &json!({"mesh": "plane", "resolution": RES})).unwrap();
    assert!(session.doc.project.texture_sets[0].uv_tiles.is_empty(), "UVs in 0..1 stay classic");
    execute(&mut session, "project.new", &json!({"mesh": "plane", "resolution": RES, "uvTiles": true})).unwrap();
    assert_eq!(session.doc.project.texture_sets[0].uv_tiles, vec![1001]);
    assert_eq!(session.caches[0].size, (RES, RES));
}

#[test]
fn strokes_land_in_their_tile_only() {
    let mut s = session();
    let hit = s.pick(screen(&s, Vec3::new(1.0, 0.0, 0.0)), s.viewport).unwrap();
    assert!(hit.uv.x > 0.5 && hit.uv.x < 1.0, "atlas UV of tile 1002: {:?}", hit.uv);
    paint_red_at(&mut s, Vec3::new(1.0, 0.0, 0.0));
    let [left, right] = red_per_tile(&s);
    assert!(right > 100 && left == 0, "tile 1001: {left}, tile 1002: {right}");
    paint_red_at(&mut s, Vec3::new(-1.0, 0.0, 0.0));
    let [left, right2] = red_per_tile(&s);
    assert!(left > 100 && right2 == right, "tile 1001: {left}, tile 1002: {right2}");
}

#[test]
fn export_writes_one_file_per_tile() {
    let mut s = session();
    paint_red_at(&mut s, Vec3::new(1.0, 0.0, 0.0));
    let dir = std::env::temp_dir().join(format!("tc_udim_export_{}", std::process::id()));
    let r = execute(&mut s, "file.exportTextures", &json!({"dir": dir.display().to_string(), "preset": "Document channels + Normal + AO"})).unwrap();
    let files: Vec<String> = r["files"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect();
    let base = |tile: &str| {
        files.iter().find(|f| f.contains("ase") && f.ends_with(&format!(".{tile}.png"))).cloned().unwrap_or_else(|| panic!("no {tile} base color in {files:?}"))
    };
    let red = |path: String| {
        let img = image::open(path).unwrap().to_rgb8();
        assert_eq!(img.dimensions(), (RES, RES));
        img.pixels().filter(|p| p[0] > 200 && p[1] < 60).count()
    };
    assert_eq!(red(base("1001")), 0, "tile 1001 is unpainted");
    assert!(red(base("1002")) > 100, "tile 1002 holds the stroke");
    let plan = execute(&mut s, "export.plan", &json!({"preset": "Document channels + Normal + AO"})).unwrap();
    assert!(plan.as_array().unwrap().iter().all(|f| f["file"].as_str().unwrap().contains(".100")), "{plan}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn projects_round_trip_and_meshes_export_their_own_uvs() {
    let mut s = session();
    paint_red_at(&mut s, Vec3::new(1.0, 0.0, 0.0));
    let red = red_per_tile(&s);
    let mut back = Session::from_project_bytes(&s.to_project_bytes().unwrap()).unwrap();
    back.update();
    assert_eq!(back.doc.project.texture_sets[0].uv_tiles, vec![1001, 1002]);
    assert_eq!(red_per_tile(&back), red);
    // OBJ export keeps the mesh's UDIM UVs; the working mesh is in atlas space.
    assert!(s.mesh.uvs.iter().all(|uv| (0.0..=1.0).contains(&uv.x)));
    let obj = String::from_utf8(s.mesh_obj_bytes().unwrap()).unwrap();
    let max_u = obj.lines().filter_map(|l| l.strip_prefix("vt ")).filter_map(|l| l.split_whitespace().next()?.parse::<f32>().ok()).fold(0.0f32, f32::max);
    assert!((max_u - 2.0).abs() < 1e-4, "{max_u}");
    // With its MTL: the same UVs, and no maps for the UV-tiled set (one image cannot hold them).
    let (with_mtl, files) = s.mesh_obj_with_mtl("plane").unwrap();
    let body = obj.strip_prefix("o ").or_else(|| obj.split_once("\no ").map(|(_, rest)| rest)).unwrap();
    assert!(String::from_utf8(with_mtl).unwrap().ends_with(body));
    assert_eq!(files.len(), 1, "the MTL alone");

    // GLB export embeds the UDIM tile atlas and reopens with UVs in [0, 1] atlas space.
    let dir = std::env::temp_dir().join(format!("tc_udim_glb_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let glb_reply = execute(&mut s, "file.exportMesh", &json!({ "path": dir.join("plane.glb"), "format": "glb" })).unwrap();
    let glb_bytes = std::fs::read(glb_reply["path"].as_str().unwrap()).unwrap();
    let back = texturecraft_formats::import_mesh_bytes("plane.glb", &glb_bytes).unwrap();
    assert_eq!(back.mesh.triangle_count(), s.mesh.triangle_count());
    assert_eq!(back.mesh.materials, s.mesh.materials);
    assert!(back.mesh.uvs.iter().all(|uv| (0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y)));
    assert!(glb_bytes.windows(9).filter(|w| *w == b"image/png").count() >= 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn baking_covers_every_tile() {
    let mut s = session();
    execute(&mut s, "bake.run", &json!({"resolution": 128, "rays": 4, "maps": ["position", "ambientOcclusion"]})).unwrap();
    let baked = s.baked(0).unwrap();
    assert_eq!((baked.resolution, baked.height(BakedMap::Position)), (256, 128));
    // Position x grows across the atlas: tile 1001 holds x < 0, tile 1002 x > 0.
    let pos = &baked.maps[&BakedMap::Position];
    let x_at = |x: usize| pos[(64 * 256 + x) * 3];
    assert!(x_at(10) < 0.3 && x_at(250) > 0.7, "{} {}", x_at(10), x_at(250));
    s.update();
}

/// A UV-tiled set takes a mesh map from one image per tile, found by the tile number in the
/// name; each tile's block of the atlas reads its own image.
#[test]
fn mesh_maps_from_images_take_one_image_per_tile() {
    let mut s = session();
    let png = |v: u8| {
        let mut out = Vec::new();
        image::RgbaImage::from_pixel(4, 4, image::Rgba([v, v, v, 255])).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    };
    let set = |s: &mut Session, image: &str| execute(s, "textureSet.meshMap.set", &json!({"map": "ambientOcclusion", "image": image}));
    let left = s.import_resource_bytes("ao.1001.png", png(255)).unwrap();
    assert!(set(&mut s, &left).unwrap_err().to_string().contains("ao.1002.png"), "tile 1002 has no image yet");
    let plain = s.import_resource_bytes("ao.png", png(255)).unwrap();
    assert!(set(&mut s, &plain).is_err(), "no tile number in the name");
    s.import_resource_bytes("ao.1002.png", png(0)).unwrap();
    let r = set(&mut s, &left).unwrap()["resolution"].as_u64().unwrap() as usize;
    let ao = &s.doc.baked[&0].maps[&BakedMap::AmbientOcclusion];
    let h = ao.len() / r;
    assert_eq!(r, 2 * h, "a block of the bake size per tile, side by side");
    let at = |x: usize| ao[(h / 2) * r + x];
    assert!(at(r / 4) > 0.95 && at(3 * r / 4) < 0.05, "1001 on the left, 1002 on the right: {} {}", at(r / 4), at(3 * r / 4));
}
