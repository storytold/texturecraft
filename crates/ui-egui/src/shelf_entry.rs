//! One asset on the shelf: its name, the tab it belongs to, and how it previews, drags and applies

use std::path::PathBuf;

use egui_phosphor::regular as ic;
use serde_json::json;
use texturecraft_engine::Session;
use texturecraft_engine::core::ProceduralKind;
use texturecraft_engine::core::project::ENVIRONMENTS;
use texturecraft_engine::filter_lib::{FILTERS, FilterDef};
use texturecraft_engine::materials::{MATERIALS, SmartMaterial};
use texturecraft_engine::paint::alphas::{self, LibraryAlpha};
use texturecraft_engine::paint::presets::{BrushPreset, PRESETS};
use texturecraft_engine::smart_masks::{SMART_MASKS, SmartMask};

use crate::TextureCraftApp;
use crate::i18n::{n_, tr};
use crate::shelf::{Asset, Tab, apply};
use crate::shelf_preview::ShelfPreview;
use crate::thumbs::Thumbs;

/// Probes per side of the grid that compares a procedural under two seeds, off the pattern's grid lines
const SEED_PROBES: usize = 4;
const SEED_PROBE_OFFSET: f32 = 0.13;
/// A smaller difference between the two seeds' samples is rounding
const SEED_TOLERANCE: f32 = 1e-4;

/// The libraries' ids: the open project's images, the built-in assets, the user's saved assets (the font libraries' are in `shelf_library`)
pub(crate) const PROJECT: &str = "project";
pub(crate) const STARTER: &str = "starter";
pub(crate) const USER: &str = "user";
/// The libraries in the picker's order: id and (English, translated where shown) name
pub(crate) const LIBRARIES: [(&str, &str); 5] = [
    (PROJECT, "Project"),
    (STARTER, "Starter assets"),
    (USER, "Your assets"),
    (crate::shelf_library::SYSTEM_FONTS, "System fonts"),
    (crate::shelf_library::USER_FONTS, "User fonts"),
];

/// A shelf tile's asset
pub(crate) enum ShelfEntry {
    Material(&'static SmartMaterial),
    SmartMask(&'static SmartMask),
    Filter(&'static FilterDef),
    Brush(&'static BrushPreset),
    /// A brush preset the user saved in this session or on disk
    SavedBrush {
        path: Option<PathBuf>,
        name: String,
        index: usize,
    },
    Alpha(&'static LibraryAlpha),
    Procedural(ProceduralKind),
    /// A built-in lighting environment, by name
    Environment(&'static str),
    /// An image resource of the project, by name, and the folder it is filed under ("metal/rust"; empty: Textures)
    Image(String, String),
    /// A smart material (or, `mask`, a smart mask) the user saved: a file in the library folder or an added library
    Saved {
        path: PathBuf,
        mask: bool,
        /// The file's [`crate::shelf::file_stamp`] when the library was read
        stamp: u64,
    },
    /// A picture, environment or brush in a library added in Settings > Libraries
    LibraryFile(std::sync::Arc<crate::shelf_library::LibraryFile>),
    /// An installed font's face
    Font(std::sync::Arc<crate::shelf_library::FontTile>),
}

impl ShelfEntry {
    /// Every built-in asset, the user's saved brushes, smart materials and smart masks, the project's images, the added libraries' files and the installed fonts, without the libraries hidden in Settings › Libraries
    pub(crate) fn all(app: &TextureCraftApp) -> Vec<ShelfEntry> {
        let built_in = MATERIALS
            .iter()
            .map(ShelfEntry::Material)
            .chain(SMART_MASKS.iter().map(ShelfEntry::SmartMask))
            .chain(FILTERS.iter().map(ShelfEntry::Filter))
            .chain(PRESETS.iter().map(ShelfEntry::Brush))
            .chain(alphas::library().iter().map(ShelfEntry::Alpha))
            .chain(ProceduralKind::ALL.into_iter().map(ShelfEntry::Procedural))
            .chain(ENVIRONMENTS.into_iter().map(ShelfEntry::Environment));
        let saved = app.session.brush_presets.list.iter().enumerate().map(|(index, preset)| ShelfEntry::SavedBrush {
            path: preset.file.clone(),
            name: preset.name.clone(),
            index,
        });
        let folders = &app.session.doc.project.resource_folders;
        let images = app
            .session
            .doc
            .resources
            .keys()
            .filter(|name| app.session.images.contains_key(*name))
            .map(|name| ShelfEntry::Image(name.clone(), folders.get(name).cloned().unwrap_or_default()));
        let saved_files = app.library.iter().flatten().map(|path| ShelfEntry::Saved {
            path: path.clone(),
            mask: crate::shelf::is_saved_mask(path),
            stamp: app.library_stamps.get(path).copied().unwrap_or_default(),
        });
        let library_files = app.library_files.files().iter().cloned().map(ShelfEntry::LibraryFile);
        let fonts = app.library_files.fonts().iter().cloned().map(ShelfEntry::Font);
        let entries = built_in.chain(saved).chain(saved_files).chain(images).chain(library_files).chain(fonts);
        let hidden = &app.ui.prefs.hidden_libraries;
        if hidden.is_empty() {
            return entries.collect();
        }

        entries.filter(|entry| entry.path().first().is_none_or(|library| !hidden.iter().any(|hidden| hidden == library))).collect()
    }

    /// The tab that lists the asset
    pub(crate) fn tab(&self) -> Tab {
        match self {
            ShelfEntry::Material(material) if material.smart => Tab::Smart,
            ShelfEntry::Material(_) => Tab::Materials,
            ShelfEntry::SmartMask(_) => Tab::Masks,
            ShelfEntry::Filter(_) => Tab::Filters,
            ShelfEntry::Brush(_) | ShelfEntry::SavedBrush { .. } => Tab::Brushes,
            ShelfEntry::Alpha(_) => Tab::Alphas,
            ShelfEntry::Procedural(_) => Tab::Textures,
            ShelfEntry::Environment(_) => Tab::Environments,
            ShelfEntry::Image(..) => Tab::Textures,
            ShelfEntry::Saved { mask: true, .. } => Tab::Masks,
            ShelfEntry::Saved { mask: false, .. } => Tab::Smart,
            ShelfEntry::LibraryFile(file) => file.tab,
            ShelfEntry::Font(_) => Tab::Fonts,
        }
    }

    /// The asset's identity across frames: its kind and id
    pub(crate) fn identity(&self) -> (&'static str, &str) {
        match self {
            ShelfEntry::Material(material) => ("material", material.id),
            ShelfEntry::SmartMask(mask) => ("mask", mask.id),
            ShelfEntry::Filter(filter) => ("filter", filter.id),
            ShelfEntry::Brush(preset) => ("brush", preset.id),
            ShelfEntry::SavedBrush { path, name, .. } => ("saved-brush", path.as_ref().and_then(|path| path.to_str()).unwrap_or(name)),
            ShelfEntry::Alpha(alpha) => ("alpha", &alpha.id),
            ShelfEntry::Procedural(kind) => ("procedural", kind.label()),
            ShelfEntry::Environment(name) => ("environment", name),
            ShelfEntry::Image(name, _) => ("image", name),
            ShelfEntry::Saved { path, mask, .. } => (if *mask { "saved-mask" } else { "saved-material" }, path.to_str().unwrap_or_default()),
            ShelfEntry::LibraryFile(file) => ("library-file", file.file.to_str().unwrap_or(&file.name)),
            // A family's style names one face, even in a collection file
            ShelfEntry::Font(font) => ("font", &font.label),
        }
    }

    /// Where the asset lives: its library id ([`LIBRARIES`]), its type's folder, then its category if it has one (names in English, shown through `tr`); a file of an added library: its library's id, then its own folders
    pub(crate) fn path(&self) -> Vec<&str> {
        if let ShelfEntry::LibraryFile(file) = self {
            return std::iter::once(file.library.as_str()).chain(file.folders.iter().map(String::as_str)).collect();
        }

        if let ShelfEntry::Font(font) = self {
            return vec![font.library];
        }

        if let ShelfEntry::Image(_, folder) = self
            && !folder.is_empty()
        {
            return std::iter::once(PROJECT).chain(folder.split('/')).collect();
        }

        let (library, folder, category) = match self {
            ShelfEntry::Material(material) if material.smart => (STARTER, "Smart materials", Some(material.category)),
            ShelfEntry::Material(material) => (STARTER, "Materials", Some(material.category)),
            ShelfEntry::SmartMask(_) => (STARTER, "Smart masks", None),
            ShelfEntry::Filter(filter) => (STARTER, "Filters", Some(filter.group)),
            ShelfEntry::Brush(preset) => (STARTER, "Brushes", Some(preset.category)),
            ShelfEntry::SavedBrush { .. } => (USER, "Brushes", None),
            ShelfEntry::Alpha(alpha) => (STARTER, "Alphas", Some(alpha.category)),
            ShelfEntry::Procedural(_) => (STARTER, "Procedurals", None),
            ShelfEntry::Environment(_) => (STARTER, "Environments", None),
            ShelfEntry::Image(..) => (PROJECT, "Textures", None),
            ShelfEntry::Saved { mask: true, .. } => (USER, "Smart masks", None),
            ShelfEntry::Saved { mask: false, .. } => (USER, "Smart materials", None),
            ShelfEntry::LibraryFile(_) | ShelfEntry::Font(_) => return Vec::new(),
        };
        [library, folder].into_iter().chain(category).collect()
    }

    /// Whether the asset is in folder `path` (a library id, then folder names) or below it
    pub(crate) fn in_folder(&self, path: &[String]) -> bool {
        let own = self.path();
        path.len() <= own.len() && path.iter().zip(own).all(|(wanted, have)| wanted == have)
    }

    /// What the asset is used as, lowercase (English, shown through `tr`): the menu's Usages row
    pub(crate) fn usage(&self) -> &'static str {
        match self {
            ShelfEntry::Material(material) if material.smart => n_("smart material"),
            ShelfEntry::Material(_) => n_("material"),
            ShelfEntry::SmartMask(_) => n_("smart mask"),
            ShelfEntry::Filter(_) => n_("filter"),
            ShelfEntry::Brush(_) | ShelfEntry::SavedBrush { .. } => n_("brush"),
            ShelfEntry::Alpha(_) => n_("alpha"),
            ShelfEntry::Procedural(_) => n_("procedural"),
            ShelfEntry::Environment(_) => n_("environment"),
            ShelfEntry::Image(..) => n_("texture"),
            ShelfEntry::Saved { mask: true, .. } => n_("smart mask"),
            ShelfEntry::Saved { mask: false, .. } => n_("smart material"),
            ShelfEntry::LibraryFile(file) => match file.tab {
                Tab::Brushes => n_("brush"),
                Tab::Alphas => n_("alpha"),
                Tab::Environments => n_("environment"),
                _ => n_("texture"),
            },
            ShelfEntry::Font(_) => n_("font"),
        }
    }

    /// The name under the tile, translated where the asset's name is
    pub(crate) fn label(&self) -> &str {
        match self {
            ShelfEntry::Material(material) => material.label,
            ShelfEntry::SavedBrush { name, .. } => name,
            ShelfEntry::SmartMask(mask) => mask.label,
            ShelfEntry::Filter(filter) => tr(filter.label),
            ShelfEntry::Brush(preset) => preset.label,
            ShelfEntry::Alpha(alpha) => &alpha.label,
            ShelfEntry::Procedural(kind) => tr(kind.label()),
            ShelfEntry::Environment(name) => name,
            ShelfEntry::Image(name, _) => name,
            ShelfEntry::Saved { path, .. } => crate::shelf::saved_material_name(path),
            ShelfEntry::LibraryFile(file) => &file.name,
            ShelfEntry::Font(font) => &font.label,
        }
    }

    /// Whether `filter` matches the asset's name, id, category or folder, in English or translated
    pub(crate) fn matches(&self, filter: &crate::search_terms::SearchTerms) -> bool {
        let texts: &[&str] = match self {
            ShelfEntry::Material(material) => &[material.label, material.category, material.id],
            ShelfEntry::SavedBrush { .. } => &[self.label()],
            ShelfEntry::Saved { path, .. } => &crate::shelf::saved_texts(path),
            ShelfEntry::SmartMask(mask) => &[mask.label, mask.id],
            ShelfEntry::Filter(filter) => &[filter.label, filter.group, filter.id, tr(filter.label), tr(filter.group)],
            ShelfEntry::Brush(preset) => &[preset.label, preset.category, preset.id],
            ShelfEntry::Alpha(alpha) => &[&alpha.label, alpha.category, &alpha.id],
            ShelfEntry::Procedural(kind) => &[kind.label(), tr(kind.label())],
            ShelfEntry::Environment(name) => &[name],
            ShelfEntry::Image(name, folder) => &[name, folder],
            ShelfEntry::Font(font) => &[&font.family, &font.style],
            // Found by its folders and its library's name too
            ShelfEntry::LibraryFile(file) => {
                return filter.matches([file.name.as_str(), file.library_name()].into_iter().chain(file.folders.iter().map(String::as_str)));
            }
        };
        filter.matches(texts.iter().copied())
    }

    /// The thumbnail, or None while it renders
    pub(crate) fn thumbnail(&self, thumbs: &mut Thumbs, session: &Session, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        match self {
            ShelfEntry::Material(material) => thumbs.material(ctx, material.id),
            ShelfEntry::SmartMask(mask) => thumbs.smart_mask(ctx, mask.id),
            ShelfEntry::Filter(filter) => thumbs.filter(ctx, filter.id),
            ShelfEntry::Brush(preset) => thumbs.brush_preset(ctx, preset),
            ShelfEntry::SavedBrush { path: Some(path), .. } => thumbs.saved_brush(ctx, path, &session.images),
            ShelfEntry::SavedBrush { path: None, name, index } => {
                let brush = &session.brush_presets.list.get(*index)?.brush;
                thumbs.session_brush(ctx, name, brush, &session.images)
            }
            ShelfEntry::Alpha(alpha) => thumbs.alpha(ctx, alpha),
            ShelfEntry::Procedural(kind) => thumbs.procedural(ctx, *kind),
            ShelfEntry::Environment(name) => thumbs.environment(ctx, name),
            ShelfEntry::Image(name, _) => {
                let image = session.images.get(name)?;
                Some(thumbs.image(ctx, name, image))
            }
            // Drawn on the orb from the file; [`Self::glyph`] shows while it draws or when the file doesn't read
            ShelfEntry::Saved { .. } => thumbs.saved_smart(ctx, self.preview(session)?),
            ShelfEntry::LibraryFile(file) if file.tab == Tab::Brushes => thumbs.saved_brush(ctx, &file.file, &session.images),
            ShelfEntry::LibraryFile(file) => thumbs.library_file(ctx, &file.file),
            ShelfEntry::Font(font) => thumbs.font(ctx, &font.file, font.index),
        }
    }

    /// What the hover popup renders; None for an image that is gone
    pub(crate) fn preview(&self, session: &Session) -> Option<ShelfPreview> {
        Some(match self {
            ShelfEntry::Material(material) => ShelfPreview::material(material.id),
            ShelfEntry::SmartMask(mask) => ShelfPreview::SmartMask(mask.id),
            ShelfEntry::Filter(filter) => ShelfPreview::Filter(filter.id),
            ShelfEntry::Brush(preset) => ShelfPreview::Brush(preset),
            ShelfEntry::SavedBrush { path: Some(path), .. } => ShelfPreview::saved_brush(path, &session.images),
            ShelfEntry::SavedBrush { path: None, name, index } => {
                let brush = &session.brush_presets.list.get(*index)?.brush;
                ShelfPreview::session_brush(name, brush, &session.images)
            }
            ShelfEntry::Alpha(alpha) => ShelfPreview::Alpha(alpha),
            ShelfEntry::Procedural(kind) => ShelfPreview::Procedural(*kind),
            ShelfEntry::Environment(name) => ShelfPreview::Environment(name),
            ShelfEntry::Image(name, _) => ShelfPreview::Image(name.clone(), session.images.get(name).cloned()?),
            ShelfEntry::Saved { path, mask, stamp } => ShelfPreview::SavedSmart { path: path.clone(), mask: *mask, stamp: *stamp },
            ShelfEntry::LibraryFile(file) if file.tab == Tab::Brushes => ShelfPreview::saved_brush(&file.file, &session.images),
            ShelfEntry::LibraryFile(file) => ShelfPreview::LibraryFile(file.file.clone()),
            ShelfEntry::Font(font) => ShelfPreview::Font(font.file.clone(), font.index),
        })
    }

    /// The drag payload's asset; brushes and procedurals don't drag
    pub(crate) fn asset(&self) -> Option<Asset> {
        match self {
            ShelfEntry::Material(material) => Some(Asset::Material(material.id)),
            ShelfEntry::SmartMask(mask) => Some(Asset::SmartMask(mask.id)),
            ShelfEntry::Filter(filter) => Some(Asset::Filter(filter.id)),
            ShelfEntry::Alpha(alpha) => Some(Asset::Alpha(&alpha.id)),
            ShelfEntry::Image(name, _) => Some(Asset::Texture(name.clone())),
            ShelfEntry::Saved { path, mask: true, .. } => Some(Asset::SavedMask(path.display().to_string())),
            ShelfEntry::Saved { path, mask: false, .. } => Some(Asset::Library(path.display().to_string())),
            // A library file is imported by its click and a font makes a text image; they don't drag
            ShelfEntry::Brush(_)
            | ShelfEntry::SavedBrush { .. }
            | ShelfEntry::Procedural(_)
            | ShelfEntry::Environment(_)
            | ShelfEntry::LibraryFile(_)
            | ShelfEntry::Font(_) => None,
        }
    }

    /// The glyph a tile without a picture shows instead of the loading sign, while its picture draws or when its file doesn't read: a saved smart mask, a smart material sent from MaterialCraft (a graph) or saved here
    pub(crate) fn glyph(&self) -> Option<&'static str> {
        let ShelfEntry::Saved { path, mask, .. } = self else { return None };
        Some(if *mask {
            ic::CIRCLE_HALF
        } else if path.extension().is_some_and(|extension| extension == texturecraft_engine::formats::mcmat::MCMAT_EXT) {
            ic::GRAPH
        } else {
            ic::SPHERE
        })
    }

    /// Whether the tile is outlined as in use: the brush's library alpha, the shown environment
    pub(crate) fn in_use(&self, app: &TextureCraftApp) -> bool {
        match self {
            ShelfEntry::Alpha(alpha) => {
                let brush = &app.session.tool.brush;
                brush.alpha_image.is_none() && brush.alpha_library.as_deref() == Some(alpha.id.as_str())
            }
            ShelfEntry::Environment(name) => app.session.doc.project.display.environment == *name,
            _ => false,
        }
    }

    /// Whether applying the asset gives a different result per random seed (the tile's dots badge)
    pub(crate) fn includes_randomness(&self) -> bool {
        match self {
            ShelfEntry::Procedural(kind) => SEEDED_PROCEDURALS.contains(kind),
            _ => false,
        }
    }

    /// What a click on the tile does
    pub(crate) fn activate(&self, app: &mut TextureCraftApp) {
        match self {
            ShelfEntry::Brush(preset) => {
                app.run("brush.preset.apply", json!({"preset": preset.id}));
            }
            ShelfEntry::SavedBrush { name, .. } => {
                app.run("brush.preset.apply", json!({"preset": name}));
            }
            ShelfEntry::Procedural(kind) => {
                app.run("layer.add.fill", json!({"name": kind.label()}));
                app.run("layer.fill.set", json!({"channel": "baseColor", "procedural": kind.label(), "low": [0.1, 0.1, 0.1], "high": [0.9, 0.9, 0.9]}));
            }
            ShelfEntry::Environment(name) => {
                app.run("display.set", json!({"environment": name}));
            }
            ShelfEntry::LibraryFile(file) => crate::shelf_library::activate(app, file),
            ShelfEntry::Font(font) => crate::shelf_library::activate_font(app, font),
            entry => {
                if let Some(asset) = entry.asset() {
                    apply(app, &asset);
                }
            }
        }
    }
}

/// The procedurals whose pattern depends on the seed, worked out once
static SEEDED_PROCEDURALS: std::sync::LazyLock<Vec<ProceduralKind>> =
    std::sync::LazyLock::new(|| ProceduralKind::ALL.into_iter().filter(|kind| seed_changes(*kind)).collect());

/// Whether procedural `kind` samples differently under two seeds
fn seed_changes(kind: ProceduralKind) -> bool {
    use texturecraft_engine::compose::pattern::{Coords, procedural};
    use texturecraft_engine::core::{Procedural, Projection};
    use texturecraft_engine::geom::glam::{Vec2, Vec3};

    let sample = |seed: u32, i: usize| {
        let uv = Vec2::new((i % SEED_PROBES) as f32 / SEED_PROBES as f32, (i / SEED_PROBES) as f32 / SEED_PROBES as f32) + SEED_PROBE_OFFSET;
        procedural(&Procedural { seed, ..Procedural::new(kind) }, &Projection::default(), &Coords { uv, pos: Vec3::ZERO, nrm: Vec3::Y })
    };
    (0..SEED_PROBES * SEED_PROBES).any(|i| (sample(1, i) - sample(2, i)).abs() > SEED_TOLERANCE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_in_a_folder_lists_under_that_folder_of_the_project() {
        let filed = ShelfEntry::Image("dust.png".into(), "metal/rust".into());
        let loose = ShelfEntry::Image("dust.png".into(), String::new());

        assert_eq!(filed.path(), [PROJECT, "metal", "rust"]);
        assert!(filed.in_folder(&[PROJECT.to_owned(), "metal".to_owned()]));
        assert!(!loose.in_folder(&[PROJECT.to_owned(), "metal".to_owned()]));
    }

    #[test]
    fn only_seeded_procedurals_include_randomness() {
        let seeded = &*SEEDED_PROCEDURALS;
        assert!(seeded.contains(&ProceduralKind::Clouds), "{seeded:?}");
        assert!(!seeded.contains(&ProceduralKind::Checker), "{seeded:?}");
    }
}
