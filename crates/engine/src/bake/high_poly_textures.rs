//! Base color textures picked for high poly materials: an image resource takes the place of a
//! material's own texture (or gives one to a material that has none) for the Color Map and
//! Opacity bakes. The picks are saved in the project and applied again when it opens.

use std::sync::Arc;

use serde_json::Value;
use texturecraft_compose::ImageRes;
use texturecraft_core::{fingerprint, fingerprint_words};
use texturecraft_geom::BaseColor;
use texturecraft_geom::glam::Vec4;
use texturecraft_texel::linear_to_srgb;

use super::meshes_json;
use crate::commands::{CommandSpec, always, bad, strp, u64p};
use crate::{Result, Session, cmd};

const COMMAND: &str = "bake.highPoly.texture";

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "bake.highPoly.texture",
        "Set high poly material texture",
        [],
        None,
        "{mesh?: high poly name or index (default: the only one), material: material name (bake.highPoly.list), image?: image resource name; omitted or null goes back to the file's own texture} → the high poly list — the image is the material's base color texture in the Color Map and Opacity bakes",
        always,
        set_texture
    )]
}

impl Session {
    /// Give every high poly material its picked texture (the file's own where none is picked or its image is gone), and
    /// fold the picks into what bakes from the file record; returns what could not be applied
    pub(crate) fn apply_high_poly_textures(&mut self) -> Vec<String> {
        let Session { doc, images, .. } = self;
        let mut problems = Vec::new();

        for mesh in &mut doc.bake_meshes.high {
            let picks = doc.project.high_poly_textures.get(&mesh.name);
            let mut sources = vec![mesh.file_fingerprint];
            mesh.base_color = mesh
                .mesh
                .materials
                .iter()
                .enumerate()
                .map(|(index, material)| {
                    let own = mesh.file_base_color.get(index).cloned().flatten();
                    let Some(name) = picks.and_then(|picks| picks.get(material)) else { return own };
                    let (Some(image), Some(bytes)) = (images.get(name), doc.resources.get(name)) else {
                        problems.push(format!("{}: the texture picked for {material}, {name}, is no longer in the project", mesh.name));
                        return own;
                    };

                    sources.extend([fingerprint(material.as_bytes()), fingerprint(bytes)]);
                    let factor = own.as_ref().map_or(Vec4::ONE, |color| color.factor);
                    Some(Arc::new(base_color_of(image, factor)))
                })
                .collect();
            mesh.fingerprint = if sources.len() == 1 { mesh.file_fingerprint } else { fingerprint_words(sources) };
        }

        doc.bake_meshes.rebuild();
        problems
    }
}

/// `image` as a material's base color texture (sRGB RGBA8, as the file's textures are kept), tinted by `factor`
fn base_color_of(image: &ImageRes, factor: Vec4) -> BaseColor {
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    let encoded = |value: f32| if image.srgb { value } else { linear_to_srgb(value) };
    let texels = image.rgba.iter().map(|[red, green, blue, alpha]| [byte(encoded(*red)), byte(encoded(*green)), byte(encoded(*blue)), byte(*alpha)]).collect();
    BaseColor { factor, width: image.width, height: image.height, texels }
}

fn set_texture(session: &mut Session, params: &Value) -> Result<Value> {
    let high = &session.doc.bake_meshes.high;
    let index = match (u64p(params, "mesh"), strp(params, "mesh")) {
        (Some(index), _) => usize::try_from(index).ok().filter(|index| *index < high.len()).ok_or_else(|| bad(COMMAND, format!("no high poly {index}")))?,
        (None, Some(name)) => high.iter().position(|mesh| mesh.name == name).ok_or_else(|| bad(COMMAND, format!("no high poly `{name}`")))?,
        (None, None) if high.len() == 1 => 0,
        (None, None) if high.is_empty() => return Err(bad(COMMAND, "add a high poly first")),
        (None, None) => return Err(bad(COMMAND, "`mesh` is required with more than one high poly")),
    };
    let mesh = &high[index];
    let material = strp(params, "material").ok_or_else(|| bad(COMMAND, "`material` is required"))?.to_string();
    if !mesh.mesh.materials.contains(&material) {
        return Err(bad(COMMAND, format!("{} has no material `{material}` (it has {})", mesh.name, mesh.mesh.materials.join(", "))));
    }
    let image = strp(params, "image").map(str::to_string);
    if let Some(image) = &image
        && !session.images.contains_key(image)
    {
        return Err(bad(COMMAND, format!("no image resource `{image}`")));
    }

    let mesh_name = mesh.name.clone();
    let label = if image.is_some() { "Set high poly texture" } else { "Clear high poly texture" };
    session.edit(label, |session| {
        let picks = &mut session.doc.project.high_poly_textures;
        match image {
            Some(image) => {
                picks.entry(mesh_name.clone()).or_default().insert(material, image);
            }
            None => {
                if let Some(mesh_picks) = picks.get_mut(&mesh_name) {
                    mesh_picks.remove(&material);
                    if mesh_picks.is_empty() {
                        picks.remove(&mesh_name);
                    }
                }
            }
        }

        let problems = session.apply_high_poly_textures();
        session.log.warnings("Baker", problems);
        Ok(())
    })?;

    Ok(meshes_json(session))
}
