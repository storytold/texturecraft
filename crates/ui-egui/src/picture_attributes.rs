//! Read-only information about the original pictures a source samples.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, Weak};

use texturecraft_engine::core::Source;

use crate::TextureCraftApp;
use crate::filter_properties::attribute;
use crate::i18n::tr;
use craft::ui::contract::{Bind, Entry, Show as _, ShowContainer as _};
use craft::ui::form::Field;
use craft::ui::pickers::Select;
use craft::ui::text::SelectableText;
use egui::Ui;

/// Only the descriptive fields shown in Properties are retained.
struct Description {
    author: Option<String>,
    caption: Option<String>,
    tags: Vec<String>,
}

impl Description {
    fn read(bytes: &[u8]) -> Self {
        let metadata = extract_metadata(bytes);
        let mut description = Self {
            author: display_text(metadata.artist.as_deref()),
            caption: display_text(metadata.caption.as_deref()),
            tags: metadata.keywords.iter().filter_map(|tag| display_text(Some(tag))).take(MAX_TAGS).collect(),
        };
        if (description.author.is_none() || description.caption.is_none() || description.tags.is_empty()) && bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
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
        let mut comment = None;
        for chunk in info.uncompressed_latin1_text.iter().filter(|chunk| Self::is_png_field(&chunk.keyword)).take(PNG_FIELDS_LIMIT) {
            self.png_text(&chunk.keyword, &chunk.text, &mut comment);
        }
        for chunk in info.compressed_latin1_text.iter().filter(|chunk| Self::is_png_field(&chunk.keyword)).take(PNG_FIELDS_LIMIT) {
            let mut chunk = chunk.clone();
            if chunk.decompress_text_with_limit(PNG_TEXT_LIMIT).is_ok()
                && let Ok(text) = chunk.get_text()
            {
                self.png_text(&chunk.keyword, &text, &mut comment);
            }
        }
        for chunk in info.utf8_text.iter().filter(|chunk| Self::is_png_field(&chunk.keyword)).take(PNG_FIELDS_LIMIT) {
            let mut chunk = chunk.clone();
            if chunk.decompress_text_with_limit(PNG_TEXT_LIMIT).is_ok()
                && let Ok(text) = chunk.get_text()
            {
                self.png_text(&chunk.keyword, &text, &mut comment);
            }
        }
        if self.caption.is_none() {
            self.caption = comment;
        }
    }

    fn is_png_field(key: &str) -> bool {
        ["Author", "Description", "Comment", "Keywords"].iter().any(|field| key.eq_ignore_ascii_case(field))
    }

    fn png_text(&mut self, key: &str, value: &str, comment: &mut Option<String>) {
        if key.eq_ignore_ascii_case("Author") && self.author.is_none() {
            self.author = display_text(Some(value));
        } else if key.eq_ignore_ascii_case("Description") && self.caption.is_none() {
            self.caption = display_text(Some(value));
        } else if key.eq_ignore_ascii_case("Comment") && comment.is_none() {
            *comment = display_text(Some(value));
        } else if key.eq_ignore_ascii_case("Keywords") && self.tags.is_empty() {
            self.tags = value.split(',').filter_map(|tag| display_text(Some(tag))).take(MAX_TAGS).collect();
        }
    }
}

// `craft::metadata::extract` copies an entire TIFF into its EXIF block. Keep a large
// pixel file from causing a second full-file allocation just to show optional labels.
// Other containers retain the metadata reader's normal behavior because their readers
// locate bounded metadata segments without copying the image payload.
const MAX_TIFF_METADATA_INPUT: usize = 16 * 1024 * 1024;

fn extract_metadata(bytes: &[u8]) -> craft::metadata::Metadata {
    if is_tiff(bytes) && bytes.len() > MAX_TIFF_METADATA_INPUT {
        return craft::metadata::Metadata::default();
    }
    craft::metadata::extract(bytes)
}

fn is_tiff(bytes: &[u8]) -> bool {
    matches!(bytes.get(..4), Some(b"II*\0" | b"MM\0*" | b"II+\0" | b"MM\0+"))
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

/// Inspect one source picture at a time, including any tile the user chooses.
pub(crate) fn show(app: &TextureCraftApp, ui: &mut Ui, source: &Source, tile_selection: egui::Id) {
    let name = match source {
        Source::Image { name, .. } => Some(name.as_str()),
        Source::ImageTiles { tiles, .. } => {
            let options: Vec<_> = tiles.keys().copied().collect();
            let Some(first) = options.first() else { return };
            let id = tile_selection;
            let selected = ui.data(|data| data.get_temp::<u32>(id)).filter(|tile| tiles.contains_key(tile)).unwrap_or(*first);
            let entries: Vec<_> = options.iter().map(|tile| Entry::new(*tile, tile.to_string())).collect();
            // Scope the selector widget itself as well as its saved tile value, so sibling cards cannot share widget state.
            let picked = ui
                .push_id(id, |ui| Select::new(tr("Picture tile"), Bind::given(selected), &entries).show(ui).events.committed().copied())
                .inner
                .unwrap_or(selected);
            ui.data_mut(|data| data.insert_temp(id, picked));
            tiles.get(&picked).map(String::as_str)
        }
        _ => None,
    };
    let Some(name) = name else { return };
    let size = dimensions(app.session.images.get(name).map(Arc::as_ref));
    attribute(ui, tr("Size"), size.map_or_else(|| tr("Unavailable").to_owned(), |(w, h)| format!("{w} \u{00d7} {h}")));

    let Some(bytes) = app.session.doc.resources.get(name) else { return };
    let cache_id = egui::Id::unique("texturecraft_picture_attributes_cache");
    let cache = ui.ctx().data_mut(|data| {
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
        attribute(ui, tr("Author"), author.clone());
    }
    if let Some(caption) = &description.caption {
        Field::new(tr("Description")).show(ui, |ui, _| {
            SelectableText::new(tr("Description"), caption.as_str()).multiline().show(ui);
        });
    }
    if !description.tags.is_empty() {
        attribute(ui, tr("Tags"), description.tags.join(", "));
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
    fn large_tiff_metadata_is_skipped_without_rejecting_other_containers() {
        let mut large_tiff = b"II*\0".to_vec();
        large_tiff.resize(MAX_TIFF_METADATA_INPUT + 1, 0);
        assert!(extract_metadata(&large_tiff).artist.is_none());

        assert!(is_tiff(b"MM\0*"));
        assert!(!is_tiff(b"\x89PNG"));
        assert!(extract_metadata(b"\xff\xd8\xff\xd9").artist.is_none());
    }

    #[test]
    fn native_png_text_is_used_without_decoding_pixels_again() {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.add_text_chunk("Author".into(), "Sample artist".into()).unwrap();
            encoder.add_text_chunk("Comment".into(), "Comment before the actual description".into()).unwrap();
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
