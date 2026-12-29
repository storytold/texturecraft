//! An asset tile's right-click menu: what the asset is (name, usages, path, category), then what can be done with it; the Name of an asset the user owns is a field that renames it

use std::cell::RefCell;
use std::path::PathBuf;

use craft::behavior::Proposal;
use craft::ui::contract::{Bind, Gap, LeastHeight, LeastWidth, Pad, PadEdges, Props as _, Show, ShowContainer as _, Sizing};
use craft::ui::display::{Divider, Elide, Text};
use craft::ui::layout::RowAlign;
use craft::ui::layout_components::Row;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::primitives::Span;
use craft::ui::text::TextField;
use egui::Ui;
use serde_json::json;
use unicode_segmentation::UnicodeSegmentation;

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::shelf_entry::{LIBRARIES, ShelfEntry, ShelfKey};

/// The category's place in an asset's path: after the library and the type's folder
const CATEGORY_PART: usize = 2;

/// Minimum height of a read-only information row, matching the reference menu.
const INFO_ROW_HEIGHT: f32 = 24.0;

/// Maximum width of an asset information value, in points.
const MAX_INFO_VALUE_WIDTH: u16 = 220;

/// What a row of the menu asks for; `apply` runs it once the browser has been shown.
pub(crate) enum MenuAction {
    /// The Name field committed this name.
    Rename(String),
    /// Reload the image from its file.
    Reload,
    /// Delete the image or the saved brush.
    Delete,
    /// Export the image or the saved brush to a file.
    Export,
    /// Replace the saved brush with the current brush.
    Replace,
    /// Pick a picture to show on the tile.
    SetCustom,
    /// Show the asset's own thumbnail again.
    RemoveCustom,
    /// Show this folder in the file manager.
    ShowIn(PathBuf),
    /// Add the asset to the favorites or take it out.
    Favorite,
    /// Add the image as a decal at the view's center.
    AddDecal,
}

/// The tile entry `key` names.
fn entry_of(app: &TextureCraftApp, key: &ShelfKey) -> Option<ShelfEntry> {
    ShelfEntry::all(app).into_iter().find(|entry| entry.identity() == key.identity())
}

/// One row that records `action` when run.
fn row(ui: &mut Ui, ran: &RefCell<Vec<MenuAction>>, label: &'static str, action: MenuAction) {
    if MenuItem::new(label).show(ui).ran {
        ran.borrow_mut().push(action);
    }
}

/// The name of an asset the user owns, whose Name row is a field.
fn owned_name(entry: &ShelfEntry) -> Option<&str> {
    match entry {
        ShelfEntry::SavedBrush { name, .. } | ShelfEntry::Image(name) => Some(name),
        _ => None,
    }
}

/// Keep equal amounts of the start and end of a long path, measured in the displayed type.
fn balanced_path(path: &str, width: f32, measure: impl Fn(&str) -> f32) -> String {
    if measure(path) <= width {
        return path.to_owned();
    }
    let ellipsis = "…";
    if measure(ellipsis) > width {
        return String::new();
    }

    let boundaries: Vec<_> = path.grapheme_indices(true).map(|(offset, _)| offset).chain(std::iter::once(path.len())).collect();
    let count = boundaries.len() - 1;
    let mut start = 1;
    let mut end = count;
    let mut shown = ellipsis.to_owned();
    while start < end {
        let kept = start + (end - start) / 2;
        let prefix = &path[..boundaries[kept.div_ceil(2)]];
        let suffix = &path[boundaries[count - kept / 2]..];
        let candidate = format!("{prefix}{ellipsis}{suffix}");
        if measure(&candidate) <= width {
            shown = candidate;
            start = kept + 1;
        } else {
            end = kept;
        }
    }
    shown
}

/// Paint the shortened path in its reserved value cell and expose the full path to accessibility.
fn show_path(ui: &mut Ui, path: &str) {
    // The ideal sample measures one line, in the same type as the painted path
    let text_width = |ui: &Ui, text: &str| Text::new("").sample(text.to_owned()).measure_in(ui, Proposal::Ideal).x;
    let width = ui.available_size_before_wrap().x.clamp(0.0, f32::from(MAX_INFO_VALUE_WIDTH)).min(text_width(ui, path));
    let (_, rect) = ui.allocate_space(egui::vec2(width, INFO_ROW_HEIGHT));
    let visible = balanced_path(path, rect.width(), |text| text_width(ui, text));
    Text::styled(vec![Span::new(visible)]).label(path.to_owned()).show_at(ui, rect);
}

/// The row menu of the tile `key`: the info block, then the rows that act on the asset, recording what was picked in `ran`.
pub(crate) fn body(app: &TextureCraftApp, ui: &mut Ui, key: &ShelfKey, ran: &RefCell<Vec<MenuAction>>) {
    let Some(entry) = entry_of(app, key) else { return };

    let info = info_rows(&entry);
    let mut shown = info.as_slice();
    if let Some(name) = owned_name(&entry)
        && let Some((_, rest)) = info.split_first()
    {
        shown = rest;
        let field = TextField::new(tr("Name"), Bind::given(name.to_owned()));
        if let Some(out) = Menu::field_row(ui, tr("Name"), field)
            && let Some(typed) = out.events.committed()
        {
            let typed = typed.trim();
            if !typed.is_empty() && typed != name {
                ran.borrow_mut().push(MenuAction::Rename(typed.to_owned()));
            }
        }
    }
    let label_sample = shown
        .iter()
        .map(|(label, _)| (*label, Text::new(*label).measure_in(ui, Proposal::Ideal).x))
        .max_by(|(_, left), (_, right)| left.total_cmp(right))
        .map_or("", |(label, _)| label);
    for (label, value) in shown {
        Row::new()
            .fill_width()
            .least_height(LeastHeight::Points(INFO_ROW_HEIGHT))
            .gap(Gap::Section)
            .pad(Pad::Control)
            .pad_edges(PadEdges::Inline)
            .align(RowAlign::Start)
            .show(ui, |ui, _| {
                let _ = Text::new(*label).sample(label_sample).show(ui);
                if *label == tr("Path") {
                    show_path(ui, value);
                } else {
                    let _ = Text::new(value.clone()).elide(Elide::End).sizing(Sizing::RoleWidthAtMost(LeastWidth::Points(MAX_INFO_VALUE_WIDTH))).show(ui);
                }
            });
    }
    let _ = Divider::horizontal().show(ui);

    match &entry {
        ShelfEntry::Image(name) => {
            let reload = MenuItem::new(tr("Reload"));
            let reload = if app.session.doc.project.resource_sources.contains_key(name) {
                reload
            } else {
                reload.disabled_reason(tr("Not imported from a file: no file to reload from"))
            };
            if reload.show(ui).ran {
                ran.borrow_mut().push(MenuAction::Reload);
            }
            row(ui, ran, tr("Delete"), MenuAction::Delete);
            let _ = Divider::horizontal().show(ui);
            row(ui, ran, tr("Export resource..."), MenuAction::Export);
        }
        ShelfEntry::SavedBrush { .. } => {
            row(ui, ran, tr("Replace with the current brush"), MenuAction::Replace);
            row(ui, ran, tr("Delete"), MenuAction::Delete);
            let _ = Divider::horizontal().show(ui);
            row(ui, ran, tr("Export resource..."), MenuAction::Export);
        }
        _ => {
            MenuItem::new(tr("Export resource...")).disabled_reason(tr("Built-in assets have no file to export")).show(ui);
        }
    }

    row(ui, ran, tr("Set custom preview..."), MenuAction::SetCustom);
    if crate::shelf_custom_preview::file_for(&app.ui.shelf_custom_previews, &entry).is_some() {
        row(ui, ran, tr("Remove custom preview"), MenuAction::RemoveCustom);
    }

    // PLAN: `Menu::submenu_row_enabled` has no disabled reason, so a greyed Show in does not say why
    let folder = asset_folder(app, &entry);
    Menu::submenu_row_enabled(ui, tr("Show in"), folder.is_some(), |ui, _| {
        if let Some(folder) = &folder {
            row(ui, ran, show_in_folder_label(), MenuAction::ShowIn(folder.clone()));
        }
    });
    row(ui, ran, favorite_label(app, &entry), MenuAction::Favorite);

    if matches!(entry, ShelfEntry::Image(_)) {
        let _ = Divider::horizontal().show(ui);
        row(ui, ran, tr("Add as decal (view center)"), MenuAction::AddDecal);
    }

    let _ = Divider::horizontal().show(ui);
    let _ = MenuItem::new(tr("Close")).show(ui);
}

/// Runs what the menu of tile `key` recorded.
pub(crate) fn apply(app: &mut TextureCraftApp, ctx: &egui::Context, key: &ShelfKey, actions: Vec<MenuAction>) {
    if actions.is_empty() {
        return;
    }
    let Some(entry) = entry_of(app, key) else { return };

    for action in actions {
        match action {
            MenuAction::Rename(to) => rename(app, &entry, &to),
            MenuAction::Reload => {
                if let ShelfEntry::Image(name) = &entry {
                    crate::shelf_updates::update_from_files(app, Some(vec![name.clone()]));
                }
            }
            MenuAction::Delete => match &entry {
                ShelfEntry::Image(name) => {
                    app.run("resource.remove", json!({"name": name}));
                }
                ShelfEntry::SavedBrush { name, .. } => {
                    app.run("brush.preset.delete", json!({"name": name}));
                }
                _ => {}
            },
            MenuAction::Export => match &entry {
                ShelfEntry::Image(name) => export_image(app, name),
                ShelfEntry::SavedBrush { name, .. } => export_brush(app, name),
                _ => {}
            },
            MenuAction::Replace => {
                if let ShelfEntry::SavedBrush { name, .. } = &entry {
                    app.run("brush.preset.store", json!({"name": name, "overwrite": true}));
                }
            }
            MenuAction::SetCustom => pick_custom_preview(app, &entry),
            MenuAction::RemoveCustom => {
                crate::shelf_custom_preview::remove(&mut app.ui.shelf_custom_previews, &entry);
                app.thumbs.refresh_saved_files();
            }
            MenuAction::ShowIn(folder) => open_folder(app, ctx, &folder),
            MenuAction::Favorite => crate::shelf_favorite::toggle(&mut app.ui.shelf_favorites, &entry),
            MenuAction::AddDecal => {
                if let ShelfEntry::Image(name) = &entry {
                    app.run("layer.add.decal", json!({"image": name}));
                }
            }
        }
    }
}

/// Renames the asset the user owns, then moves its star and custom preview to the new name.
fn rename(app: &mut TextureCraftApp, entry: &ShelfEntry, to: &str) {
    let (command, name) = match entry {
        ShelfEntry::SavedBrush { name, .. } => ("brush.preset.rename", name),
        ShelfEntry::Image(name) => ("resource.rename", name),
        _ => return,
    };
    if let Some(result) = app.run(command, json!({"name": name, "to": to}))
        && let Some(new_name) = result["name"].as_str()
    {
        keep_star_and_preview(app, entry, new_name);
    }
}

/// Moves the favorite star and custom preview of `entry`, just renamed to `new_name`, to its new identity
fn keep_star_and_preview(app: &mut TextureCraftApp, entry: &ShelfEntry, new_name: &str) {
    let (kind, old_id) = entry.identity();
    let new_id = match entry {
        ShelfEntry::SavedBrush { .. } => app
            .session
            .brush_presets
            .list
            .iter()
            .find(|preset| preset.name == new_name)
            .map(|preset| preset.file.as_ref().and_then(|file| file.to_str()).unwrap_or(&preset.name).to_owned()),
        _ => Some(new_name.to_owned()),
    };
    let Some(new_id) = new_id else { return };

    let ui = &mut app.ui;
    let favorites = ui.shelf_favorites.iter_mut().map(|favorite| (&favorite.kind, &mut favorite.id));
    let previews = ui.shelf_custom_previews.iter_mut().map(|preview| (&preview.kind, &mut preview.id));
    for (_, id) in favorites.chain(previews).filter(|(stored_kind, id)| *stored_kind == kind && *id == old_id) {
        id.clone_from(&new_id);
    }
}

/// The info block's label and value rows: rows only where the asset has the data
fn info_rows(entry: &ShelfEntry) -> Vec<(&'static str, String)> {
    let path = entry.path();
    let shown_path: Vec<&str> = path.iter().map(|part| LIBRARIES.iter().find(|(id, _)| id == part).map_or_else(|| tr(part), |(_, name)| tr(name))).collect();
    let mut rows =
        vec![(tr("Name"), entry.label().to_string()), (tr("Usages"), tr(entry.usage()).to_string()), (tr("Path"), format!("/{}/", shown_path.join("/")))];
    if let Some(category) = path.get(CATEGORY_PART) {
        rows.push((tr("Category"), tr(category).to_string()));
    }
    rows
}

/// The row that adds the asset to the favorites, or takes a favorite out
fn favorite_label(app: &TextureCraftApp, entry: &ShelfEntry) -> &'static str {
    if crate::shelf_favorite::rank(&app.ui.shelf_favorites, entry).is_some() { tr("Remove from favorites") } else { tr("Add to favorites") }
}

/// The folder of the asset's file, when it is on this computer
fn asset_folder(app: &TextureCraftApp, entry: &ShelfEntry) -> Option<PathBuf> {
    let file = match entry {
        ShelfEntry::SavedBrush { name, .. } => app.session.brush_presets.file_for(name),
        ShelfEntry::Image(name) => app.session.doc.project.resource_sources.get(name).map(|source| PathBuf::from(&source.path)),
        _ => None,
    };
    file.as_deref().and_then(std::path::Path::parent).filter(|folder| folder.is_dir()).map(std::path::Path::to_path_buf)
}

/// The file manager's own name for showing a file in it
fn show_in_folder_label() -> &'static str {
    if cfg!(target_os = "windows") {
        tr("Show in Explorer...")
    } else if cfg!(target_os = "macos") {
        tr("Show in Finder...")
    } else {
        tr("Show in file manager...")
    }
}

/// Asks for a picture, then shows it on `entry`'s tile
#[cfg(not(target_arch = "wasm32"))]
fn pick_custom_preview(app: &mut TextureCraftApp, entry: &ShelfEntry) {
    use crate::file_dialogs::Bound;

    let (kind, id) = entry.identity();
    let (kind, id) = (kind.to_owned(), id.to_owned());
    let request = craft::host::PickRequest::open("shelf-preview").filter(tr("Images"), crate::web_files::IMAGE_EXTS);
    app.ask_file(request, Bound::App, move |app, paths| {
        let Some(file) = paths.into_iter().next() else { return };
        if image::image_dimensions(&file).is_err() {
            app.toast(crate::i18n::trf("Could not read {file} as a picture", &[("file", &file.display())]), true);
            return;
        }

        crate::shelf_custom_preview::set(&mut app.ui.shelf_custom_previews, kind, id, file);
        app.thumbs.refresh_saved_files();
    });
}

#[cfg(target_arch = "wasm32")]
fn pick_custom_preview(app: &mut TextureCraftApp, _: &ShelfEntry) {
    app.toast(tr("Custom previews need the desktop app"), true);
}

#[cfg(not(target_arch = "wasm32"))]
fn open_folder(app: &mut TextureCraftApp, ctx: &egui::Context, folder: &std::path::Path) {
    if let Err(error) = app.reveal_in_folder(ctx, folder) {
        app.toast(crate::i18n::trf("Could not open the folder: {error}", &[("error", &error)]), true);
    }
}

#[cfg(target_arch = "wasm32")]
fn open_folder(app: &mut TextureCraftApp, _: &egui::Context, _: &std::path::Path) {
    app.toast(tr("Showing files needs the desktop app"), true);
}

/// Asks where to save image resource `name`, then writes it there as imported
#[cfg(not(target_arch = "wasm32"))]
fn export_image(app: &mut TextureCraftApp, name: &str) {
    use crate::file_dialogs::Bound;

    let extension = std::path::Path::new(name).extension().and_then(|extension| extension.to_str()).unwrap_or_default().to_owned();
    let name = name.to_owned();
    let request = craft::host::PickRequest::save("export").filter(tr("Image"), &[extension.as_str()]).file_name(&name);
    app.ask_file(request, Bound::Project, move |app, paths| {
        if let Some(path) = paths.first() {
            app.run("resource.export", json!({"name": name, "path": path.to_string_lossy()}));
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn export_image(app: &mut TextureCraftApp, _: &str) {
    app.toast(tr("Exporting resources needs the desktop app"), true);
}

/// Asks where to save saved brush `name`, then writes it there as a brush preset file
#[cfg(not(target_arch = "wasm32"))]
fn export_brush(app: &mut TextureCraftApp, name: &str) {
    use crate::file_dialogs::Bound;
    use texturecraft_engine::brush_preset_cmds::BRUSH_EXT;

    let name = name.to_owned();
    let request = craft::host::PickRequest::save("export").filter(tr("Brush preset"), &[BRUSH_EXT]).file_name(format!("{name}.{BRUSH_EXT}"));
    app.ask_file(request, Bound::App, move |app, paths| {
        if let Some(path) = paths.first() {
            app.run("brush.preset.export", json!({"name": name, "path": path.to_string_lossy()}));
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn export_brush(app: &mut TextureCraftApp, _: &str) {
    app.toast(tr("Exporting resources needs the desktop app"), true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_elision_keeps_both_ends_at_grapheme_boundaries() {
        let path = "/cafe\u{301}/👩‍🎨/石材/";
        let measure = |text: &str| text.graphemes(true).count() as f32;
        assert_eq!(balanced_path(path, measure(path), measure), path);
        assert_eq!(balanced_path(path, 9.0, measure), "/caf…/石材/");
        assert_eq!(balanced_path(path, 10.0, measure), "/cafe\u{301}…/石材/");
        assert_eq!(balanced_path(path, 0.0, measure), "");
    }
}
