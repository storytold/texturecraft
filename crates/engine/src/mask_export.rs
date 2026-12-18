//! Mask export: a layer's evaluated mask as a grayscale bitmap at the texture set's resolution
//! (`mask.export`, and the layer menu's "Copy mask to clipboard").
//!
//! The bitmap has the orientation of the exported texture maps (row 0 is the top of the UV
//! square) and is black where the mesh does not cover the texture. A classic texture set gives one
//! bitmap; a UV-tiled set gives one per tile (what the texture export does) or, for the clipboard,
//! one of the whole tile atlas.

#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

use serde_json::Value;
#[cfg(not(target_arch = "wasm32"))]
use serde_json::json;
use texturecraft_core::LayerId;
#[cfg(not(target_arch = "wasm32"))]
use texturecraft_formats::export::{FileFormat, StagedExport, encode_mask};

use crate::commands::{CommandSpec, bad, has_layer};
#[cfg(not(target_arch = "wasm32"))]
use crate::commands::{layer_param, strp};
pub use crate::mask_bitmap::MaskBitmap;
use crate::{EngineError, Result, Session, cmd};

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "mask.export",
        "Export mask to file...",
        [],
        None,
        "{layer?, path, format?: png|jpeg|targa|tiff|bmp|webp|exr|hdr|jng|pgm|psd} → {files}. Writes the evaluated grayscale mask at the texture set's resolution, black outside the mesh and oriented like the exported textures. The path suffix can select the format, defaulting to 16-bit PNG. A UV-tiled set writes one file per tile with the tile number before the extension. A layer without an enabled mask is an error",
        has_layer,
        export
    )]
}

impl Session {
    /// Layer `id`'s evaluated mask: one bitmap per UV tile (`per_tile`) or one of the whole
    /// texture set. A tile smaller than its atlas block gives its own size. Errors without an
    /// enabled mask.
    pub fn mask_bitmaps(&mut self, id: LayerId, per_tile: bool) -> Result<Vec<MaskBitmap>> {
        self.with_mask_bitmaps(id, per_tile, |bitmaps| bitmaps.collect())
    }

    /// Evaluate the atlas once and crop each tile as the caller consumes it.
    fn with_mask_bitmaps<T>(
        &mut self,
        id: LayerId,
        per_tile: bool,
        consume: impl FnOnce(&mut dyn Iterator<Item = Result<MaskBitmap>>) -> Result<T>,
    ) -> Result<T> {
        let (ts, _, _) = self.doc.project.locate(id).ok_or_else(|| EngineError::Other(format!("no layer {}", id.0)))?;
        self.update();
        let atlas = self
            .with_inputs(ts, |inputs| texturecraft_compose::mask_texels(inputs, id).map(|values| (inputs.gbuf.width, inputs.gbuf.height, values)))
            .ok_or_else(|| EngineError::Other("the layer has no enabled mask".into()))?;
        let (width, height, values) = atlas;
        let set = self.doc.project.texture_set(ts).map_err(|e| EngineError::Other(e.to_string()))?;
        let Some(grid) = set.tile_grid().filter(|_| per_tile) else {
            return consume(&mut std::iter::once(Ok(MaskBitmap { tile: None, width, height, values })));
        };
        let (block_width, block_height) = set.block_size();
        let mut bitmaps = set.uv_tiles.iter().map(|&tile| {
            let (block_x, block_y) = grid.block(tile).ok_or_else(|| EngineError::Other(format!("UV tile {tile} is not in the set's grid")))?;

            // A tile smaller than its block fills the block's top-left corner
            let scale = set.tile_scale(tile);
            let tile_width = ((block_width as f32 * scale).round() as u32).clamp(1, block_width);
            let tile_height = ((block_height as f32 * scale).round() as u32).clamp(1, block_height);
            let mut tile_values = Vec::with_capacity(tile_width as usize * tile_height as usize);
            for row in 0..tile_height {
                let start = ((block_y * block_height + row) as usize) * width as usize + (block_x * block_width) as usize;
                tile_values.extend_from_slice(values.get(start..start + tile_width as usize).unwrap_or(&[]));
            }
            Ok(MaskBitmap { tile: Some(tile), width: tile_width, height: tile_height, values: tile_values })
        });
        consume(&mut bitmaps)
    }
}

/// The writer, stem and suffix for `path`. An unknown suffix is part of the stem.
#[cfg(not(target_arch = "wasm32"))]
fn target_format(path: &Path, requested: Option<FileFormat>) -> Result<(FileFormat, &str, &str)> {
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("mask");
    if let Some(extension) = path.extension().and_then(|extension| extension.to_str())
        && let Some(format) = FileFormat::from_extension(extension)
    {
        if requested.is_some_and(|requested| requested != format) {
            return Err(bad("mask.export", format!("the file name's .{extension} suffix does not match the selected format")));
        }

        let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or(name);
        let extension = if requested.is_none() && format == FileFormat::Png { format.extension() } else { extension };
        return Ok((format, stem, extension));
    }

    let format = requested.unwrap_or(FileFormat::Png);
    Ok((format, name, format.extension()))
}

/// Resolve the default file name before choosing its staging directory.
#[cfg(not(target_arch = "wasm32"))]
fn export_destination(path: &Path, stem: &str, extension: &str) -> (PathBuf, PathBuf) {
    let file = path.with_file_name(format!("{stem}.{extension}"));
    let directory = file.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or_else(|| Path::new(".")).to_path_buf();
    (directory, file)
}

#[cfg(not(target_arch = "wasm32"))]
fn export(s: &mut Session, p: &Value) -> Result<Value> {
    let path = Path::new(strp(p, "path").filter(|path| !path.trim().is_empty()).ok_or_else(|| bad("mask.export", "`path` is required"))?);
    let requested = p
        .get("format")
        .filter(|value| !value.is_null())
        .map(|value| value.as_str().and_then(FileFormat::from_extension).ok_or_else(|| bad("mask.export", format!("unsupported mask format {value}"))))
        .transpose()?;
    let (format, stem, extension) = target_format(path, requested)?;
    let (directory, output) = export_destination(path, stem, extension);
    let id = layer_param(s, "mask.export", p)?;
    let (staged, files) = s.with_mask_bitmaps(id, true, |bitmaps| {
        let mut staged = StagedExport::existing(&directory).map_err(|error| bad("mask.export", format!("cannot open {}: {error}", directory.display())))?;
        let mut files = Vec::with_capacity(bitmaps.size_hint().0);
        for bitmap in bitmaps {
            let bitmap = bitmap?;
            let name = match bitmap.tile {
                Some(tile) => format!("{stem}.{tile}.{extension}"),
                None => format!("{stem}.{extension}"),
            };
            let file = output.with_file_name(&name);
            let bytes = encode_mask((bitmap.width, bitmap.height), bitmap.values, format)
                .map_err(|error| bad("mask.export", format!("cannot encode {}: {error}", file.display())))?;
            staged.stage_file(&name, &bytes).map_err(|error| bad("mask.export", format!("cannot write {}: {error}", file.display())))?;
            files.push(file.display().to_string());
        }
        Ok((staged, files))
    })?;
    staged.publish_individually().map_err(|error| bad("mask.export", format!("cannot publish the mask files: {error}")))?;
    s.log.info("MapExporter", format!("Exported the mask to {}", files.join(", ")));
    Ok(json!({ "files": files }))
}

#[cfg(target_arch = "wasm32")]
fn export(_: &mut Session, _: &Value) -> Result<Value> {
    Err(bad("mask.export", "writing files is not available in the browser"))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::{FileFormat, Path, export_destination, target_format};

    #[test]
    fn file_suffix_selects_the_writer_and_leaves_other_dots_in_the_stem() {
        assert_eq!(target_format(Path::new("mask.PNG"), None).unwrap(), (FileFormat::Png, "mask", "png"));
        assert_eq!(target_format(Path::new("skin.v2"), None).unwrap(), (FileFormat::Png, "skin.v2", "png"));
        assert_eq!(target_format(Path::new("mask.JPEG"), None).unwrap(), (FileFormat::Jpeg, "mask", "JPEG"));
        assert_eq!(target_format(Path::new("mask"), Some(FileFormat::Tiff)).unwrap(), (FileFormat::Tiff, "mask", "tif"));
        assert!(target_format(Path::new("mask.tif"), Some(FileFormat::Jpeg)).is_err());
    }

    #[test]
    fn a_destination_without_a_file_name_uses_the_same_directory_for_staging_and_output() {
        let root = Path::new(std::path::MAIN_SEPARATOR_STR);
        for directory in [root, Path::new(".."), Path::new("nested/..")] {
            let (format, stem, extension) = target_format(directory, None).unwrap();
            let (staging, output) = export_destination(directory, stem, extension);

            assert_eq!(format, FileFormat::Png);
            assert_eq!(staging, directory);
            assert_eq!(output, directory.join("mask.png"));
            assert_eq!(output.with_file_name("mask.1002.png"), staging.join("mask.1002.png"));
        }
    }
}
