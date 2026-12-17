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
        Self {
            author: display_text(metadata.artist.as_deref()),
            caption: display_text(metadata.caption.as_deref()),
            tags: metadata.keywords.iter().filter_map(|tag| display_text(Some(tag))).take(64).collect(),
        }
    }
}

/// Bound the text displayed from an untrusted embedded packet.
fn display_text(text: Option<&str>) -> Option<String> {
    text.map(str::trim).filter(|text| !text.is_empty()).map(|text| text.chars().take(2048).collect())
}

/// Cache a whole source's descriptions, including all its tiles. Weak references
/// prevent the UI from retaining old document resources after replacement.
#[derive(Default)]
struct PictureCache {
    entries: VecDeque<(Vec<Option<Weak<Vec<u8>>>>, Arc<Vec<Description>>)>,
}

impl PictureCache {
    fn descriptions(&mut self, bytes: &[Option<&Arc<Vec<u8>>>]) -> Arc<Vec<Description>> {
        let key: Vec<_> = bytes.iter().map(|bytes| bytes.map(Arc::downgrade)).collect();
        let same = |other: &[Option<Weak<Vec<u8>>>]| {
            key.len() == other.len()
                && key.iter().zip(other).all(|(a, b)| match (a, b) {
                    (Some(a), Some(b)) => Weak::ptr_eq(a, b),
                    (None, None) => true,
                    _ => false,
                })
        };
        if let Some(index) = self.entries.iter().position(|(other, _)| same(other)) {
            if let Some(entry) = self.entries.remove(index) {
                let result = Arc::clone(&entry.1);
                self.entries.push_front(entry);
                return result;
            }
        }
        let result = Arc::new(bytes.iter().map(|bytes| bytes.map_or_else(Description::default, |bytes| Description::read(bytes))).collect());
        self.entries.push_front((key, Arc::clone(&result)));
        self.entries.truncate(16);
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
    let bytes: Vec<_> = pictures.iter().map(|(_, name)| app.session.doc.resources.get(*name)).collect();
    let cache_id = egui::Id::new("texturecraft_picture_attributes_cache");
    let cache = sheet.ui.ctx().data_mut(|data| {
        if let Some(cache) = data.get_temp::<Arc<Mutex<PictureCache>>>(cache_id) {
            cache
        } else {
            let cache = Arc::new(Mutex::new(PictureCache::default()));
            data.insert_temp(cache_id, Arc::clone(&cache));
            cache
        }
    });
    let descriptions = cache
        .lock()
        .map(|mut cache| cache.descriptions(&bytes))
        .unwrap_or_else(|_| Arc::new(bytes.iter().map(|bytes| bytes.map_or_else(Description::default, |bytes| Description::read(bytes))).collect()));
    for ((tile, name), description) in pictures.iter().zip(descriptions.iter()) {
        let label = |field: &str| match tile {
            Some(tile) => format!("{field} ({} {tile})", tr("Tile")),
            None => field.to_owned(),
        };
        let size = dimensions(app.session.images.get(*name).map(Arc::as_ref));
        sheet.attribute(&label(tr("Size")), &size.map_or_else(|| tr("Unavailable").to_owned(), |(w, h)| format!("{w} × {h}")));
        if let Some(author) = &description.author {
            sheet.attribute(&label(tr("Author")), author);
        }
        if let Some(caption) = &description.caption {
            sheet.attribute_text(&label(tr("Description")), caption);
        }
        if !description.tags.is_empty() {
            sheet.attribute(&label(tr("Tags")), &description.tags.join(", "));
        }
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
    fn embedded_description_tracks_replaced_bytes() {
        let original = Arc::new(picture_with_caption());
        let replacement = Arc::new(vec![0xff, 0xd8, 0xff, 0xd9]);
        let mut cache = PictureCache::default();
        let first = cache.descriptions(&[Some(&original)]);
        assert_eq!(first[0].caption.as_deref(), Some("Paint study"));
        assert_eq!(first[0].author.as_deref(), Some("Sample artist"));
        assert_eq!(first[0].tags, ["study"]);
        assert!(Arc::ptr_eq(&first, &cache.descriptions(&[Some(&original)])));
        let next = cache.descriptions(&[Some(&replacement)]);
        assert!(next[0].caption.is_none());
        assert!(next[0].author.is_none() && next[0].tags.is_empty());
    }
}
