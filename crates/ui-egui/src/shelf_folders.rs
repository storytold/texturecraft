//! The shelf's library folders ([`ShelfEntry::path`]) for the breadcrumb above the search and the Filter by path tree

use std::collections::BTreeSet;

use craft::behavior::IconId;
use craft::ui::bars::BreadcrumbBar;
use craft::ui::buttons::IconButton;
use craft::ui::contract::overlay::Trigger;
use craft::ui::contract::{Entry, PopupKind, Props as _, Show as _, ShowContainer as _};
use craft::ui::layout_components::Row;
use craft::ui::menu::Menu;
use egui::Ui;

use crate::i18n::tr;
use crate::shelf_entry::{LIBRARIES, ShelfEntry};

/// The folder paths of `entries`, each a library id then folder names
pub(crate) fn paths<'a>(entries: impl IntoIterator<Item = &'a ShelfEntry>) -> Vec<Vec<String>> {
    let unique_paths: BTreeSet<Vec<&str>> = entries.into_iter().map(ShelfEntry::path).collect();

    unique_paths.into_iter().map(|segments| segments.into_iter().map(str::to_string).collect()).collect()
}

/// `paths` and every library, even one with nothing in it (the picker always lists them all)
pub(crate) fn with_every_library(mut paths: Vec<Vec<String>>) -> Vec<Vec<String>> {
    paths.extend(LIBRARIES.iter().map(|(id, _)| vec![id.to_string()]));
    paths.sort();
    paths.dedup();
    paths
}

/// The folders right below `prefix` (libraries in their usual order, folders by name)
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
        children.sort_by_key(|library| LIBRARIES.iter().position(|(id, _)| id == library));
    }
    children
}

/// A folder's shown name: libraries by their name, folders (type and category names) translated
pub(crate) fn name(level: usize, segment: &str) -> &str {
    match LIBRARIES.iter().find(|(id, _)| *id == segment) {
        Some((_, library)) if level == 0 => tr(library),
        _ => tr(segment),
    }
}

/// "All libraries › Library › Folder": crumb `i` is the folder `path[..i]` (crumb 0 is every library) and its menu lists the folders inside it, so a pick writes the full path of the folder it names
pub(crate) fn breadcrumb(ui: &mut Ui, paths: &[Vec<String>], path: &mut Vec<String>) {
    let crumbs: Vec<Entry<Vec<String>>> = (0..=path.len())
        .map(|level| {
            let shown = if level == 0 { tr("All libraries") } else { name(level - 1, &path[level - 1]) };
            Entry::new(path[..level].to_vec(), shown.to_owned())
        })
        .collect();
    let menus: Vec<Vec<Entry<Vec<String>>>> = (0..=path.len())
        .map(|level| {
            let mut rows = Vec::new();
            if level == 0 {
                rows.push(Entry::new(Vec::new(), tr("All libraries")).checked(path.is_empty()));
            }
            for child in children(paths, &path[..level]) {
                let full: Vec<String> = path[..level].iter().cloned().chain([child.clone()]).collect();
                rows.push(Entry::new(full, name(level, &child).to_owned()).checked(path.get(level) == Some(&child)));
            }
            rows
        })
        .collect();
    let mut library_entries = vec![Entry::new(Vec::new(), tr("All libraries")).checked(path.is_empty())];
    library_entries.extend(
        children(paths, &[]).into_iter().map(|child| Entry::new(vec![child.clone()], name(0, &child).to_owned()).checked(path.first() == Some(&child))),
    );
    let mut menus = menus;
    menus[0].clear();

    Row::new().fill_width().show(ui, |ui, _| {
        let label = tr("Browse inside All libraries");
        let button = IconButton::new(IconId::new("chevron_right")).label(label).tooltip(label).popup(PopupKind::Menu).show(ui);
        if let Some(picked) = Menu::new(tr("Library folder")).values().opened_by(&button.response, Trigger::Click).pick(ui, &library_entries).picked {
            *path = picked;
        }
        if let Some(picked) = BreadcrumbBar::with_menus(tr("Library folder"), &crumbs, &menus).show(ui).picked {
            *path = picked;
        }
    });
}
