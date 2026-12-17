//! Read-only information about the original pictures a source samples.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, Weak};

use texturecraft_engine::core::Source;

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::property_sheet::PropertySheet;

/// Only the descriptive fields shown in Properties are retained.
#[derive(Clone, Default)]
struct Description {
    author: Option<String>,
    caption: Option<String>,
    tags: Vec<String>,
}

impl Description {
    fn read(bytes: &[u8]) -> Self {
        let metadata = craft_metadata::extract(bytes);
        let mut description = Self {
            author: display_text(metadata.artist.as_deref()),
            caption: display_text(metadata.caption.as_deref()),
            tags: metadata.keywords.iter().filter_map(|tag| display_text(Some(tag))).take(MAX_TAGS).collect(),
        };
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            description.png_fallback(bytes);
        }
        description
    }

    /// Read native PNG text through the PNG reader. Finishing skips IDAT data
    /// without inflating pixels and also finds text following the image.
    fn png_fallback(&mut self, bytes: &[u8]) {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_limits(png::Limits { bytes: PNG_READ_LIMIT });
        decoder.set_ignore_iccp_chunk(true);
        let Ok(mut reader) = decoder.read_info() else { return };
        let _ = reader.finish();
        let info = reader.info();
        for chunk in info.uncompressed_latin1_text.iter().filter(|chunk| Self::is_png_field(&chunk.keyword)).take(PNG_FIELDS_LIMIT) {
            self.png_text(&chunk.keyword, &chunk.text);
        }
        for chunk in info.compressed_latin1_text.iter().filter(|chunk| Self::is_png_field(&chunk.keyword)).take(PNG_FIELDS_LIMIT) {
            let mut chunk = chunk.clone();
            if chunk.decompress_text_with_limit(PNG_TEXT_LIMIT).is_ok()
                && let Ok(text) = chunk.get_text()
            {
                self.png_text(&chunk.keyword, &text);
            }
        }
        for chunk in info.utf8_text.iter().filter(|chunk| Self::is_png_field(&chunk.keyword)).take(PNG_FIELDS_LIMIT) {
            let mut chunk = chunk.clone();
            if chunk.decompress_text_with_limit(PNG_TEXT_LIMIT).is_ok()
                && let Ok(text) = chunk.get_text()
            {
                self.png_text(&chunk.keyword, &text);
            }
        }
    }

    fn is_png_field(key: &str) -> bool {
        ["Author", "Description", "Comment", "Keywords"].iter().any(|field| key.eq_ignore_ascii_case(field))
    }

    fn png_text(&mut self, key: &str, value: &str) {
        if key.eq_ignore_ascii_case("Author") && self.author.is_none() {
            self.author = display_text(Some(value));
        } else if (key.eq_ignore_ascii_case("Description") || key.eq_ignore_ascii_case("Comment")) && self.caption.is_none() {
            self.caption = display_text(Some(value));
        } else if key.eq_ignore_ascii_case("Keywords") && self.tags.is_empty() {
            self.tags = value.split(',').filter_map(|tag| display_text(Some(tag))).take(MAX_TAGS).collect();
        }
    }
}

// Bound both retained strings and the reader's allocations and inflation.
const MAX_TAGS: usize = 16;
const TEXT_CHARS: usize = 512;
const PNG_READ_LIMIT: usize = 1024 * 1024;
const PNG_TEXT_LIMIT: usize = 16 * 1024;
const PNG_FIELDS_LIMIT: usize = 32;
const CACHE_IMAGES: usize = 128;

/// Bound the text displayed from an untrusted embedded packet.
fn display_text(text: Option<&str>) -> Option<String> {
    text.map(str::trim).filter(|text| !text.is_empty()).map(|text| text.chars().take(TEXT_CHARS).collect())
}

/// Cache individual images by byte identity without retaining encoded resources.
#[derive(Default)]
struct PictureCache {
    entries: VecDeque<(Weak<Vec<u8>>, Arc<Description>)>,
}

impl PictureCache {
    fn description(&mut self, bytes: &Arc<Vec<u8>>) -> Arc<Description> {
        let key = Arc::downgrade(bytes);
        if let Some(index) = self.entries.iter().position(|(other, _)| Weak::ptr_eq(&key, other))
            && let Some(entry) = self.entries.remove(index)
        {
            let result = Arc::clone(&entry.1);
            self.entries.push_front(entry);
            return result;
        }
        let result = Arc::new(Description::read(bytes));
        self.entries.push_front((key, Arc::clone(&result)));
        self.entries.truncate(CACHE_IMAGES);
        result
    }
}

/// Dimensions come from the decoded resource, even when metadata claims another size.
fn dimensions(image: Option<&texturecraft_engine::compose::ImageRes>) -> Option<(u32, u32)> {
    image.map(|image| (image.width, image.height))
}

/// Show each tile separately, since tiles may have different sizes and metadata.
pub(crate) fn show(app: &TextureCraftApp, sheet: &mut PropertySheet<'_>, source: &Source) {
    let pictures: Vec<(Option<u32>, &str)> = match source {
        Source::Image { name, .. } => vec![(None, name)],
        Source::ImageTiles { tiles, .. } => tiles.iter().map(|(tile, name)| (Some(*tile), name.as_str())).collect(),
        _ => return,
    };
    for (tile, name) in &pictures {
        let label = match tile {
            Some(tile) => format!("{} {tile}", tr("Tile")),
            None => tr("Size").to_owned(),
        };
        let size = dimensions(app.session.images.get(*name).map(Arc::as_ref));
        sheet.attribute(&label, &size.map_or_else(|| tr("Unavailable").to_owned(), |(w, h)| format!("{w} \u{00d7} {h}")));
    }

    // Only the selected tile's metadata is read. This keeps large tiled sources
    // responsive and lets every tile be inspected without retaining them all.
    let name = match source {
        Source::Image { name, .. } => Some(name.as_str()),
        Source::ImageTiles { tiles, .. } => {
            let options: Vec<_> = tiles.keys().copied().collect();
            let Some(first) = options.first() else { return };
            let id = sheet.ui.make_persistent_id(("picture_metadata_tile", tiles));
            let selected = sheet.ui.data(|data| data.get_temp::<u32>(id)).filter(|tile| tiles.contains_key(tile)).unwrap_or(*first);
            let picked = sheet.dropdown(tr("Picture tile"), selected, &options, |tile| tile.to_string(), None).0.unwrap_or(selected);
            sheet.ui.data_mut(|data| data.insert_temp(id, picked));
            tiles.get(&picked).map(String::as_str)
        }
        _ => None,
    };
    let Some(bytes) = name.and_then(|name| app.session.doc.resources.get(name)) else { return };
    let cache_id = egui::Id::unique("texturecraft_picture_attributes_cache");
    let cache = sheet.ui.ctx().data_mut(|data| {
        if let Some(cache) = data.get_temp::<Arc<Mutex<PictureCache>>>(cache_id) {
            cache
        } else {
            let cache = Arc::new(Mutex::new(PictureCache::default()));
            data.insert_temp(cache_id, Arc::clone(&cache));
            cache
        }
    });
    let description = cache.lock().map(|mut cache| cache.description(bytes)).unwrap_or_else(|_| Arc::new(Description::read(bytes)));
    if let Some(author) = &description.author {
        sheet.attribute(tr("Author"), author);
    }
    if let Some(caption) = &description.caption {
        sheet.attribute_text(tr("Description"), caption);
    }
    if !description.tags.is_empty() {
        sheet.attribute(tr("Tags"), &description.tags.join(", "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture_with_caption() -> Vec<u8> {
        // An original minimal JPEG container carrying an XMP description.
        let packet = br#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:creator><rdf:Seq><rdf:li>Sample artist</rdf:li></rdf:Seq></dc:creator><dc:subject><rdf:Bag><rdf:li>study</rdf:li></rdf:Bag></dc:subject><dc:description><rdf:Alt><rdf:li xml:lang="x-default">Paint study</rdf:li></rdf:Alt></dc:description></rdf:Description></rdf:RDF></x:xmpmeta>"#;
        let mut segment = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
        segment.extend_from_slice(packet);
        let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe1];
        jpeg.extend_from_slice(&((segment.len() + 2) as u16).to_be_bytes());
        jpeg.extend_from_slice(&segment);
        jpeg.extend_from_slice(&[0xff, 0xd9]);
        jpeg
    }

    #[test]
    fn dimensions_use_the_picture_even_without_metadata() {
        let image = texturecraft_engine::compose::ImageRes::new(3, 2, vec![[0.0; 4]; 6], false);
        assert_eq!(dimensions(Some(&image)), Some((3, 2)));
        assert_eq!(dimensions(None), None);
    }

    #[test]
    fn native_png_text_is_used_without_decoding_pixels_again() {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.add_text_chunk("Author".into(), "Sample artist".into()).unwrap();
            encoder.add_ztxt_chunk("Keywords".into(), "study, paint".into()).unwrap();
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[0]).unwrap();
            writer.write_text_chunk(&png::text_metadata::ITXtChunk::new("Description", "Native text")).unwrap();
            writer.finish().unwrap();
        }
        let description = Description::read(&bytes);
        assert_eq!(description.author.as_deref(), Some("Sample artist"));
        assert_eq!(description.caption.as_deref(), Some("Native text"));
        assert_eq!(description.tags, ["study", "paint"]);
    }

    #[test]
    fn embedded_description_tracks_replaced_bytes() {
        let original = Arc::new(picture_with_caption());
        let replacement = Arc::new(vec![0xff, 0xd8, 0xff, 0xd9]);
        let mut cache = PictureCache::default();
        let first = cache.description(&original);
        assert_eq!(first.caption.as_deref(), Some("Paint study"));
        assert_eq!(first.author.as_deref(), Some("Sample artist"));
        assert_eq!(first.tags, ["study"]);
        assert!(Arc::ptr_eq(&first, &cache.description(&original)));
        let next = cache.description(&replacement);
        assert!(next.caption.is_none());
        assert!(next.author.is_none() && next.tags.is_empty());
    }
}
