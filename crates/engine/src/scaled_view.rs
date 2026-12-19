//! Range inspection reads linear stack values before the viewport packs them into bounded textures

use texturecraft_compose::{Inputs, ProjectorDepthCache, eval::composite_linear_tiles, solo_project};
use texturecraft_core::Channel;
use texturecraft_texel::{TILE, linear_to_srgb};

use crate::Session;

impl Session {
    /// An aux image at the viewport's display resolution, separate from the material and export caches
    pub fn scaled_view_rgba(&self, ts: usize, channel: Channel, (width, height): (u32, u32)) -> Option<Vec<u8>> {
        let cache = self.caches.get(ts)?;
        let (w, h) = cache.size;
        let settings = self.doc.project.display.inspection.bounded();
        if !settings.needs_float_view(channel) || width == 0 || height == 0 || width > w || height > h {
            return None;
        }
        let bytes = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(bytes).ok()?;
        let blank = scaled_pixel(channel, &channel.default_value(), settings.divisor);
        for _ in 0..bytes / 4 {
            pixels.extend_from_slice(&blank);
        }
        // Group the display's uncovered samples by source tile. A source may be across
        // a seam, or absent from the downsampled image, so copy from the original tile
        let mut padding = std::collections::BTreeMap::new();
        if cache.dilation.mixed_coverage().is_some() {
            let maps = cache.dilation.maps();
            for y in 0..height {
                let sy = (u64::from(y) * u64::from(h) / u64::from(height)) as u32;
                for x in 0..width {
                    let sx = (u64::from(x) * u64::from(w) / u64::from(width)) as u32;
                    if let Some((px, py)) = maps.source(true, sx, sy)
                        && (px, py) != (sx, sy)
                    {
                        let offset = (py % TILE) * TILE + px % TILE;
                        padding.entry((px / TILE, py / TILE)).or_insert_with(Vec::new).push((offset, y * width + x));
                    }
                }
            }
        }
        let solo = self.solo.and_then(|solo| solo_project(&self.doc.project, solo.layer, solo.ignore_mask));
        self.with_inputs(ts, |inputs| {
            let view = Inputs { project: solo.as_ref().unwrap_or(inputs.project), block_scales: inputs.block_scales.clone(), ..*inputs };
            composite_linear_tiles(
                &view,
                &ProjectorDepthCache::default(),
                &cache.covered_tiles,
                || false,
                |(tx, ty), channels, tiles| {
                    let Some(index) = channels.iter().position(|&c| c == channel) else { return };
                    let Some(data) = tiles.get(index).and_then(Option::as_ref) else { return };
                    let n = channel.components();
                    if let Some(samples) = padding.get(&(tx, ty)) {
                        for &(offset, dest) in samples {
                            let source = offset as usize * n;
                            let dest = dest as usize * 4;
                            if let Some(value) = data.get(source..source + n) {
                                pixels[dest..dest + 4].copy_from_slice(&scaled_pixel(channel, value, settings.divisor));
                            }
                        }
                    }
                    // Only visit display texels that sample this tile, including on non-square atlases
                    let span = |tile: u32, original: u32, shown: u32| {
                        let edge = |i: u32| (i * TILE).min(original) as u64 * u64::from(shown);
                        let first = |i| edge(i).div_ceil(u64::from(original)) as u32;
                        first(tile)..first(tile + 1)
                    };
                    for y in span(ty, h, height) {
                        let row = (u64::from(y) * u64::from(h) / u64::from(height)) as u32 % TILE;
                        for x in span(tx, w, width) {
                            let col = (u64::from(x) * u64::from(w) / u64::from(width)) as u32 % TILE;
                            let sx = tx * TILE + col;
                            let sy = ty * TILE + row;
                            if cache.gbuf.tri.get((sy * w + sx) as usize) == Some(&texturecraft_geom::NO_TRI) {
                                continue;
                            }
                            let source = (row * TILE + col) as usize * n;
                            let dest = (y as usize * width as usize + x as usize) * 4;
                            if let Some(value) = data.get(source..source + n) {
                                pixels[dest..dest + 4].copy_from_slice(&scaled_pixel(channel, value, settings.divisor));
                            }
                        }
                    }
                },
            );
            Some(pixels)
        })
    }
}

fn scaled_pixel(channel: Channel, value: &[f32], divisor: f32) -> [u8; 4] {
    if channel == Channel::Height {
        // Reserve an exact code for zero so a flat area never acquires a sign
        let code = (128.0 + 127.0 * (value[0] / divisor).clamp(-1.0, 1.0)).round() as u8;
        return [code, code, code, 255];
    }
    let encode = |v: f32| (linear_to_srgb((v / divisor).clamp(0.0, 1.0)) * 255.0).round() as u8;
    [encode(value[0]), encode(value[1]), encode(value[2]), 255]
}
