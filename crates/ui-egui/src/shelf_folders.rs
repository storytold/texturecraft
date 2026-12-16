//! The shelf's library folders ([`ShelfEntry::path`]) for the breadcrumb above the search and the Filter by path tree

use std::collections::BTreeSet;

use egui::{RichText, Ui};

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::shelf_entry::{LIBRARIES, ShelfEntry};
use crate::shelf_library::LibraryFiles;
use crate::theme::Tokens;
use crate::widgets::icon_button;

/// The breadcrumb arrows' size relative to an icon button
const ARROW_SCALE: f32 = 0.8;

/// The folder paths of `entries`, each a library id then folder names
pub(crate) fn paths<'a>(entries: impl IntoIterator<Item = &'a ShelfEntry>) -> Vec<Vec<String>> {
    let unique_paths: BTreeSet<Vec<&str>> = entries.into_iter().map(ShelfEntry::path).collect();

    unique_paths.into_iter().map(|segments| segments.into_iter().map(str::to_string).collect()).collect()
}

/// `paths` and every library, even one with nothing in it (the picker always lists them all): the built-in ones and the `added` ones (path ids)
pub(crate) fn with_every_library(mut paths: Vec<Vec<String>>, added: impl IntoIterator<Item = String>, hidden: &[String]) -> Vec<Vec<String>> {
    paths.extend(LIBRARIES.iter().filter(|(id, _)| !hidden.iter().any(|hidden| hidden == id)).map(|(id, _)| vec![id.to_string()]));
    paths.extend(added.into_iter().map(|id| vec![id]));
    paths.sort();
    paths.dedup();
    paths
}

/// The folders right below `prefix` (built-in libraries in their usual order, font libraries included, then the added ones by name; folders by name)
pub(crate) fn children(paths: &[Vec<String>], prefix: &[String]) -> Vec<String> {
    let mut children = Vec::new();
    for path in paths.iter().filter(|path| path.len() > prefix.len() && path.starts_with(prefix)) {
        if let Some(child) = path.get(prefix.len())
            && !children.contains(child)
        {
            children.push(child.clone());
        }
    }

    if prefix.is_empty() {
        // The built-in libraries (fonts too), then the added ones
        let rank = |library: &str| LIBRARIES.iter().position(|(id, _)| *id == library).unwrap_or(LIBRARIES.len());
        children.sort_by_cached_key(|library| (rank(library), library.to_lowercase()));
    }
    children
}

/// Whether the library list needs a rule before `segment`: the first added library after the built-in ones
pub(crate) fn rule_before(level: usize, previous: Option<&String>, segment: &str) -> bool {
    let added = |library: &str| library.starts_with(crate::shelf_library::LIBRARY_PREFIX);
    level == 0 && added(segment) && previous.is_some_and(|previous| !added(previous))
}

/// A folder's shown name: libraries by their name, folders (type and category names) translated; an added library and its folders as the user named them
pub(crate) fn name(level: usize, segment: &str) -> &str {
    if level == 0
        && let Some(added) = segment.strip_prefix(crate::shelf_library::LIBRARY_PREFIX)
    {
        return added;
    }

    match LIBRARIES.iter().find(|(id, _)| *id == segment) {
        Some((_, library)) if level == 0 => tr(library),
        _ => tr(segment),
    }
}

/// A folder's shown text: its [`name`], after a warning sign for an added library whose folder is gone
pub(crate) fn label(files: &LibraryFiles, level: usize, segment: &str) -> String {
    let name = name(level, segment);
    if level == 0 && files.is_missing(segment) { format!("{} {name}", egui_phosphor::regular::WARNING) } else { name.to_owned() }
}

/// Explain a folder whose library's folder is gone on hover, and to screen readers by its plain name with "Folder not found" as its description
pub(crate) fn explain_missing(files: &LibraryFiles, level: usize, segment: &str, response: egui::Response) {
    if level == 0 && files.is_missing(segment) {
        let plain_name = name(level, segment);
        response.ctx.accesskit_node_builder(response.id, |node| {
            node.set_label(plain_name);
            node.set_description(tr("Folder not found"));
        });
        response.on_hover_text(tr("Folder not found"));
    }
}

/// "› All libraries › …": each arrow lists the folders at its level, the names are plain text, a last arrow lists the folders inside
pub(crate) fn breadcrumb(app: &mut TextureCraftApp, ui: &mut Ui, paths: &[Vec<String>]) {
    let tokens = Tokens::get(ui.ctx());
    let size = ui.spacing().interact_size.y * ARROW_SCALE;
    let mut picked: Option<Vec<String>> = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ui.spacing().item_spacing.x * 0.5;
        let path = app.ui.shelf_path.clone();
        for level in 0..=path.len() {
            let options = children(paths, &path[..level]);
            if level > 0 && options.is_empty() {
                break;
            }

            let current = path.get(level);
            let response = icon_button(ui, egui_phosphor::regular::CARET_RIGHT, tr("Browse folders"), false, size);
            egui::Popup::menu(&response).show(|ui| {
                if level == 0 && ui.selectable_label(current.is_none(), tr("All libraries")).clicked() {
                    picked = Some(Vec::new());
                }
                for (index, option) in options.iter().enumerate() {
                    if rule_before(level, index.checked_sub(1).and_then(|previous| options.get(previous)), option) {
                        ui.separator();
                    }
                    let response = ui.selectable_label(current == Some(option), label(&app.library_files, level, option));
                    if response.clicked() {
                        picked = Some(path[..level].iter().cloned().chain([option.clone()]).collect());
                    }
                    explain_missing(&app.library_files, level, option, response);
                }
            });

            // A label is read by its text, so a gone library's sign is drawn beside it rather than written in it
            let missing = current.is_some_and(|segment| level == 0 && app.library_files.is_missing(segment));
            let shown = match current {
                Some(segment) if missing => name(level, segment).to_owned(),
                Some(segment) => label(&app.library_files, level, segment),
                None if level == 0 => tr("All libraries").to_owned(),
                None => continue,
            };
            if missing {
                crate::widgets::decorative_icon(ui, egui_phosphor::regular::WARNING, egui::TextStyle::Body.resolve(ui.style()), tokens.text_strong);
            }
            let response = ui.label(RichText::new(shown).strong().color(tokens.text_strong));
            if let Some(segment) = current {
                explain_missing(&app.library_files, level, segment, response);
            }
        }
    });

    if let Some(path) = picked {
        app.ui.shelf_path = path;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn added_libraries_follow_every_built_in_one() {
        let added = format!("{}Scans", crate::shelf_library::LIBRARY_PREFIX);
        let paths = with_every_library(Vec::new(), [added.clone()], &[]);
        let roots = children(&paths, &[]);
        let fonts = roots.iter().position(|root| root == crate::shelf_library::USER_FONTS);
        let scans = roots.iter().position(|root| *root == added);
        assert!(fonts.is_some() && fonts < scans, "the font libraries sit with the built-in ones, above the added library: {roots:?}");
        assert!(rule_before(0, fonts.and_then(|index| roots.get(index)), &added), "a rule parts the added libraries from the built-in ones");
    }
}
