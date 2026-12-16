//! The files of the libraries added in Settings > Libraries (images, environments and brushes, in any subfolder) and the installed fonts as Assets tiles, read off the UI thread

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Weak;
use std::sync::mpsc::Receiver;

use serde_json::json;

use crate::TextureCraftApp;
use crate::shelf::Tab;
use crate::shelf_preview::ShelfPreview;

/// The path id prefix of an added library ([`crate::shelf_entry::ShelfEntry::path`]): "library:" then its name
pub(crate) const LIBRARY_PREFIX: &str = "library:";
/// How deep the folders of an added library are read
#[cfg(not(target_arch = "wasm32"))]
const MAX_FOLDER_DEPTH: usize = 6;
/// The most files one added library lists
#[cfg(not(target_arch = "wasm32"))]
const MAX_LIBRARY_FILES: usize = 5000;
/// The largest library image whose tile and hover picture are drawn, in texels (its file still imports)
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const MAX_PREVIEW_TEXELS: u64 = 8192 * 8192;
/// The largest library image file read for its tile, in bytes
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const MAX_PREVIEW_FILE_BYTES: u64 = 512 * 1024 * 1024;
/// A saved brush's file extension
#[cfg(any(test, not(target_arch = "wasm32")))]
const BRUSH_EXT: &str = "tcbrush";
/// The font libraries' path ids (in [`crate::shelf_entry::LIBRARIES`]): the system's fonts and the user's own
pub(crate) const SYSTEM_FONTS: &str = "system_fonts";
pub(crate) const USER_FONTS: &str = "user_fonts";
/// The most font faces listed
#[cfg(not(target_arch = "wasm32"))]
const MAX_FONT_TILES: usize = 4000;
/// What a font tile shows in the font's face
#[cfg(not(target_arch = "wasm32"))]
const FONT_SAMPLE: &str = "Ag";
/// The font tile's sample height in the tile picture, as a share of its side
#[cfg(not(target_arch = "wasm32"))]
const FONT_SAMPLE_EM: f32 = 0.55;
/// The font tile's card and ink, the same in every theme like a printed sample (sRGB)
#[cfg(not(target_arch = "wasm32"))]
const FONT_CARD: [u8; 3] = [236, 236, 236];
#[cfg(not(target_arch = "wasm32"))]
const FONT_INK: [u8; 3] = [30, 30, 30];
/// The style names of a family's plain face, whose tile shows the family name alone
#[cfg(not(target_arch = "wasm32"))]
const REGULAR_STYLES: [&str; 5] = ["", "Regular", "Normal", "Book", "Roman"];

/// One face of an installed font, listed under System fonts or User fonts
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FontTile {
    /// [`SYSTEM_FONTS`] or [`USER_FONTS`]
    pub(crate) library: &'static str,
    pub(crate) file: PathBuf,
    /// The face's index in a font collection, else 0
    pub(crate) index: u32,
    pub(crate) family: String,
    pub(crate) style: String,
    /// The family, then the style unless it is the plain face
    pub(crate) label: String,
}

/// A picture, environment or brush in an added library
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LibraryFile {
    /// The path id of its library ([`LIBRARY_PREFIX`] then the library's name)
    pub(crate) library: String,
    /// The folders from the library's own to the file
    pub(crate) folders: Vec<String>,
    pub(crate) file: PathBuf,
    /// The file name without its extension
    pub(crate) name: String,
    pub(crate) tab: Tab,
}

impl LibraryFile {
    /// The library's name as the user gave it
    pub(crate) fn library_name(&self) -> &str {
        self.library.strip_prefix(LIBRARY_PREFIX).unwrap_or(&self.library)
    }
}

/// One reading of the added libraries
#[derive(Default)]
struct Listing {
    // Shared with the Assets panel's entries, which are listed again each frame
    files: Vec<Arc<LibraryFile>>,
    fonts: Vec<Arc<FontTile>>,
    /// The path ids of the libraries whose folder can't be read
    missing: Vec<String>,
}

/// The added libraries' files, read on a thread whenever the libraries in Settings change or the user rescans
#[derive(Default)]
pub(crate) struct LibraryFiles {
    listing: Listing,
    /// The (name, folder) pairs `listing` (or the reading under way) is of; None: read again
    read_for: Option<Vec<(String, String)>>,
    /// The reading under way and the token its thread watches; dropping them drops its late answer and stops its walk
    pending: Option<(Receiver<Listing>, Arc<()>)>,
}

impl LibraryFiles {
    /// The files listed so far
    pub(crate) fn files(&self) -> &[Arc<LibraryFile>] {
        &self.listing.files
    }

    /// The installed fonts' faces listed so far
    pub(crate) fn fonts(&self) -> &[Arc<FontTile>] {
        &self.listing.fonts
    }

    /// Whether the library with path id `segment` was added but its folder can't be read
    pub(crate) fn is_missing(&self, segment: &str) -> bool {
        self.listing.missing.iter().any(|missing| missing == segment)
    }

    /// Read every library and the fonts again on the next frame
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn rescan(&mut self) {
        self.read_for = None;
    }
}

/// The path id of the library named `name`
pub(crate) fn library_id(name: &str) -> String {
    format!("{LIBRARY_PREFIX}{name}")
}

/// Take in a finished reading, and start one when the added libraries changed
pub(crate) fn refresh(app: &mut TextureCraftApp, ctx: &egui::Context) {
    let wanted: Vec<(String, String)> =
        app.ui.prefs.libraries.iter().map(|location| (location.name.trim().to_owned(), location.path.trim().to_owned())).collect();
    let files = &mut app.library_files;
    if let Some((answer, _)) = &files.pending
        && let Ok(listing) = answer.try_recv()
    {
        // The pictures of a removed library or a deleted file are of no use any more
        let gone: HashSet<String> = pictures(&files.listing).difference(&pictures(&listing)).cloned().collect();
        app.thumbs.forget_previews(&gone);
        files.listing = listing;
        files.pending = None;
    }

    if files.read_for.as_ref() == Some(&wanted) {
        return;
    }

    // A reading of other libraries is of no use any more
    files.pending = start(wanted.clone(), ctx.clone());
    if files.pending.is_none() {
        files.listing = Listing::default();
    }
    files.read_for = Some(wanted);
}

/// The preview keys ([`ShelfPreview::key`]) of the tile pictures of `listing`'s pictures and fonts (a library brush's picture is the saved brush's)
fn pictures(listing: &Listing) -> HashSet<String> {
    let files = listing.files.iter().filter(|file| file.tab != Tab::Brushes).map(|file| ShelfPreview::LibraryFile(file.file.clone()).key());
    let fonts = listing.fonts.iter().map(|font| ShelfPreview::Font(font.file.clone(), font.index).key());
    files.chain(fonts).collect()
}

/// Read `libraries` and the installed fonts on a thread, with the token that keeps it going; None when no thread starts (the browser has no folders)
#[cfg(not(target_arch = "wasm32"))]
fn start(libraries: Vec<(String, String)>, ctx: egui::Context) -> Option<(Receiver<Listing>, Arc<()>)> {
    let (sender, answer) = std::sync::mpsc::channel();
    let wanted = Arc::new(());
    let still_wanted = Arc::downgrade(&wanted);
    std::thread::Builder::new()
        .name("tc-library-scan".into())
        .spawn(move || {
            if let Some(listing) = read(&libraries, &still_wanted)
                && sender.send(listing).is_ok()
            {
                ctx.request_repaint();
            }
        })
        .ok()?;
    Some((answer, wanted))
}

#[cfg(target_arch = "wasm32")]
fn start(_: Vec<(String, String)>, _: egui::Context) -> Option<(Receiver<Listing>, Arc<()>)> {
    None
}

/// Every library's files, each library sorted by file, and the installed fonts; a library whose folder can't be read is missing. None once `still_wanted` is gone: a newer reading replaced this one
#[cfg(not(target_arch = "wasm32"))]
fn read(libraries: &[(String, String)], still_wanted: &Weak<()>) -> Option<Listing> {
    let mut listing = Listing::default();
    for (name, folder) in libraries {
        let root = PathBuf::from(folder);
        let id = library_id(name);
        if !root.is_absolute() || !root.is_dir() {
            listing.missing.push(id);
            continue;
        }

        let mut files = Vec::new();
        collect(&id, &root, &mut Vec::new(), &mut files, still_wanted);
        files.sort_by(|a, b| a.file.cmp(&b.file));
        listing.files.extend(files);
    }

    // The fonts are read whole, so a reading replaced by then skips them
    if still_wanted.strong_count() == 0 {
        return None;
    }

    listing.fonts = read_fonts();
    Some(listing)
}

/// The installed fonts' faces, by family then style: those in the user's font folders under User fonts, the rest under System fonts
#[cfg(not(target_arch = "wasm32"))]
fn read_fonts() -> Vec<Arc<FontTile>> {
    let (_, user_folders) = texturecraft_engine::formats::fonts::font_folders();
    let mut faces = texturecraft_engine::formats::fonts::system_fonts();
    faces.truncate(MAX_FONT_TILES);
    faces
        .into_iter()
        .map(|face| {
            let library = if user_folders.iter().any(|folder| face.path.starts_with(folder)) { USER_FONTS } else { SYSTEM_FONTS };
            let regular = REGULAR_STYLES.iter().any(|style| face.style.eq_ignore_ascii_case(style));
            let label = if regular { face.family.clone() } else { format!("{} {}", face.family, face.style) };
            Arc::new(FontTile { library, file: face.path, index: face.index, family: face.family, style: face.style, label })
        })
        .collect()
}

/// The pictures, environments and brushes under `folder` (`folders` below the library's own), a few levels deep; stops once `still_wanted` is gone
#[cfg(not(target_arch = "wasm32"))]
fn collect(library: &str, folder: &Path, folders: &mut Vec<String>, files: &mut Vec<Arc<LibraryFile>>, still_wanted: &Weak<()>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        if files.len() >= MAX_LIBRARY_FILES || still_wanted.strong_count() == 0 {
            return;
        }

        let path = entry.path();
        let Ok(file_type) = entry.file_type() else { continue };
        if file_type.is_dir() && folders.len() < MAX_FOLDER_DEPTH {
            folders.push(entry.file_name().to_string_lossy().into_owned());
            collect(library, &path, folders, files, still_wanted);
            folders.pop();
        } else if file_type.is_file()
            && let Some(tab) = tab_of(folders, &path)
        {
            let name = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
            files.push(Arc::new(LibraryFile { library: library.to_owned(), folders: folders.clone(), file: path, name, tab }));
        }
    }
}

/// The type a library file lists under, None for a file the shelf doesn't list: brushes by their extension; for pictures a folder named after a type decides, else HDR and EXR files are environments and the rest textures
#[cfg(any(test, not(target_arch = "wasm32")))]
fn tab_of(folders: &[String], file: &Path) -> Option<Tab> {
    let extension = file.extension().and_then(|extension| extension.to_str()).unwrap_or_default().to_ascii_lowercase();
    if extension == BRUSH_EXT {
        return Some(Tab::Brushes);
    }

    if !crate::web_files::IMAGE_EXTS.contains(&extension.as_str()) {
        return None;
    }

    for folder in folders.iter().rev() {
        match folder.to_lowercase().as_str() {
            "alphas" | "alpha" => return Some(Tab::Alphas),
            "environments" | "environment" => return Some(Tab::Environments),
            "textures" | "texture" => return Some(Tab::Textures),
            _ => {}
        }
    }

    Some(if matches!(extension.as_str(), "hdr" | "exr") { Tab::Environments } else { Tab::Textures })
}

/// What a click on a library file's tile does: a brush loads onto the brush; a picture is imported into the project once (a second click reuses it) and then becomes an image layer, the brush's alpha or the shown environment
pub(crate) fn activate(app: &mut TextureCraftApp, file: &LibraryFile) {
    let path = file.file.display().to_string();
    if file.tab == Tab::Brushes {
        app.run("brush.preset.load", json!({"path": path}));
        return;
    }

    // The first click imports the picture too: both are one undo step
    let since = app.session.steps_added();
    let Some(name) = imported(app, &file.file).or_else(|| app.run("resource.import", json!({"path": path}))?["name"].as_str().map(str::to_owned)) else {
        return;
    };

    match file.tab {
        Tab::Alphas => app.run("tool.brush", json!({"alpha": {"image": name}})),
        Tab::Environments => app.run("display.set", json!({"environment": format!("{}{name}", texturecraft_engine::core::project::ENV_RESOURCE_PREFIX)})),
        _ => app.run("layer.add.image", json!({"name": name})),
    };
    app.session.join_steps_since(since);
}

/// The project image already imported from `file`, if it is still there
fn imported(app: &TextureCraftApp, file: &Path) -> Option<String> {
    let project = &app.session.doc.project;
    project
        .resource_sources
        .iter()
        .find(|(name, source)| Path::new(&source.path) == file && app.session.images.contains_key(*name))
        .map(|(name, _)| name.clone())
}

/// A library picture for its tile: read and decoded on the preview worker, None when it can't be read or is too big
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn decode(file: &Path) -> Option<Arc<texturecraft_engine::compose::ImageRes>> {
    use std::io::Read as _;

    let mut bytes = Vec::new();
    std::fs::File::open(file).and_then(|opened| opened.take(MAX_PREVIEW_FILE_BYTES + 1).read_to_end(&mut bytes)).ok()?;
    if bytes.len() as u64 > MAX_PREVIEW_FILE_BYTES {
        return None;
    }

    let decoded = texturecraft_engine::formats::decode_image_within(&bytes, MAX_PREVIEW_TEXELS).ok()?;
    Some(std::sync::Arc::new(texturecraft_engine::compose::ImageRes::new(decoded.width, decoded.height, decoded.rgba, decoded.srgb)))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn decode(_: &Path) -> Option<std::sync::Arc<texturecraft_engine::compose::ImageRes>> {
    None
}

/// What a click on a font's tile does: the font's name, drawn in that font, becomes a text image of the project (for the brush's alpha or a decal)
pub(crate) fn activate_font(app: &mut TextureCraftApp, font: &FontTile) {
    app.run("resource.text", json!({"text": font.label, "font": font.family, "style": font.style}));
}

/// A font tile's `size²` picture: [`FONT_SAMPLE`] in face `index` of `file`, dark on a light card; None when the file can't be read or drawn
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn font_sample(file: &Path, index: u32, size: usize) -> Option<egui::ColorImage> {
    use std::io::Read as _;

    let mut bytes = Vec::new();
    std::fs::File::open(file).and_then(|opened| opened.take(texturecraft_engine::text_cmds::MAX_FONT_BYTES + 1).read_to_end(&mut bytes)).ok()?;
    if bytes.len() as u64 > texturecraft_engine::text_cmds::MAX_FONT_BYTES {
        return None;
    }

    let text = texturecraft_engine::paint::text::render_text(&bytes, index, FONT_SAMPLE, size as f32 * FONT_SAMPLE_EM).ok()?;
    drop(bytes);

    // The ink centred on the card, cut at its edges
    let (width, height) = (text.width as usize, text.height as usize);
    let (left, top) = (size.saturating_sub(width) / 2, size.saturating_sub(height) / 2);
    let mut rgba = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let ink = match (x.checked_sub(left), y.checked_sub(top)) {
                (Some(column), Some(row)) if column < width && row < height => text.coverage.get(row * width + column).copied().unwrap_or(0),
                _ => 0,
            };
            let mix = |card: u8, dark: u8| ((u16::from(card) * u16::from(255 - ink) + u16::from(dark) * u16::from(ink)) / 255) as u8;
            rgba.extend([mix(FONT_CARD[0], FONT_INK[0]), mix(FONT_CARD[1], FONT_INK[1]), mix(FONT_CARD[2], FONT_INK[2]), 255]);
        }
    }

    Some(egui::ColorImage::from_rgba_unmultiplied([size, size], &rgba))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn font_sample(_: &Path, _: u32, _: usize) -> Option<egui::ColorImage> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_type_folder_decides_before_the_extension() {
        let folders = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();

        assert_eq!(tab_of(&folders(&["metal"]), Path::new("rust.png")), Some(Tab::Textures));
        assert_eq!(tab_of(&folders(&[]), Path::new("sky.HDR")), Some(Tab::Environments));
        assert_eq!(tab_of(&folders(&["Alphas", "stone"]), Path::new("chip.png")), Some(Tab::Alphas));
        assert_eq!(tab_of(&folders(&["alphas"]), Path::new("soft.tcbrush")), Some(Tab::Brushes));
        assert_eq!(tab_of(&folders(&[]), Path::new("notes.txt")), None);
    }

    #[test]
    fn a_replaced_reading_stops_walking() {
        let folder = std::env::temp_dir().join(format!("tc-library-reading-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("stone")).unwrap();
        std::fs::write(folder.join("stone/rock.png"), b"listed by name").unwrap();
        let wanted = Arc::new(());
        let (mut listed, mut replaced) = (Vec::new(), Vec::new());

        collect("library:plates", &folder, &mut Vec::new(), &mut listed, &Arc::downgrade(&wanted));
        collect("library:plates", &folder, &mut Vec::new(), &mut replaced, &Weak::new());
        std::fs::remove_dir_all(&folder).unwrap();

        assert!(listed.iter().any(|file| file.name == "rock"), "a wanted reading lists the library");
        assert!(replaced.is_empty(), "a reading nobody waits for stops");
    }
}
