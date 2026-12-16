//! Adapt TextureCraft's mesh and baked maps to the portable Craft mesh writers.

use std::collections::HashMap;

use craft_mesh::{Corner, Image, Material, NONE, Part, Scene, TextureRef};
use texturecraft_geom::Mesh;

use super::{GlbTextures, NamedFiles, export_faces, face_corners, glb_export_options, gltf_materials, gltf_writer_options, name_hash, parts, png_has_alpha};
use crate::presets::{GLTF_BASE_COLOR, GLTF_EMISSIVE, GLTF_NORMAL};
use crate::{ExportOptions, FormatError, Result, export::sanitize_file_stem};

/// Static mesh exchange encodings with Craft writers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExchangeFormat {
    Fbx,
    Collada,
    Ply,
    Gltf,
}

impl ExchangeFormat {
    pub fn from_ext(extension: &str) -> Option<Self> {
        match extension {
            "fbx" => Some(Self::Fbx),
            "dae" => Some(Self::Collada),
            "ply" => Some(Self::Ply),
            "gltf" => Some(Self::Gltf),
            _ => None,
        }
    }
}

/// Ask the compositor for only the material maps consumed by `format`.
pub fn mesh_exchange_texture_options(format: ExchangeFormat) -> ExportOptions {
    let mut options = glb_export_options();
    options.preset.maps.retain(|map| match format {
        ExchangeFormat::Gltf => true,
        ExchangeFormat::Fbx => matches!(map.file.as_str(), GLTF_BASE_COLOR | GLTF_NORMAL | GLTF_EMISSIVE),
        ExchangeFormat::Collada | ExchangeFormat::Ply => map.file == GLTF_BASE_COLOR,
    });
    options
}

/// Encode a static mesh and its format-supported material maps. Return external files for the
/// caller to write beside the document in the same export transaction.
pub fn exchange_bytes(
    mesh: &Mesh,
    name: &str,
    stem: &str,
    format: ExchangeFormat,
    textures: Vec<GlbTextures>,
    preserve_polygons: bool,
) -> Result<(Vec<u8>, NamedFiles)> {
    let clean = sanitize_file_stem(stem);
    let stem = if clean == stem { clean } else { format!("{clean}_{:08x}", name_hash(stem)) };
    let limits = craft_mesh::Limits::default();
    let pack_error = |error: craft_mesh::Error| FormatError::Invalid(error.to_string());
    if format == ExchangeFormat::Gltf {
        let (materials, images) = gltf_materials(mesh, &textures);
        let scene = scene_by_part(mesh, name, materials, images, false)?;
        let output =
            craft_mesh::gltf::write_gltf_with_options(&scene, &limits, &stem, &mut craft_mesh::no_external, &gltf_writer_options()).map_err(pack_error)?;
        return Ok((output.json, output.sidecars.into_iter().map(|file| (file.name, file.bytes)).collect()));
    }

    let mut materials: Vec<_> = mesh.materials.iter().map(|name| Material::plain(name.clone(), [1.0; 4])).collect();
    let format_name = match format {
        ExchangeFormat::Fbx => "fbx",
        ExchangeFormat::Collada => "dae",
        ExchangeFormat::Ply => "ply",
        ExchangeFormat::Gltf => "gltf",
    };
    let mut images = Vec::new();
    let mut files = Vec::new();
    let mut ply_texture = None;
    for (index, maps) in textures.into_iter().enumerate() {
        let mut map = |slot: &str, bytes: Option<Vec<u8>>| {
            let bytes = bytes?;
            let file = format!("{stem}_{format_name}_{index}_{slot}.png");
            files.push((file.clone(), bytes));
            let image = images.len();
            images.push(Image { name: file.clone(), uri: Some(file), mime_type: Some("image/png".into()), data: None });
            Some(TextureRef { image, ..TextureRef::default() })
        };
        if format == ExchangeFormat::Ply {
            if mesh.materials.len() == 1
                && let Some(base) = map(GLTF_BASE_COLOR, maps.base_color)
            {
                ply_texture = images.get(base.image).and_then(|image| image.uri.clone());
            }
        } else if let Some(material) = materials.get_mut(index) {
            if format == ExchangeFormat::Collada && maps.base_color.as_deref().is_some_and(png_has_alpha) {
                material.alpha_mode = craft_mesh::AlphaMode::Blend;
            }
            material.base_color_texture = map(GLTF_BASE_COLOR, maps.base_color);
            if format == ExchangeFormat::Fbx {
                material.normal_texture = map(GLTF_NORMAL, maps.normal);
                material.emissive_texture = map(GLTF_EMISSIVE, maps.emissive);
                if material.emissive_texture.is_some() {
                    material.emissive = [1.0; 3];
                }
            }
        }
    }

    let scene = scene_by_part(mesh, name, materials, images, preserve_polygons)?;
    let bytes = match format {
        ExchangeFormat::Fbx => craft_mesh::fbx::write_binary(&scene, &limits),
        ExchangeFormat::Collada => craft_mesh::dae::write(&scene, &limits),
        ExchangeFormat::Ply => craft_mesh::ply::write_binary(&scene, ply_texture.as_deref(), &limits),
        ExchangeFormat::Gltf => return Err(FormatError::Invalid("separate glTF must export its sidecar files".into())),
    }
    .map_err(pack_error)?;
    Ok((bytes, files))
}

/// TextureCraft preserves part boundaries in submesh ranges. Use a node per range so writers and
/// readers that store the part name on the node can preserve it, even when two parts share a material.
fn scene_by_part(mesh: &Mesh, name: &str, materials: Vec<Material>, images: Vec<Image>, preserve_polygons: bool) -> Result<Scene> {
    let count = mesh.vertex_count();
    let (has_normals, has_uvs, has_colors) = (mesh.normals.len() == count, mesh.uvs.len() == count, mesh.colors.len() == count);
    let mut meshes = Vec::new();
    for source in parts(mesh, name) {
        let part_name = if source.name.trim().is_empty() { name.to_string() } else { source.name.clone() };
        let mut geometry = craft_mesh::Mesh { name: part_name.clone(), ..craft_mesh::Mesh::default() };
        let mut part = Part { name: part_name, material: (source.material < materials.len()).then_some(source.material), ..Part::default() };
        let mut ids = HashMap::new();
        let mut uvs = Vec::new();
        for face in export_faces(mesh, &source, preserve_polygons) {
            if preserve_polygons {
                part.face_sizes.push(u32::try_from(face.len() + 2).map_err(|_| FormatError::TooLarge("face corner count".into()))?);
            }
            for old in face_corners(face) {
                let id = match ids.entry(old) {
                    std::collections::hash_map::Entry::Occupied(entry) => *entry.get(),
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        let index = old as usize;
                        let position = mesh.positions.get(index).ok_or_else(|| FormatError::Invalid("corner index is out of range".into()))?;
                        let next = u32::try_from(geometry.positions.len()).map_err(|_| FormatError::TooLarge("vertex count".into()))?;
                        geometry.positions.push(position.to_array().map(f64::from));
                        if has_normals {
                            geometry.normals.push(mesh.normals[index].to_array().map(f64::from));
                        }
                        if has_uvs {
                            uvs.push(mesh.uvs[index].to_array());
                        }
                        if has_colors {
                            geometry.colors.push(mesh.colors[index].to_array());
                        }
                        *entry.insert(next)
                    }
                };
                part.corners.push(Corner { position: id, normal: if has_normals { id } else { NONE }, uv: if has_uvs { id } else { NONE } });
            }
        }
        if !part.corners.is_empty() {
            if has_uvs {
                geometry.uv_sets.push(uvs);
            }
            geometry.parts.push(part);
            meshes.push(geometry);
        }
    }
    if meshes.is_empty() {
        return Err(FormatError::Invalid("the mesh is empty".into()));
    }

    let mut scene = Scene::from_meshes(meshes, materials);
    scene.images = images;
    Ok(scene)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collada_writes_transparency_for_a_base_color_map_with_alpha() {
        let mesh = texturecraft_geom::primitives::plane(1.0, 1);
        for (pixels, color_type, uses_alpha) in
            [(b"\xff\x40\x00".as_slice(), image::ColorType::Rgb8, false), (b"\xff\x40\x00\x80".as_slice(), image::ColorType::Rgba8, true)]
        {
            let mut png = Vec::new();
            image::write_buffer_with_format(&mut png, pixels, 1, 1, color_type, image::ImageFormat::Png).unwrap();
            let textures = vec![GlbTextures { base_color: Some(png), ..GlbTextures::default() }];
            let (bytes, files) = exchange_bytes(&mesh, "Plane", "plane", ExchangeFormat::Collada, textures, false).unwrap();
            let dae = std::str::from_utf8(&bytes).unwrap();
            assert_eq!(files.len(), 1);
            assert!(dae.contains(&files[0].0));
            assert_eq!(dae.contains("<transparent"), uses_alpha, "{dae}");
        }
    }
}
