//! One choice offered by a resource picker

use texturecraft_engine::Session;

use crate::i18n::tr;
use crate::tile_picture::TilePicture;

/// A resource the picker offers: its id, translated label, the dim sub-caption it sits under, and its picture
pub(crate) struct ResourcePickerItem<K> {
    pub id: K,
    pub label: String,
    pub caption: Option<&'static str>,
    pub picture: TilePicture,
}

impl<K> ResourcePickerItem<K> {
    /// A picker's Textures tiles: Import... first, then imported project images, then baked mesh maps, each sorted by name, library alphas left out; `image` gives an image's id. A thumbnail is made only once its tile is drawn, so opening the picker does not resample every image
    pub fn textures(session: &Session, import: K, image: impl Fn(&str) -> K) -> Vec<Self> {
        let mut tiles = Self::imported_textures(session, import, &image);
        tiles.extend(Self::baked_maps(session, &image));
        tiles
    }

    /// Import... first, then the project's imported images sorted by name (library alphas and baked mesh maps left out)
    pub fn imported_textures(session: &Session, import: K, image: impl Fn(&str) -> K) -> Vec<Self> {
        let mut tiles = vec![Self { id: import, label: tr("Import...").to_owned(), caption: None, picture: TilePicture::Import }];
        tiles.extend(Self::project_images(session, false, image));
        tiles
    }

    /// The project's baked mesh maps sorted by name
    pub fn baked_maps(session: &Session, image: impl Fn(&str) -> K) -> Vec<Self> {
        Self::project_images(session, true, image)
    }

    fn project_images(session: &Session, baked: bool, image: impl Fn(&str) -> K) -> Vec<Self> {
        let mut named: Vec<_> =
            session.images.iter().filter(|(name, _)| session.library_alpha(name).is_none() && session.is_baked_map_resource(name) == baked).collect();
        named.sort_by_key(|(name, _)| *name);

        named
            .into_iter()
            .map(|(name, resource)| Self { id: image(name), label: name.clone(), caption: None, picture: TilePicture::Image(name.clone(), resource.clone()) })
            .collect()
    }

    /// The names a search finds the item by beside its label: a generator's former labels
    pub fn search_name(&self) -> Option<String> {
        match self.picture {
            TilePicture::Generator(kind) if !kind.former_labels().is_empty() => Some(kind.former_labels().join(" ")),
            _ => None,
        }
    }
}
