//! `file.scanTextureLibrary` / `file.makeSmartMaterials`: a folder of PBR texture sets becomes one named smart material per set

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, Fill, LayerKind, NormalFormat, Source};
use texturecraft_engine::geom::primitives;
use texturecraft_engine::{Session, execute};

const MAPS: [&str; 5] = ["basecolor", "roughness", "height", "normal_gl", "normal_dx"];

fn session() -> Session {
    Session::new_project("t", primitives::builtin("plane").unwrap(), "builtin:plane", None, 128).unwrap()
}

/// Writes `maps` of the material `stem` as plain images of `color` into `folder`
fn write_maps(folder: &Path, stem: &str, size: &str, maps: &[&str], color: [u8; 3]) {
    std::fs::create_dir_all(folder).unwrap();
    for map in maps {
        let color = if map.starts_with("normal") { [128, 128, 255] } else { color };
        image::RgbImage::from_pixel(4, 4, image::Rgb(color)).save(folder.join(format!("{stem}_{map}_{size}.png"))).unwrap();
    }
}

fn scan(library: &Path) -> Value {
    execute(&mut session(), "file.scanTextureLibrary", &json!({ "path": library })).unwrap()
}

fn sizes(scan: &Value) -> BTreeMap<String, u64> {
    scan["materials"].as_array().unwrap().iter().map(|m| (m["name"].as_str().unwrap().to_owned(), m["size"].as_u64().unwrap())).collect()
}

fn make(library: &Path, out: &Path, extra: Value) -> Value {
    let mut params = json!({ "path": library, "out": out });
    params.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    execute(&mut session(), "file.makeSmartMaterials", &params).unwrap()
}

/// The layers of a smart material file loaded into a new project, by name, with whether each is shown
fn loaded_layers(file: &Path) -> (Session, BTreeMap<String, bool>) {
    let mut session = session();
    let folder = execute(&mut session, "material.load", &json!({ "path": file })).unwrap()["layer"].as_u64().unwrap();
    let folder = session.doc.project.layer(texturecraft_engine::core::LayerId(folder)).unwrap().clone();
    let LayerKind::Group { children, .. } = &folder.kind else { panic!("the material is a folder") };

    let mut layers = BTreeMap::from([(folder.name.clone(), folder.visible)]);
    for child in children {
        let child = session.doc.project.layer(*child).unwrap();
        layers.insert(child.name.clone(), child.visible);
    }
    (session, layers)
}

fn textures_fill(session: &Session) -> Fill {
    let layer = session.doc.project.layers.values().find(|layer| layer.name == "Textures").unwrap();
    match &layer.kind {
        LayerKind::Fill(fill) => fill.clone(),
        other => panic!("not a fill: {other:?}"),
    }
}

#[test]
fn each_texture_set_becomes_a_material_named_after_it_with_wear_for_its_kind() {
    let root = tempfile::tempdir().unwrap();
    let (library, out) = (root.path().join("library"), root.path().join("out"));
    for size in ["1k", "2k"] {
        write_maps(&library.join(format!("wood/oak_planks_01/{size}/oak_planks_01_{size}")), "oak_planks_01", size, &MAPS, [120, 80, 40]);
    }
    write_maps(&library.join("stone_walls/wall_01/1k"), "wall_01", "1k", &MAPS, [90, 90, 90]);
    write_maps(&library.join("wall_plaster/wall_01/1k"), "wall_01", "1k", &MAPS, [200, 190, 180]);

    let reply = make(&library, &out, json!({}));

    assert_eq!(reply["made"], json!(["Oak Planks 01", "Wall 01 (Stone Walls)", "Wall 01 (Wall Plaster)"]), "{reply}");
    assert_eq!(reply["failed"], json!([]));

    let (session, layers) = loaded_layers(&out.join("Oak Planks 01.tcmat"));
    let expected =
        [("Oak Planks 01", true), ("Textures", true), ("Dirt", true), ("Worn edges", true), ("Water stains", false), ("Soot", false), ("Dust", false)];
    assert_eq!(layers, expected.map(|(name, shown)| (name.to_owned(), shown)).into());

    let fill = textures_fill(&session);
    let Some(Source::Image { name, normal_format, .. }) = fill.sources.get(&Channel::Normal) else { panic!("no normal map: {:?}", fill.sources) };
    assert!(name.starts_with("Oak_Planks_01_"), "image names are the material's own, so materials in one project keep their images: {name}");
    assert_eq!(*normal_format, NormalFormat::OpenGl);
}

#[test]
fn a_folder_names_its_material_when_the_files_are_called_something_else() {
    let root = tempfile::tempdir().unwrap();
    let library = root.path();
    let maps = ["basecolor", "roughness", "normal_gl"];
    let write = |folder: &str, stem: &str, size: &str| write_maps(&library.join(folder), stem, size, &maps, [90, 80, 70]);
    write("bark/bark_04/1K/bark_04_1k", "bark_04", "1k");
    write("bark/bark_04/2K/bark_04_2k", "bark_06", "2k");
    write("bark/bark_06/2K/bark_06_2k", "bark_06", "2k");
    for size in ["1k", "2k"] {
        write(&format!("grass/moss_ground_01/{size}/moss_ground_01_{size}"), "moss_groud_01", size);
        write(&format!("planks/wood_planks_19/{size}/wood_planks_19_{size}"), &format!("{size}wood_planks_19"), size);
        write(&format!("bricks/stones_bricks_wall_01/{size}/stones_bricks_wall_01_{size}"), "stone_bricks_wall_01", size);
    }

    let expected = ["Bark 04", "Bark 06", "Moss Ground 01", "Stones Bricks Wall 01", "Wood Planks 19"].map(|name| (name.to_owned(), 2048));
    assert_eq!(sizes(&scan(library)), expected.into());
}

#[test]
fn a_folder_of_many_materials_keeps_their_file_names() {
    let library = tempfile::tempdir().unwrap();
    for (folder, stem) in [("wood_2k", "wood_oak"), ("wood_2k", "wood_pine"), ("textures_2k", "slate")] {
        write_maps(&library.path().join(folder), stem, "2k", &["basecolor", "roughness"], [90, 80, 70]);
    }

    assert_eq!(sizes(&scan(library.path())).into_keys().collect::<Vec<_>>(), ["Slate", "Wood Oak", "Wood Pine"]);
}

#[test]
fn the_most_complete_size_up_to_the_limit_is_used() {
    let library = tempfile::tempdir().unwrap();
    let write = |name: &str, size: &str, maps: &[&str]| write_maps(&library.path().join(name).join(size), name, size, maps, [90, 80, 70]);
    write("partial", "1k", &MAPS);
    write("partial", "2k", &["basecolor"]);
    write("large", "2k", &MAPS);
    write("large", "4k", &MAPS);
    write("only_large", "4k", &MAPS);

    assert_eq!(sizes(&scan(library.path())), [("Large", 2048), ("Only Large", 4096), ("Partial", 1024)].map(|(name, size)| (name.to_owned(), size)).into());
}

#[test]
fn a_damaged_or_incomplete_set_is_named_and_the_rest_are_made() {
    let root = tempfile::tempdir().unwrap();
    let (library, out) = (root.path().join("library"), root.path().join("out"));
    write_maps(&library.join("wood_01"), "wood_01", "1k", &MAPS, [120, 80, 40]);
    write_maps(&library.join("rock_01"), "rock_01", "1k", &["roughness"], [90, 90, 90]);
    write_maps(&library.join("rock_02"), "rock_02", "1k", &MAPS, [90, 90, 90]);
    std::fs::write(library.join("rock_02/rock_02_roughness_1k.png"), b"half a download").unwrap();

    let reply = make(&library, &out, json!({}));

    assert_eq!(reply["made"], json!(["Wood 01"]), "{reply}");
    assert_eq!(reply["skipped"][0]["name"], "Rock 01");
    assert_eq!(reply["failed"][0]["name"], "Rock 02");
    assert!(reply["failed"][0]["reason"].as_str().unwrap().contains("rock_02_roughness_1k.png"), "the reason names the file: {reply}");
    let files: Vec<PathBuf> = std::fs::read_dir(&out).unwrap().map(|entry| entry.unwrap().path()).collect();
    assert_eq!(files, [out.join("Wood 01.tcmat")], "no partial file is left");
}

#[test]
fn a_material_already_in_the_folder_is_kept_unless_asked_to_replace_it() {
    let root = tempfile::tempdir().unwrap();
    let (library, out) = (root.path().join("library"), root.path().join("out"));
    write_maps(&library.join("wood_01"), "wood_01", "1k", &MAPS, [120, 80, 40]);
    std::fs::create_dir_all(&out).unwrap();
    let file = out.join("Wood 01.tcmat");
    std::fs::write(&file, b"the user's own").unwrap();

    let kept = make(&library, &out, json!({}));
    assert_eq!((&kept["made"], &kept["kept"]), (&json!([]), &json!(["Wood 01"])));
    assert_eq!(std::fs::read(&file).unwrap(), b"the user's own");

    let replaced = make(&library, &out, json!({ "replace": true }));
    assert_eq!(replaced["made"], json!(["Wood 01"]));
    assert_ne!(std::fs::read(&file).unwrap(), b"the user's own");
}
