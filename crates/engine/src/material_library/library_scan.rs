use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use texturecraft_core::NormalFormat;
use texturecraft_formats::pbr_maps::{self, Detected, MapKind};

use super::found_material::MapFile;
use super::{FoundMaterial, MaterialKind};

/// Folders below the picked one are searched this deep
const MAX_DEPTH: usize = 16;
/// A folder with more files is no texture library
const MAX_FILES: usize = 200_000;
/// Shorter words are numbers and letters that unrelated names share
const MIN_SHARED_WORD_CHARS: usize = 3;

/// What a library holds
#[derive(Clone, Debug, Default)]
pub struct LibraryScan {
    /// By name
    pub materials: Vec<FoundMaterial>,
    /// Texture sets and folders that can't be used, and why
    pub skipped: Vec<(String, String)>,
}

impl LibraryScan {
    /// The size of every used image file, about the size of the smart material files
    pub fn bytes(&self) -> u64 {
        self.materials.iter().map(FoundMaterial::bytes).sum()
    }
}

/// A map image of the library
struct Image {
    file: MapFile,
    detected: Detected,
    /// The words of its name that name the material
    words: Vec<String>,
    /// The size its name or its folders give, 0 for none
    size: u32,
}

/// The images of one place, by the folders' words without sizes: `oak_01/1K/oak_01_1k` and `oak_01/2K/oak_01_2k` are one place
type Places = BTreeMap<Vec<Vec<String>>, Vec<Image>>;

/// Images and folders found so far
#[derive(Default)]
struct Walk {
    places: Places,
    files: usize,
    skipped: Vec<(String, String)>,
}

/// The materials in the folders below `root`, with maps of at most `max_size` pixels where a material has such
pub fn scan(root: &Path, max_size: u32) -> Result<LibraryScan, String> {
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    if !root.is_dir() {
        return Err("it is not a folder".into());
    }

    let mut walk = Walk::default();
    let entries = std::fs::read_dir(&root).map_err(|error| error.to_string())?;
    walk_folder(entries, &[], 0, 0, &mut walk)?;

    let root_words = root.file_name().map(|name| pbr_maps::folder_words(&name.to_string_lossy()).0).unwrap_or_default();
    let mut skipped = walk.skipped;
    let mut found = Vec::new();
    for (place, images) in walk.places {
        for (words, images) in split_materials(&place, &root_words, images) {
            let name = title(&words);
            match pick_maps(images, max_size) {
                Some((size, maps, normal_format)) => {
                    let kind = MaterialKind::of(&words, &place);
                    found.push((place.clone(), FoundMaterial { name, kind, size, maps, normal_format }));
                }
                None => skipped.push((name, "no base color map was found".to_owned())),
            }
        }
    }

    let mut materials = unique_names(found);
    materials.sort_by_cached_key(|material| material.name.to_lowercase());
    Ok(LibraryScan { materials, skipped })
}

/// Collects the images in a folder and below it. `place` is the folder's words from the library down, `size` the size named on the way.
fn walk_folder(entries: std::fs::ReadDir, place: &[Vec<String>], size: u32, depth: usize, walk: &mut Walk) -> Result<(), String> {
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();

        // Links and special files must not become materials
        let Ok(metadata) = std::fs::symlink_metadata(&path) else { continue };
        if metadata.is_dir() {
            if name.starts_with('.') || name == "__MACOSX" {
                continue;
            }
            if depth >= MAX_DEPTH {
                walk.skipped.push((path.display().to_string(), format!("folders more than {MAX_DEPTH} levels deep are not searched")));
                continue;
            }

            let (words, folder_size) = pbr_maps::folder_words(&name);
            let mut inner = place.to_vec();
            if !words.is_empty() && inner.last() != Some(&words) {
                inner.push(words);
            }
            match std::fs::read_dir(&path) {
                Ok(entries) => walk_folder(entries, &inner, if folder_size > 0 { folder_size } else { size }, depth + 1, walk)?,
                Err(error) => walk.skipped.push((path.display().to_string(), format!("this folder can't be read: {error}"))),
            }
            continue;
        }

        walk.files += 1;
        if walk.files > MAX_FILES {
            return Err(format!("it holds more than {MAX_FILES} files"));
        }

        if metadata.is_file()
            && let Ok(detected) = pbr_maps::classify(&name)
            && detected.kind != MapKind::Unused
            && let Some(words) = pbr_maps::material_words(&name)
        {
            let size = if detected.resolution > 0 { detected.resolution } else { size };
            walk.places.entry(place.to_vec()).or_default().push(Image { file: MapFile { path, bytes: metadata.len() }, detected, words, size });
        }
    }
    Ok(())
}

/// Whether two names share a word that tells something
fn related(a: &[String], b: &[String]) -> bool {
    a.iter().any(|word| word.chars().count() >= MIN_SHARED_WORD_CHARS && word.chars().all(char::is_alphabetic) && b.contains(word))
}

/// The materials of one place: a folder of many, by their file names, or one, whose files may be misnamed
fn split_materials(place: &[Vec<String>], root_words: &[String], images: Vec<Image>) -> Vec<(Vec<String>, Vec<Image>)> {
    let mut base_names: BTreeMap<u32, BTreeSet<&Vec<String>>> = BTreeMap::new();
    for image in images.iter().filter(|image| image.detected.kind == MapKind::BaseColor) {
        base_names.entry(image.size).or_default().insert(&image.words);
    }
    let folder = place.last().map_or(root_words, Vec::as_slice);

    let own = match base_names.values().next_back() {
        Some(names) if base_names.values().all(|names| names.len() == 1) => names.first().map(|words| (*words).clone()),
        _ => None,
    };
    let Some(own) = own else {
        let mut by_name: BTreeMap<Vec<String>, Vec<Image>> = BTreeMap::new();
        for image in images {
            by_name.entry(image.words.clone()).or_default().push(image);
        }
        return by_name.into_iter().map(|(words, images)| (if words.is_empty() { folder.to_vec() } else { words }, images)).collect();
    };

    // The base color's own maps come first, then those of a related name (a slip in one file's name)
    let mut images: Vec<Image> =
        images.into_iter().filter(|image| image.words == own || related(&image.words, &own) || related(&image.words, folder)).collect();
    images.sort_by_key(|image| image.words != own);

    // The folder's name counts where the files are called something else, unless the files say more
    let adds_to_folder = folder.iter().all(|word| own.contains(word));
    let words = if own.is_empty() || related(&own, folder) && !adds_to_folder { folder.to_vec() } else { own };
    vec![(words, images)]
}

type Picked = (u32, BTreeMap<MapKind, MapFile>, NormalFormat);

/// One image for each map at the best size: with a base color, then the most maps (a library may still be downloading), then the
/// largest up to `max_size`; a material with only larger ones uses its smallest. None without a base color.
fn pick_maps(images: Vec<Image>, max_size: u32) -> Option<Picked> {
    let sizes: BTreeSet<u32> = images.iter().map(|image| image.size).collect();
    let usable: Vec<u32> = sizes.iter().copied().filter(|size| *size <= max_size).collect();
    let usable =
        if usable.iter().any(|size| *size > 0) || sizes.len() == 1 { usable } else { sizes.iter().copied().filter(|size| *size > 0).take(1).collect() };
    let usable = if usable.is_empty() { sizes.into_iter().take(1).collect() } else { usable };

    // An image without a size goes with every size
    let maps_at = |size: u32| {
        let mut maps: BTreeMap<MapKind, &Image> = BTreeMap::new();
        for image in images.iter().filter(|image| image.size == size).chain(images.iter().filter(|image| image.size == 0 && size != 0)) {
            maps.entry(image.detected.kind)
                .and_modify(|kept| {
                    // OpenGL is read as it is, so it wins over DirectX, then the larger file of the same name
                    let rank = |image: &Image| (image.detected.normal == Some(NormalFormat::OpenGl), image.detected.normal.is_none(), image.file.bytes);
                    if kept.words == image.words && kept.size == image.size && rank(image) > rank(kept) {
                        *kept = image;
                    }
                })
                .or_insert(image);
        }
        maps
    };
    let (size, mut maps) = usable
        .into_iter()
        .map(|size| (size, maps_at(size)))
        .filter(|(_, maps)| maps.contains_key(&MapKind::BaseColor))
        .max_by_key(|(size, maps)| (maps.len(), *size))?;

    // The importer would not use these
    if maps.contains_key(&MapKind::Roughness) {
        maps.remove(&MapKind::Glossiness);
    }
    let normal_format = maps.get(&MapKind::Normal).and_then(|image| image.detected.normal).unwrap_or(NormalFormat::OpenGl);
    Some((size, maps.into_iter().map(|(map, image)| (map, image.file.clone())).collect(), normal_format))
}

/// `oak planks 01` → `Oak Planks 01`
fn title(words: &[String]) -> String {
    let capital = |word: &String| {
        let mut chars = word.chars();
        chars.next().map(|first| first.to_uppercase().chain(chars).collect::<String>()).unwrap_or_default()
    };
    words.iter().map(capital).collect::<Vec<_>>().join(" ")
}

/// Gives materials of one name their folder's name too, then all their folders'
fn unique_names(mut found: Vec<(Vec<Vec<String>>, FoundMaterial)>) -> Vec<FoundMaterial> {
    let file_name = |name: &str| texturecraft_formats::export::file_name_key(&super::file_stem(name));
    let plain: Vec<String> = found.iter().map(|(_, material)| material.name.clone()).collect();
    for all_folders in [false, true] {
        let mut uses: BTreeMap<String, usize> = BTreeMap::new();
        for (_, material) in &found {
            *uses.entry(file_name(&material.name)).or_default() += 1;
        }
        for ((place, material), plain) in found.iter_mut().zip(&plain) {
            if uses.get(&file_name(&material.name)).is_none_or(|uses| *uses < 2) {
                continue;
            }

            let mut folders: Vec<String> = place.iter().map(|words| title(words)).filter(|folder| folder != plain).collect();
            if !all_folders {
                folders.drain(..folders.len().saturating_sub(1));
            }
            if !folders.is_empty() {
                material.name = format!("{plain} ({})", folders.join(", "));
            }
        }
    }

    // What still shares a name differs only in letters a file name can't hold
    let mut taken = BTreeSet::new();
    for (_, material) in &mut found {
        let base = material.name.clone();
        let mut number = 2;
        while !taken.insert(file_name(&material.name)) {
            material.name = format!("{base} {number}");
            number += 1;
        }
    }
    found.into_iter().map(|(_, material)| material).collect()
}
