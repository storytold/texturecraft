//! File ▸ Export textures: the Settings, Output templates and List of exports tabs. The window
//! edits `app.ui.export` live; Cancel (and closing the window) goes back to the settings it
//! opened with, Save settings keeps them.

use std::borrow::Cow;

use craft::behavior::{IconId, SelectionChange, keyed};
use craft::ui::contract::{Bind, CollectionEvent, LeastWidth, Props as _, SaveKey, Show as _, ShowCollection as _, ShowContainer as _};
use craft::ui::dialog::Dialog;
use craft::ui::display::{Divider, Progress, Shade, Text};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::runtime::commands::CommandScope;
use craft::ui::runtime::focus::Initial;
use craft::ui::sections::{DialogRole, FooterButton};
use craft::ui::tabs::{StripEnd, Tab, TabKind, TabStrip};
use egui::Ui;
use serde_json::json;
use texturecraft_engine::formats::{ExportPreset, FileFormat};

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};
use crate::state::{ConsoleLine, ExportUi};

mod choices;
pub(crate) mod global_page;
mod inherited_settings;
pub(crate) mod job;
mod list_tab;
mod map_row;
mod params;
mod set_list;
mod set_page;
pub(crate) use set_page::set_template;
mod tree_file;

pub(crate) use choices::{depth_label, depth_options, template_groups};
use job::{export_selection, start_export};
pub(crate) use job::{logic, step};
use params::largest_set;

/// The Export window's body when it first opens, as production's window (1100 x 740); the size the user leaves it at wins
const EXPORT_BODY_SIZE: egui::Vec2 = egui::vec2(1100.0, 740.0);
pub(crate) use params::set_params;

/// The label shown for a stored template name. Custom template names pass through unchanged.
pub(super) fn template_label<'a>(session: &texturecraft_engine::Session, name: &'a str) -> &'a str {
    use texturecraft_engine::preset_cmds::unqualified_preset_name;

    let label = match unqualified_preset_name(name) {
        "Unreal Engine Subsurface Profile (Packed)" => tr("Packed maps with a scattering mask"),
        "Redshift Standard Material (separate maps)" => tr("Separate coat, sheen and scattering maps"),
        "Roblox SurfaceAppearance (separate maps)" => tr("Four maps with opacity in color"),
        "Sketchfab Metalness (separate maps)" => tr("Six maps with a negative-Y normal"),
        _ => return name,
    };

    if session.has_user_export_preset(name) { name } else { label }
}

/// The displayed block dimensions at an export width
fn scaled_block_size(width: u32, native: (u32, u32)) -> (u32, u32) {
    (width, texturecraft_engine::formats::export::scale_export_side(native.1, native.0, Some(width)))
}

/// Display both dimensions and mark the texture set's own size
fn set_size_label(size: (u32, u32), native: (u32, u32)) -> String {
    let (width, height) = size;
    if size == native { trf("{width}x{height} (Texture Set size)", &[("width", &width), ("height", &height)]) } else { format!("{width}x{height}") }
}

/// The window's tabs, in strip order; `app.ui.export.tab` stores the index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ExportTab {
    Settings,
    Templates,
    List,
}

impl ExportTab {
    const ALL: [ExportTab; 3] = [ExportTab::Settings, ExportTab::Templates, ExportTab::List];

    /// The tab a stored index names; an unknown index is Settings, as the window always drew it
    fn of(index: u8) -> ExportTab {
        match index {
            1 => ExportTab::Templates,
            2 => ExportTab::List,
            _ => ExportTab::Settings,
        }
    }

    fn index(self) -> u8 {
        match self {
            ExportTab::Settings => 0,
            ExportTab::Templates => 1,
            ExportTab::List => 2,
        }
    }

    fn label(self) -> &'static str {
        match self {
            ExportTab::Settings => tr("Settings"),
            ExportTab::Templates => tr("Output templates"),
            ExportTab::List => tr("List of exports"),
        }
    }
}

/// What a footer button does; the list given to the dialog maps `DialogOutput::picked` back to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FooterAction {
    ResetAll,
    Export,
    SaveSettings,
    Cancel,
    CancelExport,
}

/// The footer buttons for this pass, in the order given to the dialog: while an export runs only
/// Cancel Export; otherwise Reset all (Settings tab only), Export, Save settings and Cancel. A
/// template edit that does not validate holds Save and Export.
fn footer_actions(tab: ExportTab, running: bool, ticked: bool, draft_valid: bool) -> Vec<(FooterAction, FooterButton)> {
    if running {
        return vec![(FooterAction::CancelExport, FooterButton::new(tr("Cancel Export"), DialogRole::Other).stays_open(true))];
    }

    let fix_template = tr("Fix the template edit to save it");
    let mut actions = Vec::new();
    if tab == ExportTab::Settings {
        let reset = FooterButton::new(tr("Reset all"), DialogRole::Other).stays_open(true).tooltip(tr("Restore the export defaults and select every texture"));
        actions.push((FooterAction::ResetAll, reset));
    }
    let export_reason = if draft_valid { tr("Tick a texture set to export") } else { fix_template };
    let export = FooterButton::new(tr("Export"), DialogRole::Accept)
        .stays_open(true)
        .enabled(ticked && draft_valid)
        .tooltip(tr("Write the selected textures, and the extra files ticked in the settings"))
        .disabled_reason(export_reason);
    let save = FooterButton::new(tr("Save settings"), DialogRole::Other)
        .stays_open(true)
        .enabled(draft_valid)
        .tooltip(tr("Save the output folder and used custom templates with the project and close the window"))
        .disabled_reason(fix_template);
    let cancel = FooterButton::new(tr("Cancel"), DialogRole::Cancel).tooltip(tr("Close the window and go back to the settings it opened with"));
    actions.extend([(FooterAction::Export, export), (FooterAction::SaveSettings, save), (FooterAction::Cancel, cancel)]);
    actions
}

/// The files the ticked texture sets plan, as `logic` left them in `plans`; 0 while one of them
/// cannot plan, as the export would not start
fn planned_texture_count(e: &ExportUi) -> usize {
    e.plans.iter().try_fold(0, |count, set| Some(count + set.files.as_ref().ok()?.as_array().map_or(0, Vec::len))).unwrap_or(0)
}

/// The footer's content before its buttons: the export's progress while it runs, else the count
/// of textures the ticked sets write (not on Output templates)
fn footer_content(ui: &mut Ui, progress: Option<f32>, count: Option<&str>) {
    if let Some(fraction) = progress {
        Progress::new(fraction).label(tr("Export progress")).show(ui);
        Text::new(format!("{:.0}%", fraction * 100.0)).show(ui);
    } else if let Some(count) = count {
        Text::new(count.to_owned()).shade(Shade::Muted).show(ui);
    }
}

/// The tab strip with each tab's commands at its end; a pick shows its tab
fn tab_strip(app: &mut TextureCraftApp, ui: &mut Ui, tab: ExportTab) {
    let naming = crate::export_templates::naming_pattern_entries();
    let include_all = || StripEnd::command(tr("Include all"), IconId::new("check").into(), "ui.export.includeAll");
    let open_directory = || StripEnd::command(tr("Open output directory"), IconId::new("folder").into(), "ui.export.openOutputDirectory");

    // The naming pattern's pick writes nothing: its list has one entry
    let ends: Vec<StripEnd<'_>> = match tab {
        ExportTab::Settings => vec![include_all()],
        ExportTab::Templates => vec![crate::export_templates::naming_pattern_end(&naming)],
        ExportTab::List => vec![open_directory()],
    };

    let tabs: Vec<(ExportTab, &'static str)> = ExportTab::ALL.iter().map(|tab| (*tab, tab.label())).collect();
    let source = keyed(&tabs[..], |entry: &(ExportTab, &'static str)| entry.0).with_text(|entry| Cow::Borrowed(entry.1));
    let out = TabStrip::new(tr("Export textures")).kind(TabKind::Text).shown(tab).natural_height(true).trailing(&ends[..]).id_salt("export_tabs").show_items(
        ui,
        &source,
        &mut |key, _| Tab::new(key.label()),
    );
    for event in out.response.events {
        if let CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } = event
            && let Some(picked) = keys.last()
        {
            app.ui.export.tab = picked.index();
        }
    }
}

/// The Settings tab: the texture set list, a divider, then the Global page or the selected set's page
fn settings_tab(app: &mut TextureCraftApp, ui: &mut Ui) {
    Row::new().fill_width().show(ui, |ui, _| {
        Stack::new().width(LeastWidth::DockColumn).show(ui, |ui, _| set_list::show(app, ui));
        Divider::vertical().show(ui);
        Stack::new().fill_width().show(ui, |ui, _| match app.ui.export.page {
            Some(ts) if ts < app.session.set_count() => set_page::show(app, ui, ts),
            _ => global_page::show(app, ui),
        });
    });
}

/// The window as a modeless dialog: the tab strip, the tab's body and the footer. Picks are
/// handled after the dialog ran: Export starts the job, Cancel Export stops it, Save settings
/// closes keeping the settings, and every other close goes back to the settings it opened with.
pub fn show(app: &mut TextureCraftApp, ui: &mut Ui) {
    if !app.ui.windows.export {
        return;
    }

    // Read before the body closure holds the app
    let mut open = true;
    let tab = ExportTab::of(app.ui.export.tab);
    let progress = app.ui.export.job.as_ref().map(job::progress);
    let project_open = app.session.project_open;
    let draft_valid = app.ui.export.draft.as_ref().is_none_or(|draft| draft.validate().is_ok());
    let ticked = !export_selection(app).is_empty();
    let count =
        (progress.is_none() && tab != ExportTab::Templates).then(|| trf("{n} textures selected for export", &[("n", &planned_texture_count(&app.ui.export))]));
    let actions = if project_open { footer_actions(tab, progress.is_some(), ticked, draft_valid) } else { Vec::new() };

    // Escape in a field leaves the field first and keeps the window; the next Escape is Cancel (L-152). The window
    // opens on its first stop, not in a field, so an Escape before the user enters a field is Cancel at once.
    let mut dialog = Dialog::new(tr("Export textures"))
        .modeless()
        .escape_leaves_fields(true)
        .initial_focus(Initial::First)
        .resizable(true)
        .default_body_size(EXPORT_BODY_SIZE)
        .remember(SaveKey::new("texturecraft.export_window"))
        .opened(Bind::bound(&mut open));

    // Without a project there is nothing to export: the text and no buttons
    if project_open {
        dialog = dialog.buttons(actions.iter().map(|(_, button)| button.clone())).footer(move |ui, _| footer_content(ui, progress, count.as_deref()));
    }
    let shown = dialog.show(ui, |ui, _| {
        if !project_open {
            Text::new(tr("No project is open")).show(ui);
            return;
        }

        // The body takes the dialog's room, so the LIST OF EXPORTS split area that fills it has a height. While it shows
        // Output templates the whole body is the templates' scope, so F2 renames the selected template wherever the
        // keyboard is in the window, the tab strip included, as in the reference
        let mut body = Stack::new().fill();
        if tab == ExportTab::Templates {
            body = body.command_scope(CommandScope::new(crate::menus::TEMPLATES_SCOPE));
        }
        body.show(ui, |ui, _| {
            tab_strip(app, ui, tab);
            match ExportTab::of(app.ui.export.tab) {
                ExportTab::Templates => crate::export_templates::tab(app, ui),
                ExportTab::List => list_tab::show(app, ui),
                ExportTab::Settings => settings_tab(app, ui),
            }
        });
    });

    // `picked` indexes the list given to the dialog this pass
    let output = shown.output;
    match output.picked.and_then(|at| actions.get(at)).map(|(action, _)| *action) {
        Some(FooterAction::Export) => {
            start_export(app);
            if let Some(job) = app.ui.export.job.as_mut() {
                job.frame = ui.ctx().cumulative_frame_nr();
            }
            ui.ctx().request_repaint();
        }
        Some(FooterAction::CancelExport) => app.ui.export.job = None,
        Some(FooterAction::ResetAll) => reset_all(app),
        Some(FooterAction::SaveSettings) => app.ui.windows.export = !save_export_settings(app),
        Some(FooterAction::Cancel) => {
            app.ui.export.job = None;
            cancel(app);
        }
        None if output.closed.is_some() || !open => {
            app.ui.export.job = None;
            cancel(app);
        }
        None => {}
    }

    // A question raised from any tab, the Settings tab's template list included
    if app.ui.windows.export {
        crate::export_templates::prompt(app, ui);
    }
}

/// Reset all: the export defaults with every texture set ticked. Ownership and the opening
/// settings stay, so Cancel can still restore them.
fn reset_all(app: &mut TextureCraftApp) {
    let export = &mut app.ui.export;
    let (opened_with, owner, owner_id) = (export.opened_with.take(), std::mem::take(&mut export.owner), export.owner_id);
    app.ui.export = ExportUi { opened_with, owner, owner_id, app_defaults: export.app_defaults.take(), ..ExportUi::default() };
}

/// Remapping a queued set must keep the tiles selected when the job started.
fn export_set_index(params: &mut serde_json::Value) -> &mut serde_json::Value {
    let ts = &mut params["ts"];
    if ts.is_object() { &mut ts["sets"] } else { ts }
}

pub(crate) fn preset_by_name(app: &TextureCraftApp, name: &str) -> Option<ExportPreset> {
    app.ui.export.project_templates.get(name).cloned().or_else(|| app.session.export_preset(name))
}

fn save_export_settings(app: &mut TextureCraftApp) -> bool {
    let export = &app.ui.export;
    // Reset all replaces the editable fields. Compare against the snapshot from when the window opened.
    let before = export.opened_with.as_deref().unwrap_or(export);
    if before.loaded_settings != app.session.doc.project.export_settings {
        app.toast(tr("The project's export settings changed. Cancel and reopen Export textures to load them."), true);
        return false;
    }

    let mut settings = json!(export);
    if let Some(folder) = &export.proposed_dir {
        settings["dir"] = json!(folder);
    }
    settings["tab"] = json!(0);
    let used = std::iter::once(&export.preset).chain(export.sets.values().filter_map(|set| set.preset.as_ref()));
    let mut templates = serde_json::Map::new();
    for name in used {
        if !templates.contains_key(name)
            && (export.project_templates.contains_key(name) || app.session.has_user_export_preset(name))
            && let Some(preset) = preset_by_name(app, name)
        {
            templates.insert(name.clone(), json!(preset));
        }
    }
    if !templates.is_empty() {
        settings["templates"] = templates.into();
    }

    if app.run("export.settings", json!({"settings": settings})).is_none() {
        return false;
    }
    let export = &mut app.ui.export;
    if export.app_defaults.is_none() {
        export.app_defaults = Some(Box::new(export.global_settings()));
    }
    load_project_templates(&app.session, export, &settings);
    export.loaded_settings = Some(settings);
    true
}

/// Move only project selectors when a local import or rename takes their name
pub(crate) fn separate_templates(app: &mut TextureCraftApp) {
    let local = &app.session;
    let export = &mut app.ui.export;
    let conflicts: Vec<_> = export.project_templates.keys().filter(|name| local.has_user_export_preset(name)).cloned().collect();
    for name in conflicts {
        let mut selector = trf("{name} (project)", &[("name", &name)]);
        let mut index = 2;
        while local.export_preset(&selector).is_some() || export.project_templates.contains_key(&selector) {
            selector = format!("{name} ({index})");
            index += 1;
        }
        let move_copy = |e: &mut ExportUi| {
            if let Some(copy) = e.project_templates.remove(&name) {
                e.project_templates.insert(selector.clone(), copy);
            }
        };
        move_copy(export);
        if let Some(before) = export.opened_with.as_deref_mut() {
            move_copy(before);
        }
        follow_template(export, &name, Some(&selector));
    }
}

/// Keep a project's templates read-only and distinct from a local template with the same name
fn load_project_templates(session: &texturecraft_engine::Session, saved: &mut ExportUi, settings: &serde_json::Value) {
    let Some(templates) = settings["templates"].as_object() else { return };
    let used: std::collections::BTreeSet<_> = std::iter::once(&saved.preset).chain(saved.sets.values().filter_map(|s| s.preset.as_ref())).cloned().collect();
    for (name, value) in templates {
        if !used.contains(name) {
            continue;
        }
        let Ok(preset) = texturecraft_engine::preset_cmds::preset_param(value, "export.settings") else { continue };

        // Even a matching local definition may change after the project opens
        let mut selector = name.clone();
        if session.export_preset(name).is_some() {
            selector = trf("{name} (project)", &[("name", name)]);
            let mut index = 2;
            while session.export_preset(&selector).is_some() || templates.contains_key(&selector) || saved.project_templates.contains_key(&selector) {
                selector = format!("{name} ({index})");
                index += 1;
            }
            follow_template(saved, name, Some(&selector));
        }
        saved.project_templates.insert(selector, preset);
    }
}

/// Restore only the persistent settings, before taking the snapshot used by Cancel
fn restore_export_settings(app: &mut TextureCraftApp) {
    let changed = app.ui.export.owner_id.is_some_and(|id| id != app.session.project_id);
    if app.ui.export.opened_with.is_some() && !changed {
        return;
    }
    if changed {
        // Finish bookkeeping for the old project before replacing the window settings
        follow_texture_sets(app);
        app.ui.export.opened_with = None;
    }

    let settings = app.session.doc.project.export_settings.as_ref();
    if !changed && app.ui.export.owner_id.is_some() && settings.is_some() && app.ui.export.loaded_settings.as_ref() == settings {
        // The active folder was chosen locally. Never probe a pending project proposal
        #[cfg(not(target_arch = "wasm32"))]
        if app.ui.export.proposed_dir.is_none() {
            check_project_folder(&mut app.ui.export, true);
        }
        return;
    }

    // A project can supply every global option, including sidecars and the output folder
    if let Some(mut defaults) = app.ui.export.app_defaults.take() {
        defaults.console = std::mem::take(&mut app.ui.export.console);
        defaults.console_width = app.ui.export.console_width;
        defaults.console_hidden = app.ui.export.console_hidden;
        app.ui.export = *defaults;
    }

    // An incomplete or cleared setup must not retain templates from the previous setup.
    let decoded = settings.and_then(|value| serde_json::from_value::<ExportUi>(value.clone()).ok());
    let (Some(settings), Some(mut saved)) = (settings, decoded) else {
        app.ui.export.loaded_settings = settings.cloned();
        for name in std::mem::take(&mut app.ui.export.project_templates).into_keys() {
            follow_template(&mut app.ui.export, &name, None);
        }
        if preset_by_name(app, &app.ui.export.preset).is_none() {
            app.ui.export.preset = ExportUi::default().preset;
        }
        return;
    };

    let count = saved.owner.len().saturating_sub(1);
    saved.skip.retain(|i| *i < count);
    saved.skip.sort_unstable();
    saved.skip.dedup();
    saved.sets.retain(|i, _| *i < count);
    load_project_templates(&app.session, &mut saved, settings);
    saved.app_defaults = Some(Box::new(app.ui.export.global_settings()));
    saved.loaded_settings = Some(settings.clone());
    saved.owner_id = Some(app.session.project_id);
    saved.tab = 0;
    saved.console = std::mem::take(&mut app.ui.export.console);
    saved.console_width = app.ui.export.console_width;
    saved.console_hidden = app.ui.export.console_hidden;

    #[cfg(not(target_arch = "wasm32"))]
    {
        let approved = project_file(app).and_then(|path| app.ui.export_folders.get(path));
        let known = saved.dir == app.ui.export.dir || approved == Some(&saved.dir);
        check_project_folder(&mut saved, known);
    }
    app.ui.export = saved;
}

#[cfg(not(target_arch = "wasm32"))]
fn check_project_folder(export: &mut ExportUi, approved: bool) {
    let default = ExportUi::default().dir;
    if export.dir != default && !available_export_folder(&export.dir, approved, std::path::Path::is_dir) {
        export.proposed_dir = Some(std::mem::replace(&mut export.dir, default));
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn project_file(app: &TextureCraftApp) -> Option<&str> {
    app.session.path.as_deref().filter(|path| std::path::Path::new(path).is_absolute())
}

#[cfg(not(target_arch = "wasm32"))]
fn remember_output_folder(app: &mut TextureCraftApp) {
    if let Some(path) = project_file(app).map(str::to_owned) {
        app.ui.export_folders.insert(path, app.ui.export.dir.clone());
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn available_export_folder(folder: &str, approved: bool, is_dir: impl FnOnce(&std::path::Path) -> bool) -> bool {
    use std::path::{Component, Path};

    // Even a drive letter can point at a share. Never probe before local approval
    if !approved {
        return false;
    }

    let path = Path::new(folder);
    #[cfg(windows)]
    {
        use std::path::Prefix;

        let Some(Component::Prefix(prefix)) = path.components().next() else { return false };
        match prefix.kind() {
            Prefix::Disk(_) => {}
            Prefix::UNC(server, share) if !server.is_empty() && !share.is_empty() => {}
            _ => return false,
        }
    }

    path.is_absolute() && !folder.chars().any(char::is_control) && !path.components().any(|component| component == Component::ParentDir) && is_dir(path)
}

#[cfg(all(test, windows))]
#[test]
fn export_unc_folders_require_approval_before_any_directory_lookup() {
    let share = r"\\server\share\output";
    let never = |_: &std::path::Path| -> bool { panic!("must not probe this path") };
    assert!(!available_export_folder(share, false, never));
    assert!(!available_export_folder(r"\\.\device\output", true, never));
    assert!(!available_export_folder(r"\\server\share\..\other", true, never));
    assert!(available_export_folder(share, true, |path| path == std::path::Path::new(share)));
    assert!(!available_export_folder(share, true, |_| false));
}

/// Keep the texture set ticks and overrides with their texture sets: dropped for another project,
/// moved with a texture set by name, dropped with a removed one. A running export follows its
/// texture sets the same way; another project stops it.
fn follow_texture_sets(app: &mut TextureCraftApp) {
    let project = &app.session.doc.project;
    let owner_names = || std::iter::once(project.name.as_str()).chain(project.texture_sets.iter().map(|set| set.name.as_str()));
    let id = app.session.project_id;
    let e = &mut app.ui.export;
    if e.owner_id == Some(id) && e.owner.iter().map(String::as_str).eq(owner_names()) {
        return;
    }

    let owner: Vec<String> = owner_names().map(str::to_owned).collect();

    // Legacy settings adopt the first project without discarding saved exclusions
    if e.owner.is_empty() && e.opened_with.is_none() {
        e.owner = owner;
        e.owner_id = Some(id);
        return;
    }

    let same_project = match e.owner_id {
        Some(was) => was == id,
        None => e.owner.first() == owner.first(),
    };
    let names = owner.get(1..).unwrap_or_default();
    let old = e.owner.get(1..).unwrap_or_default();
    // A repeated name can only be matched in place. Index names once, including those from a project file
    fn unique_indices(names: &[String]) -> std::collections::BTreeMap<&str, Option<usize>> {
        let mut indices = std::collections::BTreeMap::new();
        for (index, name) in names.iter().enumerate() {
            indices.entry(name.as_str()).and_modify(|slot| *slot = None).or_insert(Some(index));
        }
        indices
    }
    let previous = unique_indices(old);
    let current = unique_indices(names);
    let new_indices: Vec<Option<usize>> = old
        .iter()
        .enumerate()
        .map(|(index, name)| {
            if !same_project {
                return None;
            }
            if previous[name.as_str()].is_some()
                && let Some(&Some(next)) = current.get(name.as_str())
            {
                return Some(next);
            }
            (names.get(index) == Some(name)).then_some(index)
        })
        .collect();
    let moved = |index: usize| new_indices.get(index).copied().flatten();
    let follow = |e: &mut ExportUi| {
        e.sets = std::mem::take(&mut e.sets).into_iter().filter_map(|(i, o)| moved(i).map(|j| (j, o))).collect();
        e.skip = e.skip.iter().filter_map(|i| moved(*i)).collect();
        e.page = e.page.and_then(moved);
    };
    follow(e);
    if let Some(before) = e.opened_with.as_deref_mut() {
        follow(before);
        (before.owner, before.owner_id) = (owner.clone(), Some(id));
    }
    if let Some(job) = e.job.as_mut() {
        if same_project {
            let queued = job.pending.len();
            job.pending = std::mem::take(&mut job.pending).into_iter().filter_map(|(i, p)| moved(i).map(|j| (j, p))).collect();
            for set in &mut job.preview {
                set.index = set.index.and_then(moved);
            }

            // The sets already written follow too (the USD asset reads their params); a removed one leaves
            job.sent = std::mem::take(&mut job.sent)
                .into_iter()
                .filter_map(|mut params| {
                    let selector = export_set_index(&mut params);
                    let Some(index) = selector.as_u64() else { return Some(params) };
                    let index = moved(usize::try_from(index).ok()?)?;
                    *selector = json!(index);
                    Some(params)
                })
                .collect();

            // Removed sets leave the count too, so the bar keeps its pace
            job.total -= queued - job.pending.len();
        } else {
            e.job = None;
            e.console.push(ConsoleLine::Step(tr("Export stopped: another project was opened").into()));
        }
    }
    e.owner = owner;
    e.owner_id = Some(id);
}

/// The bit depth the window shows is the one exported: "Based on output template" has none (older
/// settings could keep one there), and a file type gets one of its own depths.
fn keep_file_type_visible(e: &mut ExportUi) {
    match FileFormat::from_extension(&e.format) {
        None => (e.format, e.bit_depth, e.dithering) = (String::new(), 0, false),
        Some(f) if !depth_options(f).contains(&(e.bit_depth, e.dithering)) => (e.bit_depth, e.dithering) = (f.default_depth(), false),
        Some(_) => {}
    }
}

/// Template `old` was renamed to `new` (None: removed): texture set overrides that use it follow,
/// in the settings the window opened with too, so Cancel restores a template that exists
pub(crate) fn template_renamed(e: &mut ExportUi, old: &str, new: Option<&str>) {
    follow_template(e, old, new);

    // Only a local library edit can change the app defaults, including the snapshot Cancel restores
    let update = |settings: &mut ExportUi| {
        if let Some(defaults) = settings.app_defaults.as_deref_mut()
            && defaults.preset == old
        {
            defaults.preset = new.map_or_else(|| ExportUi::default().preset, str::to_owned);
        }
    };
    update(e);
    if let Some(before) = e.opened_with.as_deref_mut() {
        update(before);
    }
}

fn follow_template(e: &mut ExportUi, old: &str, new: Option<&str>) {
    let follow = |e: &mut ExportUi| {
        if e.preset == old
            && let Some(n) = new
        {
            e.preset = n.to_string();
        }
        for o in e.sets.values_mut() {
            if o.preset.as_deref() == Some(old) {
                o.preset = new.map(str::to_string);
            }
            if o.maps_template == old {
                match new {
                    Some(n) => o.maps_template = n.to_string(),
                    None => {
                        o.maps.clear();
                        o.maps_template.clear();
                    }
                }
            }
        }
        e.sets.retain(|_, o| !o.is_default());
    };
    follow(e);
    if let Some(before) = e.opened_with.as_deref_mut() {
        follow(before);
    }
}

/// The maps of template `template` were saved in a new order: `origin` gives each map's index
/// before. The texture set overrides of its maps follow them (removed maps lose theirs), in the
/// settings the window opened with too.
pub(crate) fn template_maps_moved(e: &mut ExportUi, template: &str, origin: &[Option<usize>]) {
    let follow = |e: &mut ExportUi| {
        for o in e.sets.values_mut().filter(|o| o.maps_template == template) {
            o.maps = std::mem::take(&mut o.maps).into_iter().filter_map(|(i, m)| origin.iter().position(|x| *x == Some(i)).map(|j| (j, m))).collect();
        }
        e.sets.retain(|_, o| !o.is_default());
    };
    follow(e);
    if let Some(before) = e.opened_with.as_deref_mut() {
        follow(before);
    }
}

/// Go back to the settings the window opened with
fn cancel(app: &mut TextureCraftApp) {
    if let Some(before) = app.ui.export.opened_with.take() {
        let mut before = *before;
        before.draft = None;
        before.ask = None;
        before.pending_drop = None;

        // A template deleted since keeps the default instead
        if !before.project_templates.contains_key(&before.preset) && app.session.export_preset(&before.preset).is_none() {
            before.preset = ExportUi::default().preset;
        }
        for o in before.sets.values_mut() {
            if o.preset.as_deref().is_some_and(|p| !before.project_templates.contains_key(p) && app.session.export_preset(p).is_none()) {
                o.preset = None;
            }
        }
        app.ui.export = before;
    }
    app.ui.windows.export = false;
}
