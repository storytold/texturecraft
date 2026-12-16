//! File > Import resources...: a window to collect files, set what each is for, and import them
//! together. Images become project resources; saved smart materials and smart masks join Your
//! assets, other materials load as smart materials and MaterialX documents as fill layers

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use egui::text_edit::TextEditState;
use egui::{Key, Modifiers};
use serde_json::json;

use crate::TextureCraftApp;
use crate::file_dialogs::{Bound, FileDialog};
use crate::i18n::{tr, trf};
use crate::state::{ImportResources, ImportRow, ResourceUsage};
use crate::web_files::{IMAGE_EXTS, MATERIAL_EXTS};
use crate::widgets::primary_button;
use crate::windows::MATERIALX_EXT;
use texturecraft_engine::formats::mcmat::MCMAT_EXT;
use texturecraft_engine::material_lib::SMART_MATERIAL_EXT;
use texturecraft_engine::smart_masks::SMART_MASK_EXT;
use texturecraft_engine::text_cmds::FONT_EXTENSIONS;
use texturecraft_engine::tile_set_cmds::tile_sets;

type PrefixEditors = egui::cache::FramePublisher<egui::Id, TextEditState>;

/// Width of the window
const WINDOW_WIDTH_POINTS: f32 = 640.0;
/// Height of the file list
const LIST_HEIGHT_POINTS: f32 = 300.0;
// Initial space for the title, file controls, destination and footer
const WINDOW_CHROME_HEIGHT_POINTS: f32 = 200.0;
/// Width of a row's prefix field and usage dropdown
const PREFIX_WIDTH_POINTS: f32 = 160.0;
const USAGE_WIDTH_POINTS: f32 = 110.0;
/// Width of the destination dropdown
const TARGET_WIDTH_POINTS: f32 = 190.0;
/// Keep space for the file name in a narrow row
const MIN_NAME_WIDTH_POINTS: f32 = 40.0;
const CONTROL_GAP_POINTS: f32 = 4.0;
const SECTION_GAP_POINTS: f32 = 8.0;

/// Opens the window with an empty list (an open window stays as it is)
pub(crate) fn open(app: &mut TextureCraftApp) {
    app.ui.windows.project_config = None;
    dialog_for_project(app);
}

fn dialog_for_project(app: &mut TextureCraftApp) -> &mut ImportResources {
    static NEXT_OPENING_ID: AtomicU64 = AtomicU64::new(1);

    let project = app.session.project_id;
    let dialog = &mut app.ui.windows.import_resources;
    if dialog.as_ref().is_some_and(|window| window.project != project) {
        *dialog = None;
    }

    dialog.get_or_insert_with(|| ImportResources { project, opening_id: NEXT_OPENING_ID.fetch_add(1, Ordering::Relaxed), ..ImportResources::default() })
}

/// Import an SVG file drawn at the project's resolution, true when it was; what the drawing left out is said in an error toast
pub(crate) fn import_svg(app: &mut TextureCraftApp, path: &str) -> bool {
    let Some(result) = app.run("resource.svg", json!({ "path": path })) else { return false };
    if let Some(name) = result["name"].as_str() {
        app.ui.dock.focus(crate::docking::Panel::Assets);
        app.toast(trf("Imported {name}", &[("name", &name)]), false);
    }
    for warning in result["warnings"].as_array().into_iter().flatten().filter_map(serde_json::Value::as_str) {
        app.toast(warning.to_string(), true);
    }
    true
}

/// Queue loose desktop images, announcing at most one rejection across the drop's image groups
pub(crate) fn queue_dropped_images(app: &mut TextureCraftApp, paths: Vec<PathBuf>, rejection_announced: &mut bool) {
    if paths.is_empty() {
        return;
    }

    if !app.session.project_open {
        if !*rejection_announced {
            app.toast(tr("No project is open"), true);
            app.announce_latest_toast();
            *rejection_announced = true;
        }

        return;
    }

    let window = dialog_for_project(app);
    window.filter = None;
    add_paths(window, paths, ResourceUsage::Texture);
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn announce_drop_additions(app: &mut TextureCraftApp, queue_before_drop: Option<(u64, usize)>) {
    let Some(window) = app.ui.windows.import_resources.as_ref().filter(|window| window.project == app.session.project_id) else { return };

    // A replacement dialog starts with an empty queue for this count
    let previous_row_count = queue_before_drop.filter(|(opening_id, _)| *opening_id == window.opening_id).map_or(0, |(_, row_count)| row_count);
    let message = match window.rows.len().saturating_sub(previous_row_count) {
        0 => return,
        1 => tr("Queued 1 file for import").to_owned(),
        count => trf("Queued {count} files for import", &[("count", &count)]),
    };

    app.toast(message, false);
    app.announce_latest_toast();
}

fn add_paths(window: &mut ImportResources, paths: Vec<PathBuf>, usage: ResourceUsage) {
    // For one or two paths, scanning the rows costs less than building an index
    const LINEAR_LOOKUP_LIMIT: usize = 2;
    if paths.len() <= LINEAR_LOOKUP_LIMIT {
        for path in paths {
            if !window.rows.iter().any(|row| row.path == path) {
                push_row(window, path, usage);
            }
        }

        return;
    }

    // The index borrows paths so the new rows can take ownership without cloning them
    let mut seen_paths: HashSet<_> = window.rows.iter().map(|row| row.path.as_path()).collect();
    let new_path_flags: Vec<_> = paths.iter().map(|path| seen_paths.insert(path.as_path())).collect();
    drop(seen_paths);

    let new_paths: Vec<_> = paths.into_iter().zip(new_path_flags).filter_map(|(path, is_new)| is_new.then_some(path)).collect();
    window.rows.reserve(new_paths.len());
    for path in new_paths {
        push_row(window, path, usage);
    }
}

fn push_row(window: &mut ImportResources, path: PathBuf, usage: ResourceUsage) {
    window.rows.push(ImportRow { id: window.next_row, path, prefix: String::new(), usage, checked: false, problem: None });
    window.next_row += 1;
}

/// The keys of the open window: Escape closes it, Enter imports unless a text field or button had
/// the keyboard. An open dropdown takes both first.
pub(crate) fn keys_in(app: &mut TextureCraftApp, input: &mut egui::InputState, nothing_focused: bool, popup_open: bool) {
    if popup_open || app.pbr_import.is_some() {
        return;
    }

    let escape = input.consume_key(Modifiers::NONE, Key::Escape);
    let enter = input.consume_key(Modifiers::NONE, Key::Enter);
    if escape {
        app.ui.windows.import_resources = None;
    } else if enter
        && nothing_focused
        && let Some(window) = app.ui.windows.import_resources.as_mut()
    {
        window.confirm = true;
    }
}

fn extension_of(row: &ImportRow) -> Option<&str> {
    row.path.extension().and_then(|extension| extension.to_str())
}

/// Whether a file of `extension` holds a material or a smart mask (`MATERIAL_EXTS`, `.mcraft` packages among them, or `.tcmask`): read when imported, never as a picture
fn is_material_or_mask_extension(extension: &str) -> bool {
    MATERIAL_EXTS.iter().any(|material_extension| extension.eq_ignore_ascii_case(material_extension)) || extension.eq_ignore_ascii_case(SMART_MASK_EXT)
}

/// Whether a file of `extension` is a saved smart material or smart mask, which goes into the user library
fn is_library_extension(extension: &str) -> bool {
    [SMART_MATERIAL_EXT, MCMAT_EXT, SMART_MASK_EXT].iter().any(|library_extension| extension.eq_ignore_ascii_case(library_extension))
}

/// Whether a file of `extension` is a font file, which Import resources copies into the user's fonts
fn is_font_extension(extension: &str) -> bool {
    FONT_EXTENSIONS.iter().any(|font_extension| extension.eq_ignore_ascii_case(font_extension))
}

/// Whether the file is a material (a smart material or a MaterialX document), a font or an SVG file, so it has no usage or prefix and is not read as a picture
fn is_not_picture(row: &ImportRow) -> bool {
    extension_of(row).is_some_and(|extension| {
        extension.eq_ignore_ascii_case(MATERIALX_EXT) || is_material_or_mask_extension(extension) || is_font_extension(extension) || is_svg_extension(extension)
    })
}

fn is_svg_extension(extension: &str) -> bool {
    crate::web_files::SVG_EXTS.iter().any(|svg_extension| extension.eq_ignore_ascii_case(svg_extension))
}

/// Why a file that is not a picture has no prefix, worded for its kind
fn keeps_name_reason(row: &ImportRow) -> &'static str {
    let extension = extension_of(row).unwrap_or_default();
    if is_svg_extension(extension) {
        tr("SVG drawings keep their file's name")
    } else if is_font_extension(extension) {
        tr("Fonts keep their family name")
    } else {
        tr("Materials keep their own name")
    }
}

fn file_name(row: &ImportRow) -> String {
    row.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| row.path.display().to_string())
}

/// A click on row `id` of the `visible` rows: plain selects only it, Ctrl toggles it, Shift
/// selects from the anchor to it
fn click_row(window: &mut ImportResources, visible: &[u64], id: u64, modifiers: Modifiers) {
    let ctrl = modifiers.command || modifiers.ctrl;
    let from = window.anchor.and_then(|anchor| visible.iter().position(|v| *v == anchor));
    let to = visible.iter().position(|v| *v == id);

    match (modifiers.shift, from, to) {
        (true, Some(from), Some(to)) => {
            let range: BTreeSet<u64> = visible[from.min(to)..=from.max(to)].iter().copied().collect();
            if ctrl {
                window.selected.extend(range);
            } else {
                window.selected = range;
            }
        }
        _ if ctrl => {
            if !window.selected.remove(&id) {
                window.selected.insert(id);
            }
            window.anchor = Some(id);
        }
        _ => {
            window.selected = BTreeSet::from([id]);
            window.anchor = Some(id);
        }
    }
}

/// The row's prefix field; `keeps_name` says why a row that keeps its own name has none
fn show_prefix(ui: &mut egui::Ui, opening_id: u64, row: &mut ImportRow, keeps_name: Option<&str>) {
    let problem = row.problem.clone();

    // Keep prefix focus with the row when the filter changes its position
    let id = egui::Id::unique(("import_resource_prefix", opening_id, row.id));
    if let Some(state) = ui.memory_mut(|memory| memory.caches.cache::<PrefixEditors>().get(&id).cloned()) {
        state.store(ui.ctx(), id);
    }

    // A row that keeps its name shows no prefix; the one typed is kept for when it can take one again
    let mut no_prefix = String::new();
    let text = if keeps_name.is_some() { &mut no_prefix } else { &mut row.prefix };
    let prefix = ui.add_enabled(keeps_name.is_none() && problem.is_none(), |ui: &mut egui::Ui| {
        let output = egui::TextEdit::singleline(text).id(id).hint_text(tr("Optional prefix/path...")).desired_width(PREFIX_WIDTH_POINTS).show(ui);

        // Keep cursor and undo state only while the prefix field is drawn
        ui.memory_mut(|memory| {
            memory.data.remove::<TextEditState>(id);
            memory.caches.cache::<PrefixEditors>().set(id, output.state);
        });
        output.response.response
    });

    if let Some(problem) = problem {
        prefix.on_disabled_hover_text(problem);
    } else if let Some(reason) = keeps_name {
        prefix.on_disabled_hover_text(reason);
    } else {
        prefix.on_hover_text(tr(
            "Put in front of the resource's name (characters other than letters, digits and _ . - become _); with a / (metal/rust) it is the folder the image is filed under in the Assets panel",
        ));
    }
}

/// A UV tile set among the rows: its name and its rows' ids, tile 1001's first
struct TileGroup {
    name: String,
    rows: Vec<u64>,
}

/// The UV tile sets among the picture rows that read
fn tile_groups(window: &ImportResources) -> Vec<TileGroup> {
    let rows: Vec<&ImportRow> = window.rows.iter().filter(|row| row.problem.is_none() && !is_not_picture(row)).collect();
    let names: Vec<String> = rows.iter().map(|row| file_name(row)).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    tile_sets(&names).into_iter().map(|set| TileGroup { name: set.name, rows: set.tiles.values().map(|index| rows[*index].id).collect() }).collect()
}

/// Import each UV tile set of the window as one; returns the ids of the rows imported
fn import_tile_groups(app: &mut TextureCraftApp, window: &ImportResources, groups: &[TileGroup]) -> HashSet<u64> {
    let mut imported = HashSet::new();
    for group in groups {
        let files: Vec<_> = window.rows.iter().filter(|row| group.rows.contains(&row.id)).map(|row| json!({ "path": row.path.to_string_lossy() })).collect();
        let Some(result) = app.run("resource.importTiles", json!({ "files": files })) else { continue };

        let name = result["name"].as_str().unwrap_or(&group.name);
        app.toast(trf("Imported {name} ({count} UV tiles)", &[("name", &name), ("count", &group.rows.len())]), false);
        imported.extend(group.rows.iter().copied());
    }
    imported
}

pub(crate) fn show(app: &mut TextureCraftApp, ctx: &egui::Context) {
    // Let the active form finish before showing images queued by an external drop
    if app.pbr_import.is_some() || app.ui.windows.project_config.is_some() {
        return;
    }

    let Some(mut window) = app.ui.windows.import_resources.take() else { return };

    // Files chosen for another project cannot be imported here
    if window.project != app.session.project_id {
        return;
    }

    crate::import_check::check_new_rows(&mut window, ctx, is_not_picture);

    // A filter whose rows are gone shows everything again
    if window.filter.is_some_and(|usage| !window.rows.iter().any(|row| row.usage == usage)) {
        window.filter = None;
    }

    // A set shows as the row of its tile 1001, the others hide under it
    let found_tile_sets = tile_groups(&window);
    let groups = if window.keep_tiles_separate { &[][..] } else { &found_tile_sets[..] };
    let set_heads: HashMap<u64, (&str, usize)> =
        groups.iter().filter_map(|group| Some((*group.rows.first()?, (group.name.as_str(), group.rows.len())))).collect();
    let set_tails: HashSet<u64> = groups.iter().flat_map(|group| group.rows.iter().skip(1).copied()).collect();

    let mut open = true;
    let (mut import, mut cancel, mut add) = (std::mem::take(&mut window.confirm), false, false);
    let mut remove = false;

    crate::windows::dialog(ctx, crate::windows::IMPORT_RESOURCES_DIALOG_ID, tr("Import Resources"), &mut open)
        .configure(|window| window.default_size(egui::vec2(WINDOW_WIDTH_POINTS, LIST_HEIGHT_POINTS + WINDOW_CHROME_HEIGHT_POINTS)))
        .show(ctx, |ui| {
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        cancel = ui.button(tr("Cancel")).clicked();
                        import |= ui.add_enabled(app.session.project_open && !window.rows.is_empty(), primary_button(ui, tr("Import"))).clicked();
                    });
                });
                ui.add_space(CONTROL_GAP_POINTS);
                if !app.session.project_open {
                    ui.label(tr("Open a project to import resources. Importing into the asset library is not available yet."));
                }

                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("import_target").width(TARGET_WIDTH_POINTS).selected_text(tr("Open project")).show_ui(ui, |ui| {
                            if ui.selectable_label(true, tr("Open project")).clicked() {
                                ui.close();
                            }

                            ui.add_enabled(false, egui::Button::selectable(false, tr("Asset library"))).on_disabled_hover_text(tr("Not available yet"));
                        });
                        ui.label(tr("Destination"));
                    });
                });
                ui.add_space(SECTION_GAP_POINTS);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(tr("Choose files and assign their roles"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_enabled_ui(!window.selected.is_empty(), |ui| {
                                remove = ui.button(tr("Remove selected resources")).clicked();
                            });
                            add = ui.button(tr("Add resources")).clicked();
                        });
                    });
                    ui.add_space(CONTROL_GAP_POINTS);
                    if !found_tile_sets.is_empty() {
                        ui.checkbox(&mut window.keep_tiles_separate, tr("Keep UV tiles as separate images"))
                            .on_hover_text(tr("Files named like wood.1001.png, wood.1002.png import as one set, which a fill reads one UV tile at a time"));
                        ui.add_space(CONTROL_GAP_POINTS);
                    }

                    let all_label = trf("All files ({count})", &[("count", &window.rows.len())]);
                    let filter_text = match window.filter {
                        None => all_label.clone(),
                        Some(usage) => {
                            trf("{usage} ({count})", &[("usage", &usage.name()), ("count", &window.rows.iter().filter(|row| row.usage == usage).count())])
                        }
                    };
                    egui::ComboBox::from_id_salt("import_filter").width(ui.available_width()).selected_text(filter_text).show_ui(ui, |ui| {
                        if ui.selectable_label(window.filter.is_none(), &all_label).clicked() {
                            window.filter = None;
                        }

                        // Only usages some row has, so the list is never empty by filter
                        for usage in ResourceUsage::ALL {
                            let count = window.rows.iter().filter(|row| row.usage == usage).count();
                            if count > 0 && ui.selectable_label(window.filter == Some(usage), format!("{} ({count})", usage.name())).clicked() {
                                window.filter = Some(usage);
                            }
                        }
                    });
                    ui.add_space(CONTROL_GAP_POINTS);

                    let filter = window.filter;
                    let visible = |row: &ImportRow| filter.is_none_or(|usage| row.usage == usage);
                    let modifiers = ui.input(|i| i.modifiers);
                    let mut clicked_row = None;
                    let mut selected_usage = None;

                    let list_height = ui.available_height().max(0.0);
                    egui::ScrollArea::both().min_scrolled_width(0.0).min_scrolled_height(0.0).max_height(list_height).auto_shrink([false, false]).show(
                        ui,
                        |ui| {
                            for row in window.rows.iter_mut().filter(|row| visible(row) && !set_tails.contains(&row.id)) {
                                let tile_set = set_heads.get(&row.id).copied();
                                let not_picture = is_not_picture(row);
                                let no_usage = not_picture || tile_set.is_some();
                                let keeps_name = if tile_set.is_some() {
                                    Some(tr("A set of UV tiles keeps its files' shared name"))
                                } else {
                                    not_picture.then(|| keeps_name_reason(row))
                                };
                                let selected = window.selected.contains(&row.id);

                                ui.horizontal(|ui| {
                                    let tokens = crate::theme::Tokens::get(ui.ctx());
                                    let name_width = (ui.available_width() - PREFIX_WIDTH_POINTS - USAGE_WIDTH_POINTS - 2.0 * ui.spacing().item_spacing.x)
                                        .max(MIN_NAME_WIDTH_POINTS);
                                    let shown_name = match tile_set {
                                        Some((name, count)) => trf("{name} ({count} UV tiles)", &[("name", &name), ("count", &count)]),
                                        None => file_name(row),
                                    };
                                    let label = crate::import_check::row_label(row, shown_name.clone(), &tokens, ui.style());
                                    let name = ui.add_sized([name_width, ui.spacing().interact_size.y], egui::Button::selectable(selected, label).truncate());
                                    if let Some(problem) = &row.problem {
                                        // Read out by its file name, not the warning sign drawn before it
                                        name.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &shown_name));
                                        ui.ctx().accesskit_node_builder(name.id, |node| node.set_description(problem.clone()));
                                    }
                                    if name.on_hover_text(crate::import_check::row_hover(row)).clicked() {
                                        clicked_row = Some(row.id);
                                    }

                                    show_prefix(ui, window.opening_id, row, keeps_name);

                                    let problem = row.problem.clone();
                                    ui.add_enabled_ui(!no_usage && problem.is_none(), |ui| {
                                        egui::ComboBox::from_id_salt(("import_usage", row.id))
                                            .width(USAGE_WIDTH_POINTS)
                                            .selected_text(if tile_set.is_some() { ResourceUsage::Texture.name() } else { row.usage.name() })
                                            .show_ui(ui, |ui| {
                                                for usage in ResourceUsage::ALL {
                                                    let available = usage.available();
                                                    let item = ui.add_enabled(available, egui::Button::selectable(row.usage == usage, usage.name()));
                                                    if !available {
                                                        item.on_disabled_hover_text(tr("Not available yet"));
                                                    } else if item.clicked() {
                                                        if selected && window.selected.len() > 1 {
                                                            selected_usage = Some(usage);
                                                        } else {
                                                            row.usage = usage;
                                                        }

                                                        ui.close();
                                                    }
                                                }
                                            });
                                    })
                                    .response
                                    .on_disabled_hover_text(problem.as_deref().unwrap_or(if tile_set.is_some() {
                                        tr("UV tiles import as textures")
                                    } else {
                                        tr("Materials need no usage")
                                    }));
                                });
                            }
                        },
                    );

                    // Include selected rows hidden by the filter
                    if let Some(usage) = selected_usage {
                        for row in &mut window.rows {
                            if window.selected.contains(&row.id) && !is_not_picture(row) {
                                row.usage = usage;
                            }
                        }
                    }

                    if let Some(id) = clicked_row {
                        // The hidden tiles of a set are not in the range: a set goes as a whole, by its row
                        let visible: Vec<u64> = if modifiers.shift {
                            window.rows.iter().filter(|row| visible(row) && !set_tails.contains(&row.id)).map(|row| row.id).collect()
                        } else {
                            Vec::new()
                        };
                        click_row(&mut window, &visible, id, modifiers);
                    }
                });
            });
        });

    if cancel || !open {
        return;
    }

    if remove {
        // A selected set takes its hidden tiles with it
        let set_rows: Vec<u64> =
            groups.iter().filter(|group| group.rows.first().is_some_and(|head| window.selected.contains(head))).flat_map(|group| group.rows.clone()).collect();
        window.selected.extend(set_rows);
        window.rows.retain(|row| !window.selected.contains(&row.id));
        window.selected.clear();
        window.anchor = None;
    }

    if add {
        let mut extensions: Vec<&str> = IMAGE_EXTS.to_vec();
        extensions.extend_from_slice(MATERIAL_EXTS);
        extensions.extend([SMART_MASK_EXT, MATERIALX_EXT]);
        extensions.extend(FONT_EXTENSIONS);
        extensions.extend(crate::web_files::SVG_EXTS);
        let opening_id = window.opening_id;
        app.ask_file(FileDialog::open_many().filter(tr("Resources"), &extensions), Bound::Project, move |app, paths| {
            let Some(stored) = app.ui.windows.import_resources.as_mut().filter(|stored| stored.opening_id == opening_id) else { return };

            add_paths(stored, paths, ResourceUsage::Undefined);
        });
    }

    if import && app.session.project_open && !window.rows.is_empty() {
        crate::import_check::log_skipped(&mut app.session.log, &window.rows, file_name);
        if window.rows.iter().all(|row| row.problem.is_some()) {
            // The window closes with no row left, so the toast says it and opens the Log with the reasons
            app.toast(format!("{} {}", tr("None of the files could be imported."), tr("Failures are listed in the Log.")), true);
            if let Some(toast) = app.toasts.last_mut() {
                toast.show_log = true;
            }
        }

        let groups = if window.keep_tiles_separate { Vec::new() } else { tile_groups(&window) };
        let in_set: HashSet<u64> = groups.iter().flat_map(|group| group.rows.iter().copied()).collect();
        let imported = import_tile_groups(app, &window, &groups);
        window.rows.retain(|row| if in_set.contains(&row.id) { !imported.contains(&row.id) } else { row.problem.is_none() && !import_row(app, row) });
        if window.rows.is_empty() {
            app.ui.dock.focus(crate::docking::Panel::Assets);
            return;
        }

        window.selected.clear();
        window.anchor = None;
    }

    // File picker answers run between frames after the dialog state is restored
    app.ui.windows.import_resources = Some(window);
}

/// Returns true once the resource has been imported or a linked material cook has been queued.
fn import_row(app: &mut TextureCraftApp, row: &ImportRow) -> bool {
    let Some(path) = row.path.to_str() else {
        app.toast(trf("Could not import a path that is not UTF-8: {path}", &[("path", &row.path.display())]), true);
        return false;
    };

    if let Some(extension) = extension_of(row) {
        if extension.eq_ignore_ascii_case(MATERIALX_EXT) {
            return crate::windows::import_materialx(app, path);
        }

        if is_library_extension(extension) {
            let (dir, library) = crate::save_library(&app.ui.prefs);
            let Some(result) = app.run("library.add", json!({ "path": path, "dir": dir.display().to_string() })) else { return false };
            app.library = None;
            let name = result["name"].as_str().unwrap_or_default();
            app.toast(trf("Added {name} to {library}", &[("name", &name), ("library", &library)]), false);
            return true;
        }

        // The library takes saved smart materials and masks above, so what is left here is a `.mcraft` package, loaded onto a layer
        if is_material_or_mask_extension(extension) {
            return app.run("material.load", json!({ "path": path })).is_some();
        }

        // A font goes into the user's fonts, listed under User fonts and usable by text images
        if is_font_extension(extension) {
            let (_, user_folders) = texturecraft_engine::formats::fonts::font_folders();
            let Some(dir) = user_folders.first() else {
                app.toast(tr("This computer has no folder for your own fonts"), true);
                return false;
            };

            let Some(result) = app.run("text.font.import", json!({ "path": path, "dir": dir.display().to_string() })) else { return false };
            app.library_files.rescan();
            // The Font lists read the fonts again, with this one
            app.ui.text.fonts.clear();
            let name = result["families"].get(0).and_then(serde_json::Value::as_str).unwrap_or_default();
            app.toast(trf("Added {name} to User fonts", &[("name", &name)]), false);
            return true;
        }

        // An SVG file is drawn at the project's resolution; its menu in Assets changes how
        if is_svg_extension(extension) {
            return import_svg(app, path);
        }
    }

    let Some(result) = app.run("resource.import", json!({ "path": path, "prefix": row.prefix })) else { return false };

    let name = result["name"].as_str().unwrap_or_default();
    app.toast(trf("Imported {name}", &[("name", &name)]), false);

    match row.usage {
        ResourceUsage::Environment => crate::web_files::use_environment(app, name),
        ResourceUsage::Alpha => {
            if app.run("tool.brush", json!({ "alpha": { "image": name } })).is_some() {
                app.toast(trf("Brush alpha: {name}", &[("name", &name)]), false);
            }
        }
        ResourceUsage::Undefined | ResourceUsage::Texture | ResourceUsage::ColorLut | ResourceUsage::PostFx => {}
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: Modifiers = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
    const SHIFT: Modifiers = Modifiers { shift: true, ..Modifiers::NONE };

    fn selected(window: &ImportResources) -> Vec<u64> {
        window.selected.iter().copied().collect()
    }

    #[test]
    fn a_plain_click_selects_one_row() {
        let mut window = ImportResources::default();
        click_row(&mut window, &[1, 2, 3], 1, Modifiers::NONE);
        click_row(&mut window, &[1, 2, 3], 3, Modifiers::NONE);

        assert_eq!(selected(&window), [3]);
    }

    #[test]
    fn ctrl_toggles_rows() {
        let mut window = ImportResources::default();
        click_row(&mut window, &[1, 2, 3], 1, CTRL);
        click_row(&mut window, &[1, 2, 3], 3, CTRL);
        assert_eq!(selected(&window), [1, 3]);

        click_row(&mut window, &[1, 2, 3], 1, CTRL);
        assert_eq!(selected(&window), [3]);
    }

    #[test]
    fn shift_selects_from_the_anchor_in_either_direction() {
        let mut window = ImportResources::default();
        click_row(&mut window, &[1, 2, 3, 4], 2, Modifiers::NONE);
        click_row(&mut window, &[1, 2, 3, 4], 4, SHIFT);
        assert_eq!(selected(&window), [2, 3, 4]);

        click_row(&mut window, &[1, 2, 3, 4], 1, SHIFT);
        assert_eq!(selected(&window), [1, 2]);
    }
}
