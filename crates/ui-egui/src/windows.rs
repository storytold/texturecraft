//! The app's dialogs and the file actions that need a picker

use craft::ui::contract::{Show as _, ShowContainer as _};
use craft::ui::dialog::{
    CloseAnswer, CloseScope, Dialog, DialogId, DialogResult, DialogStack, DialogTitleAlign, HeldOk, HoldsOk as _, HostedUnsavedChangesDialog, PromptChoice,
    StackDialog, StandardPrompt, UnsavedChangesDialog, dialog_id,
};
use craft::ui::display::{Shade, Text};
use craft::ui::runtime::env::{Env, with_env};
use craft::ui::style::{TypeRole, rgba_color};
#[cfg(not(target_arch = "wasm32"))]
use serde_json::json;

use crate::TextureCraftApp;
#[cfg(not(target_arch = "wasm32"))]
use crate::file_dialogs::Bound;
use crate::i18n::{tr, trf};
#[cfg(not(target_arch = "wasm32"))]
use crate::state::Mode;
#[cfg(not(target_arch = "wasm32"))]
use craft::host::PickRequest;

mod unsaved_changes_prompt;
use unsaved_changes_prompt::UnsavedChangesPrompt;

/// The app's windows and dialogs for one pass, before the dialog host runs.
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();

    // The windows wait while a project loads, so the status bar's Cancel stays reachable; they come back once it is
    // open or the load ended
    #[cfg(not(target_arch = "wasm32"))]
    if app.loading() {
        return;
    }

    crate::new_project_advanced::poll(app, &ctx);
    crate::settings_window::show(app, ui);
    #[cfg(not(target_arch = "wasm32"))]
    {
        crate::project_config::poll(app, &ctx);
        crate::import_resources::show(app, ui);
        crate::resources_updater::show(app, ui);
        crate::autosave_recovery::show(app, ui);
    }
    crate::export_window::show(app, ui);
    crate::mesh_export_options::show(app, ui);
    #[cfg(target_arch = "wasm32")]
    export_mesh(app, ui);
    crate::pbr_import::poll(app);
    reset_ui(app);
    crate::named_layouts::show(app, ui);
    crate::generator_preview_window::show(app, ui);
}

/// Tells the Reset UI question apart from the app's other standard prompts on the dialog host.
const RESET_UI_PROMPT: &str = "reset-ui";

/// The dialog host's id for the Reset UI question, from its kind and instance
fn reset_ui_prompt_id() -> DialogId {
    StandardPrompt::custom(String::new()).instance(RESET_UI_PROMPT).id()
}

/// Window ▸ Reset UI asks first, also beside another open question; asking again while its own is open adds no second one
pub(crate) fn ask_reset_ui(app: &mut TextureCraftApp, ctx: &egui::Context) {
    if app.framework_dialogs.get_by_id::<StandardPrompt>(reset_ui_prompt_id()).is_some() {
        return;
    }

    let prompt = StandardPrompt::custom(
        tr("Reset the panels, view settings and interface language to their defaults? Other preferences and shortcuts stay.").to_owned(),
    )
    .instance(RESET_UI_PROMPT)
    .title(tr("Reset UI").to_owned())
    .button(PromptChoice::Proceed, tr("Reset").to_owned())
    .button(PromptChoice::Cancel, tr("Cancel").to_owned());
    // From inside the pass, so the dialog holds the window from this pass
    app.framework_dialogs.open_in(ctx, prompt);
}

/// Applies the Reset UI answer the dialog host kept from its last pass.
fn reset_ui(app: &mut TextureCraftApp) {
    if let Some(DialogResult::Ok(answer)) = app.framework_dialogs.take_by_id::<StandardPrompt>(reset_ui_prompt_id())
        && matches!(answer.choice, PromptChoice::Proceed)
    {
        app.ui.reset_ui();
    }
}

/// Help ▸ About.
pub(crate) fn open_about(app: &mut TextureCraftApp, ctx: &egui::Context) {
    let name = crate::os_window::name();
    let dialog = TextureCraftAbout::new(name, crate::os_window::display_version());
    let _ = app.framework_dialogs.open_unless_open_in(ctx, dialog);
}

/// The single-page About surface from before the framework added unconditional credit tabs.
struct TextureCraftAbout {
    id: DialogId,
    name: String,
    version: String,
}

impl TextureCraftAbout {
    fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        TextureCraftAbout { id: dialog_id("help.about"), name: name.into(), version: version.into() }
    }
}

impl StackDialog for TextureCraftAbout {
    type Result = ();

    fn id(&self) -> DialogId {
        self.id
    }

    fn show(&mut self, ui: &mut egui::Ui, _: &DialogStack) -> Option<DialogResult<()>> {
        let title = if self.name == "TextureCraft" { tr("About TextureCraft").to_owned() } else { trf("About {app}", &[("app", &self.name)]) };
        let output = with_env(
            ui,
            |overrides| {
                overrides.values.set(DialogTitleAlign::Centre);
            },
            |ui| {
                Dialog::new(title).close_on_enter(true).show(ui, |ui, _| {
                    ui.vertical_centered(|ui| {
                        Text::new(self.name.clone()).role(TypeRole::Heading).show(ui);
                        Text::new(trf("Version {version}", &[("version", &self.version)])).show(ui);
                        Text::new(tr("3D texture painting: layers, masks, smart materials, mesh map baking and export.")).show(ui);
                        Text::new(tr("Free and open source (MIT OR Apache-2.0), written in Rust.")).show(ui);
                        about_link(ui, tr("Join the ArtCraft community on Discord"), "https://discord.gg/artcraft");
                        about_link(ui, "getartcraft.com/apps/texturecraft", "https://getartcraft.com/apps/texturecraft");
                        Text::new(tr("Made by the ArtCraft team and community.")).shade(Shade::Muted).show(ui);
                    });
                })
            },
        );
        output.closed.map(|_| DialogResult::Cancel)
    }
}

/// Sizes a link without registering a raw egui interaction in the dialog's measurement pass.
fn about_link(ui: &mut egui::Ui, label: &'static str, url: &'static str) {
    if ui.is_sizing_pass() {
        Text::new(label).show(ui);
    } else {
        let accent = rgba_color(Env::of(ui).tokens.color.accent.text);
        ui.visuals_mut().hyperlink_color = accent;
        ui.add(egui::Hyperlink::from_label_and_url(label, url).open_in_new_tab(true));
    }
}

fn discard_replaced_prompt(app: &mut TextureCraftApp) {
    if app.prompt_project_id == app.session.project_id {
        return;
    }

    app.prompt_project_id = app.session.project_id;
    app.ui.windows.unsaved = None;
    app.ui.windows.bake_running = None;
    // The questions name the replaced project; they close at the host's next run as closed from outside
    if let Some(id) = app.framework_dialogs.get_mut::<UnsavedChangesPrompt>().map(|dialog| dialog.id()) {
        app.framework_dialogs.close_by_id(id);
    }
    crate::bake_running::close_prompt(app);
    #[cfg(not(target_arch = "wasm32"))]
    {
        app.saving_for_prompt = false;
        app.prompt_saved = false;
    }
}

/// Hold `then` (quitting, opening, creating or closing a project) behind the bake-running question, then the unsaved-changes one; false when it can go ahead now
pub(crate) fn ask_to_save(app: &mut TextureCraftApp, then: crate::state::Unsaved) -> bool {
    discard_replaced_prompt(app);
    if crate::bake_running::ask_to_stop(app, &then) {
        return true;
    }

    if app.session.modified {
        app.ui.windows.unsaved = Some(then);
    }

    app.session.modified
}

/// The close decision, which the runtime asks for when the root window was asked to close (it runs in `logic`,
/// also while the window is minimized): a close with unsaved changes waits on the dialog (`true`), and the runtime
/// brings the window back so it can be answered. A close nothing holds open goes ahead through the platform's own
/// quit.
pub(crate) fn close_requested(app: &mut TextureCraftApp) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    if app.paint_release.pending() {
        app.quit_after_stroke = Some(app.session.project_id);
        return true;
    }

    // An open stroke may contain unsaved changes
    if app.session.stroke_active()
        && let Err(error) = app.session.end_stroke()
    {
        app.toast(error.to_string(), true);
    }

    #[cfg(not(target_arch = "wasm32"))]
    app.cancel_load();

    let prompted = ask_to_save(app, crate::state::Unsaved::Quit);
    #[cfg(not(target_arch = "wasm32"))]
    if app.hold_close_for_save() {
        return true;
    }

    prompted
}

/// Quitting, opening, creating or closing a project with unsaved changes asks whether to save them first
/// (in the browser, Save downloads the project); a running bake asks first whether to stop it. Save is the question's
/// held reply: it starts the save, and the question closes with it only once that save wrote the changes. It runs
/// after the dialog host, so a reply acts in the pass that gives it; a question it opens shows from the next pass,
/// which it asks for.
pub(crate) fn unsaved(app: &mut TextureCraftApp, ctx: &egui::Context) {
    use crate::state::Unsaved;

    discard_replaced_prompt(app);
    crate::bake_running::show(app, ctx);

    // A question the host closed from outside (automation's cancel) answers Cancel; a replaced project's already
    // cleared `unsaved`, so its closing finds nothing pending below
    let answer = app.framework_dialogs.take::<UnsavedChangesPrompt>().map(|result| result.ok().map_or(CloseAnswer::Cancel, |answer| answer.answer));
    let Some(pending) = app.ui.windows.unsaved.clone() else {
        // The wait ended elsewhere (a save that let the close go on): the question goes with it
        if app.framework_dialogs.cancel::<UnsavedChangesPrompt>(ctx) {
            let _ = app.framework_dialogs.take::<UnsavedChangesPrompt>();
        }
        return;
    };

    match answer {
        Some(CloseAnswer::Cancel) => {
            cancel_prompt(app, &pending);
            return;
        }
        Some(CloseAnswer::DontSave) => {
            // The current document stays modified until its replacement, read on a worker, has opened
            #[cfg(not(target_arch = "wasm32"))]
            if matches!(pending, Unsaved::Open(_) | Unsaved::OpenDropped { .. } | Unsaved::Recover { .. } | Unsaved::CreateProject(_)) {
                finish_prompt(app, ctx, pending, false);
                return;
            }

            // Going ahead anyway: the changes are let go
            let discard_after_create = matches!(pending, Unsaved::CreateProject(_)) && app.session.modified;
            app.session.modified = false;
            finish_prompt(app, ctx, pending, discard_after_create);
            return;
        }
        Some(CloseAnswer::Save) if !app.session.modified => {
            finish_prompt(app, ctx, pending, false);
            return;
        }
        // A change that landed after the save keeps the question: it opens again below
        Some(CloseAnswer::Save) | None => {}
    }

    // The replies wait for any save the question did not start, as for its own
    #[cfg(not(target_arch = "wasm32"))]
    let (busy, saved_by_dialog) = (app.saving_for_prompt || app.save_job.is_some(), std::mem::take(&mut app.prompt_saved));
    #[cfg(target_arch = "wasm32")]
    let (busy, saved_by_dialog) = (false, false);

    if !app.framework_dialogs.is_open::<UnsavedChangesPrompt>() {
        let name = app.session.doc.project.name.clone();
        let (scope, message) = if pending == Unsaved::Quit {
            (CloseScope::Quit, trf("Save the changes to {name} before closing?", &[("name", &name)]))
        } else {
            (CloseScope::Close, trf("Save the changes to {name} first?", &[("name", &name)]))
        };
        let question = UnsavedChangesDialog::new(scope, name).title(tr("Unsaved Changes")).message(message);
        let dialog = HostedUnsavedChangesDialog::new(question).held_ok();
        app.framework_dialogs.open(UnsavedChangesPrompt { dialog });
        ctx.request_repaint();
    }

    let save_asked = {
        let Some(prompt) = app.framework_dialogs.get_mut::<UnsavedChangesPrompt>() else { return };
        let dialog = &mut prompt.dialog;
        dialog.hold(busy);
        let save_asked = dialog.take_ok().is_some();
        let waiting = matches!(dialog.held_state(), Some(HeldOk::Waiting));
        if waiting && saved_by_dialog {
            dialog.answer_ok(Ok(()));
        } else if waiting && !save_asked && !busy {
            // A cancelled picker, a refused start, a Save a Copy or a change after the save: the replies answer again
            dialog.withdraw_ok();
        }
        save_asked
    };
    if !save_asked {
        return;
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        app.saving_for_prompt = true;
        file_action(app, ctx, "file.save");
    }

    // The download is the save: it clears `modified` at once
    #[cfg(target_arch = "wasm32")]
    {
        file_action(app, ctx, "file.save");
        let saved = !app.session.modified;
        if let Some(prompt) = app.framework_dialogs.get_mut::<UnsavedChangesPrompt>() {
            let dialog = &mut prompt.dialog;
            if saved {
                dialog.answer_ok(Ok(()));
            } else {
                dialog.withdraw_ok();
            }
        }
    }
}

/// Cancel, Escape or the close action: the held action is dropped, and a quit waiting on a save with it.
fn cancel_prompt(app: &mut TextureCraftApp, pending: &crate::state::Unsaved) {
    app.ui.windows.unsaved = None;
    #[cfg(not(target_arch = "wasm32"))]
    {
        app.saving_for_prompt = false;
        if *pending == crate::state::Unsaved::Quit {
            app.cancel_close_after_save();
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = pending;
}

/// Runs the action the question held, once its changes are saved or let go.
fn finish_prompt(app: &mut TextureCraftApp, ctx: &egui::Context, pending: crate::state::Unsaved, discard_after_create: bool) {
    app.ui.windows.unsaved = None;
    go_ahead(app, ctx, pending, discard_after_create);
}

/// Quit, open, create or close; `discard_after_create` re-marks the project modified if creating fails
pub(crate) fn go_ahead(app: &mut TextureCraftApp, ctx: &egui::Context, pending: crate::state::Unsaved, discard_after_create: bool) {
    use crate::state::Unsaved;

    match pending {
        Unsaved::Quit => app.close_after_quit_prompt(ctx),
        Unsaved::Command(id) => crate::menus::invoke(app, ctx, &id),
        Unsaved::CreateProject(opening_id) => {
            if !crate::new_project_advanced::finish_create(app, ctx, opening_id) && discard_after_create {
                app.session.modified = true;
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        Unsaved::Open(path) => open_project(app, &path, Default::default()),
        #[cfg(not(target_arch = "wasm32"))]
        Unsaved::OpenDropped { path, remaining } => open_project(app, &path, std::sync::Arc::unwrap_or_clone(remaining)),
        #[cfg(not(target_arch = "wasm32"))]
        Unsaved::Recover { copy, version } => finish_recovery_open(app, &copy, version),
        Unsaved::Load(name, bytes) => crate::web_files::load(app, &name, std::sync::Arc::unwrap_or_clone(bytes)),
    }
}

/// Browser File › Export Mesh: pick the download format
#[cfg(target_arch = "wasm32")]
fn export_mesh(app: &mut TextureCraftApp, ui: &mut egui::Ui) {
    use craft::ui::buttons::Button;
    use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, Sizing, TooltipSpec};
    use craft::ui::dialog::Dialog;
    use craft::ui::display::Text;
    use craft::ui::style::TypeRole;

    if !app.ui.windows.export_mesh {
        return;
    }

    let formats = [
        ("glb", "glTF binary (.glb)", tr("Textures embedded; for game engines and most viewers")),
        ("usdz", "USDZ (.usdz)", tr("Textures packaged; for USD tools and AR Quick Look")),
        ("obj", "Wavefront OBJ (.obj)", tr("Geometry and UVs only")),
    ];
    let mut picked = None;
    Dialog::new(tr("Export Mesh").to_owned()).opened(Bind::bound(&mut app.ui.windows.export_mesh)).show(ui, |ui, _| {
        Text::new(tr("Download as").to_owned()).role(TypeRole::Caption).show(ui);
        for (extension, label, hint) in formats {
            if Button::new(label.to_owned()).sizing(Sizing::FillWidth).tooltip(TooltipSpec::new(hint.to_owned())).show(ui).clicked() {
                picked = Some(extension);
            }
        }
    });

    if let Some(extension) = picked {
        crate::web_files::export_mesh(app, extension);
        app.ui.windows.export_mesh = false;
    }
}

// ---------------------------------------------------------------------------------------------
// Files (wired to texturecraft-formats once it lands)

pub fn file_dialogs_available() -> bool {
    cfg!(not(target_arch = "wasm32"))
}

/// Remember a project path in File ▸ Recent projects.
pub fn remember(app: &mut TextureCraftApp, path: &str) {
    app.ui.recent.retain(|p| p != path);
    app.ui.recent.insert(0, path.to_string());
    app.ui.trim_recent();
}

// PLAN: the `ask_file(PickRequest, ..)` calls below code against chrome-w16's ch.A14 `ask_file`; the tree still holds the `FileDialog` form until chrome-w16 lands
/// Start a save picker in its library folder when available.
#[cfg(not(target_arch = "wasm32"))]
fn in_save_folder(app: &mut TextureCraftApp, request: PickRequest, dir: std::path::PathBuf) -> PickRequest {
    // Native pickers need an existing initial folder, but a different destination can still be writable
    match std::fs::create_dir_all(&dir) {
        Ok(()) => request.directory(dir),
        Err(error) => {
            app.session.log.warn(texturecraft_engine::log::LIBRARY_SOURCE, format!("Cannot open save folder {}: {error}", dir.display()));
            request
        }
    }
}

/// Window › Save UI Layout › Painting / Rendering / Baking mode: the panels, windows and view
/// settings as that mode shows them, as a JSON file.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_layout(app: &mut TextureCraftApp, mode: crate::state::Mode) {
    let dir = crate::user_dir("layouts");
    let name = match mode {
        Mode::Painting => "painting-mode.json",
        Mode::Rendering => "rendering-mode.json",
        Mode::Baking => "baking-mode.json",
    };
    let request = in_save_folder(app, PickRequest::save("layout").file_name(name).filter(tr("UI layout"), &["json"]), dir);
    app.ask_file(request, Bound::App, move |app, paths| {
        let Some(path) = paths.first() else { return };

        let layout = crate::mode_layout::ModeLayout::of(&app.ui, mode);
        let result = serde_json::to_vec_pretty(&layout)
            .map_err(|error| error.to_string())
            .and_then(|bytes| texturecraft_engine::formats::write_atomic(path, &bytes).map_err(|error| error.to_string()))
            .map(|_| trf("Saved UI layout {path}", &[("path", &path.display())]));
        match result {
            Ok(msg) => app.toast(msg, false),
            Err(e) => app.toast(trf("UI layout: {error}", &[("error", &e)]), true),
        }
    });
}

/// Window › Load UI Layout: read a layout file saved by Save UI Layout.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_layout(app: &mut TextureCraftApp) {
    let dir = crate::user_dir("layouts");
    let request = PickRequest::open("layout").title(tr("Select a UI layout file.")).filter(tr("UI layout"), &["json"]).directory(dir);
    app.ask_file(request, Bound::App, move |app, paths| {
        let Some(path) = paths.first() else { return };
        let result = std::fs::read(path).map_err(|e| e.to_string()).and_then(|bytes| crate::mode_layout::ModeLayout::read(&bytes)).map(|layout| {
            layout.apply(&mut app.ui);
            trf("Loaded UI layout {path}", &[("path", &path.display())])
        });
        match result {
            Ok(msg) => app.toast(msg, false),
            Err(e) => app.toast(trf("UI layout: {error}", &[("error", &e)]), true),
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
/// The template name a chosen file name stands for: only a trailing ".json" is dropped, so
/// "Metal v1.2" stays whole
pub(crate) fn template_name_of(file_name: &str) -> &str {
    match file_name.len().checked_sub(5) {
        Some(at) if file_name.is_char_boundary(at) && file_name[at..].eq_ignore_ascii_case(".json") => &file_name[..at],
        _ => file_name,
    }
}

/// File > More save options > Save as template...: the project's settings as a template in the
/// user templates folder. It saves without a confirmation and shows up in New project at once.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_as_template(app: &mut TextureCraftApp) {
    let dir = app.session.templates.dir.clone().unwrap_or_else(|| crate::user_dir("templates"));
    let request = in_save_folder(app, PickRequest::save("template").title(tr("Save template")).filter(tr("Project template"), &["json"]), dir);
    app.ask_file(request, Bound::Project, |app, paths| {
        let Some(path) = paths.first() else { return };

        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            app.toast(tr("The template file name must be valid text"), true);
            return;
        };

        let name = template_name_of(file_name);
        let path = if name == file_name { path.with_file_name(format!("{file_name}.json")) } else { path.clone() };
        if let Some(path) = path.to_str() {
            app.run("project.template.save", json!({"name": name, "path": path}));
        } else {
            app.toast(tr("The template path must be valid text"), true);
        }
    });
}

#[cfg(target_arch = "wasm32")]
pub fn save_as_template(app: &mut TextureCraftApp) {
    app.toast(tr("Saving templates to files is available in the desktop app"), false);
}

/// The browser has no file paths; layouts persist with the rest of the UI state.
#[cfg(target_arch = "wasm32")]
pub fn save_layout(app: &mut TextureCraftApp, _mode: crate::state::Mode) {
    app.toast(tr("Saving UI layouts to files is available in the desktop app"), false);
}

#[cfg(target_arch = "wasm32")]
pub fn load_layout(app: &mut TextureCraftApp) {
    app.toast(tr("Saving UI layouts to files is available in the desktop app"), false);
}

/// The extension of MaterialX documents (`file.importMaterialX`)
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const MATERIALX_EXT: &str = "mtlx";

/// Add the MaterialX material at `path` as a layer, logging what it could not read. Returns whether it was added.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn import_materialx(app: &mut TextureCraftApp, path: &str) -> bool {
    let Some(result) = app.run("file.importMaterialX", json!({"path": path})) else { return false };

    let name = result["material"].as_str().unwrap_or_default();
    for warning in result["warnings"].as_array().into_iter().flatten().filter_map(serde_json::Value::as_str) {
        app.session.log.warn(texturecraft_engine::log::LIBRARY_SOURCE, format!("MaterialX {name}: {warning}"));
    }
    app.toast(trf("Imported {name}", &[("name", &name)]), false);
    app.ui.dock.focus(crate::docking::Panel::Layers);
    true
}

/// File menu actions that need dialogs. Returns true when handled.
#[cfg(not(target_arch = "wasm32"))]
pub fn file_action(app: &mut TextureCraftApp, ctx: &egui::Context, id: &str) -> bool {
    match id {
        "file.open" => {
            let request = PickRequest::open("project").filter(tr("TextureCraft project or mesh"), crate::web_files::OPEN_EXTS);
            app.ask_file(request, Bound::App, open_picked);
            true
        }
        "project.sample" => {
            let request =
                PickRequest::open("project").title(tr("Open Sample Project")).filter(tr("TextureCraft project"), &[texturecraft_engine::core::PROJECT_EXT]);
            let request = match crate::sample_project::install(&app.samples_folder) {
                Ok(()) => request.directory(app.samples_folder.clone()),
                Err(error) => {
                    app.toast(trf("Could not prepare the sample project: {error}", &[("error", &error)]), true);
                    request
                }
            };
            app.ask_file(request, Bound::App, open_picked);
            true
        }
        "file.save" | "file.saveAs" => {
            if id == "file.save"
                && let Some(path) = app.session.path.clone()
            {
                if !app.start_save(&path, true, app.saving_for_prompt, false) {
                    app.saving_for_prompt = false;
                }
            } else {
                ask_save_project(app, "file.saveAs");
            }
            true
        }
        "file.saveCopy" => {
            ask_save_project(app, "file.saveCopy");
            true
        }
        "material.load" => {
            let request = PickRequest::open_many("material").filter(tr("Materials"), crate::web_files::MATERIAL_EXTS);
            app.ask_file(request, Bound::Project, |app, paths| {
                for path in paths {
                    app.run("material.load", json!({"path": path.display().to_string()}));
                }
            });
            true
        }
        "file.importResources" | "resource.import" => {
            // PLAN: assumed assets-w9's `import_resources::open(app: &mut TextureCraftApp, ctx: &egui::Context)`; the tree still holds the one-argument form until assets-w9 lands
            crate::import_resources::open(app, ctx);
            true
        }
        "file.importMaterialX" => {
            app.ask_file(PickRequest::open("material").filter(tr("MaterialX materials"), &[MATERIALX_EXT]), Bound::Project, |app, paths| {
                if let Some(path) = paths.first() {
                    import_materialx(app, &path.display().to_string());
                }
            });
            true
        }
        "file.importPbrFolder" => {
            crate::pbr_import::pick(app);
            true
        }
        "file.exportMesh" => {
            let name = format!("{}.obj", texturecraft_engine::formats::export::sanitize_file_stem(&app.session.doc.project.name));
            let request = PickRequest::save("export-mesh")
                .filter(tr("Wavefront OBJ with MTL, textures alongside"), &["obj"])
                .filter(tr("glTF binary with textures"), &["glb"])
                .filter(tr("USDZ with textures"), &["usdz"])
                .filter(tr("USD text, textures alongside"), &["usda"])
                .filter(tr("USD binary, textures alongside"), &["usdc"])
                .file_name(name);
            app.ask_file(request, Bound::Project, |app, paths| {
                if let Some(path) = paths.first()
                    && let Some(result) =
                        app.run("file.exportMesh", json!({"path": path.display().to_string(), "recomputeNormals": app.ui.mesh_recompute_normals}))
                {
                    let saved_path = result["path"].as_str().unwrap_or_default();
                    app.toast(trf("Exported mesh to {path}", &[("path", &saved_path)]), false);
                }
            });
            true
        }
        "file.reimportMesh" => {
            // Ask for a replacement only when the mesh source is missing
            if let Some(path) = app.session.remembered_mesh_path().map(str::to_string) {
                reimport_mesh(app, path);
                return true;
            }

            let request = PickRequest::open("mesh").filter(tr("3D meshes"), &texturecraft_engine::formats::mesh_import::MESH_EXTENSIONS);
            app.ask_file(request, Bound::Project, |app, paths| {
                if let Some(path) = paths.first() {
                    reimport_mesh(app, path.display().to_string());
                }
            });
            true
        }
        _ => false,
    }
}

/// Opens the project or mesh a file dialog picked
#[cfg(not(target_arch = "wasm32"))]
fn open_picked(app: &mut TextureCraftApp, paths: Vec<std::path::PathBuf>) {
    if let Some(path) = paths.first() {
        open_path(app, &path.display().to_string());
    }
}

/// Asks where to save the project and starts the save with the answer. Each caller is its own dialog
/// request, so Save As and Save a Copy queue separately.
#[cfg(not(target_arch = "wasm32"))]
#[track_caller]
fn ask_save_project(app: &mut TextureCraftApp, cmd: &'static str) {
    let name = crate::web_files::project_file_name(app);
    let request = PickRequest::save("project").filter(tr("TextureCraft project"), &[texturecraft_engine::core::PROJECT_EXT]).file_name(name);

    // Saving a copy cannot satisfy the unsaved-changes prompt
    let for_prompt = app.saving_for_prompt && cmd == "file.saveAs";
    let project_id = app.session.project_id;
    let asked = app.ask_file(request, Bound::Project, move |app, paths| {
        let for_prompt = for_prompt && app.saving_for_prompt && app.session.project_id == project_id;
        let started = paths.first().is_some_and(|p| app.start_save(&p.display().to_string(), cmd != "file.saveCopy", for_prompt, true));

        // A canceled picker or failed start lets the prompt retry
        if for_prompt && !started {
            app.saving_for_prompt = false;
        }
    });

    // Keep the buttons usable if the picker was already queued
    if for_prompt && !asked {
        app.saving_for_prompt = false;
    }
}

/// Reimport the mesh; painted strokes follow the surface when the new mesh's UVs differ.
#[cfg(not(target_arch = "wasm32"))]
fn reimport_mesh(app: &mut TextureCraftApp, path: String) {
    app.run("file.reimportMesh", json!({"path": path, "preserveStrokes": true}));
}

/// Open a project or mesh by path (menus, Recent projects, drag and drop).
#[cfg(not(target_arch = "wasm32"))]
pub fn open_path(app: &mut TextureCraftApp, path: &str) {
    if app.loading() {
        app.toast(tr("A project is already loading"), true);
        return;
    }

    if ask_to_save(app, crate::state::Unsaved::Open(path.into())) {
        return;
    }

    open_project(app, path, Default::default());
}

/// Open a path from a drop, keeping the rest of that drop with its request.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn open_dropped_path(app: &mut TextureCraftApp, path: String, remaining: std::collections::VecDeque<std::path::PathBuf>) {
    if remaining.is_empty() {
        open_path(app, &path);
        return;
    }

    let remaining = std::sync::Arc::new(remaining);
    let pending = crate::state::Unsaved::OpenDropped { path: path.clone(), remaining: remaining.clone() };
    if !ask_to_save(app, pending) {
        open_project(app, &path, std::sync::Arc::unwrap_or_clone(remaining));
    }
}

/// Open a checked recovery selection, or keep it for revalidation after the save prompt
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn recover_path(app: &mut TextureCraftApp, copy: texturecraft_engine::autosave_cmds::AutosaveCopy, version: u64) {
    let copy = std::sync::Arc::new(copy);
    if ask_to_save(app, crate::state::Unsaved::Recover { copy: std::sync::Arc::clone(&copy), version }) {
        return;
    }

    finish_recovery_open(app, &copy, version);
}

#[cfg(not(target_arch = "wasm32"))]
fn finish_recovery_open(app: &mut TextureCraftApp, copy: &texturecraft_engine::autosave_cmds::AutosaveCopy, version: u64) {
    let claim = match texturecraft_engine::copy_claim::CopyClaim::take(std::path::Path::new(&copy.path)) {
        Ok(Some(claim)) => claim,
        Ok(None) => {
            app.toast(tr("The autosave copy is in use. Try again."), true);
            app.recovery_failed(&copy.path);
            return;
        }
        Err(error) => {
            app.toast(trf("Could not read the autosave copy: {error}", &[("error", &error)]), true);
            app.recovery_failed(&copy.path);
            return;
        }
    };

    if crate::autosave_recovery::checked_version(app, copy, Some(version)).is_some() && !app.start_recovery_load(&copy.path, claim) {
        app.recovery_failed(&copy.path);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn open_project(app: &mut TextureCraftApp, path: &str, remaining: std::collections::VecDeque<std::path::PathBuf>) {
    let after = crate::background_load::AfterLoad::Open { path: path.into() };
    if !app.start_load(json!({"path": path}), after, remaining) {
        app.recovery_failed(path);
    }
}

/// In the browser, Open and Import use the file picker and Save downloads the project.
#[cfg(target_arch = "wasm32")]
pub fn file_action(app: &mut TextureCraftApp, _ctx: &egui::Context, id: &str) -> bool {
    // PLAN: assumed chrome-w16's `web_files::{open, open_sample_project, import_images, import_material}(app: &mut TextureCraftApp)` (ch.A14 `ask_contents`)
    match id {
        "file.open" => crate::web_files::open(app),
        "project.sample" => crate::web_files::open_sample_project(app),
        "file.importResources" | "resource.import" => crate::web_files::import_images(app),
        "material.load" => crate::web_files::import_material(app),
        "file.save" | "file.saveAs" | "file.saveCopy" => crate::web_files::save_project(app),
        "file.exportMesh" => app.ui.windows.export_mesh = true,
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_template_name_keeps_dots_and_loses_only_json() {
        assert_eq!(super::template_name_of("Metal v1.2.json"), "Metal v1.2");
        assert_eq!(super::template_name_of("Metal v1.2"), "Metal v1.2");
        assert_eq!(super::template_name_of("wood.2k.JSON"), "wood.2k");
        assert_eq!(super::template_name_of("plain"), "plain");
    }

    use egui::vec2;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    use super::*;
    use crate::state::Unsaved;

    /// The question's English replies
    const REPLIES: [&str; 3] = ["Save", "Don't save", "Cancel"];

    fn harness() -> Harness<'static, TextureCraftApp> {
        harness_at_size(vec2(1600.0, 960.0), |_| {})
    }

    fn harness_at_size(size: egui::Vec2, arrange: impl FnOnce(&mut TextureCraftApp)) -> Harness<'static, TextureCraftApp> {
        let session = texturecraft_engine::sample_session(256, 64).unwrap();
        let mut h = Harness::builder().with_size(size).with_context_setup(crate::framework::install_headless).build_eframe(|cc| {
            let mut app = TextureCraftApp::new(cc, session);
            arrange(&mut app);
            app
        });

        // Match English labels independently of the system locale
        h.state_mut().ui.prefs.language = "en".into();
        h.run_steps(2);
        h
    }

    #[test]
    fn about_is_a_single_page_with_one_version_prefix() {
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut h = harness();
        let ctx = h.ctx.clone();
        open_about(h.state_mut(), &ctx);
        h.run_steps(2);

        let version = trf("Version {version}", &[("version", &crate::os_window::display_version())]);
        assert!(h.query_all_by_label("Contributors").count() == 0, "the single-page dialog has no contributor tab");
        assert!(h.query_all_by_label("Models").count() == 0, "the single-page dialog has no models tab");
        assert!(h.get_all_by_label(&version).count() > 0, "the version is prefixed exactly once");
        assert!(h.query_all_by_label_contains("Version Version ").count() == 0, "the framework must not add a second prefix");

        let version = h.get_by_label(&version).rect();
        let discord = h.get_by_role_and_label(egui::Role::Link, "Join the ArtCraft community on Discord").rect();
        assert!((version.center().x - discord.center().x).abs() < 2.0, "the version and links share the centered column");
    }

    #[test]
    fn about_centers_its_title_and_keeps_the_credit_visible_in_a_narrow_window() {
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut h = harness_at_size(vec2(380.0, 600.0), |app| crate::docking::toggle_panel(app, crate::docking::Panel::Assets));
        let ctx = h.ctx.clone();
        open_about(h.state_mut(), &ctx);
        h.run_steps(3);

        let title = tr("About TextureCraft");
        let credit = tr("Made by the ArtCraft team and community.");
        let dialog = h.get_by_role_and_label(egui::Role::Dialog, title).rect();
        h.get_by_role_and_label(egui::Role::Button, "Close");
        assert!(h.query_by_label(credit).is_some(), "the complete credit has an accessible name");

        let mut paint: Vec<_> = h.output().shapes.iter().map(|shape| (&shape.shape, shape.clip_rect, shape.transform_after_tessellation)).collect();
        let mut title_bounds = None;
        let mut credit_visible = false;
        while let Some((shape, clip, transform)) = paint.pop() {
            match shape {
                egui::Shape::Vec(children) => paint.extend(children.iter().map(|child| (child, clip, transform))),
                egui::Shape::PaintChunk(children) => paint.extend(
                    children.iter().map(|child| (&child.shape, clip.intersect(transform * child.clip_rect), transform * child.transform_after_tessellation)),
                ),
                egui::Shape::Text(text) if text.galley.text() == title || text.galley.text() == credit => {
                    let bounds = transform * shape.visual_bounding_rect();
                    if !bounds.is_positive() || !clip.expand(1.0).contains_rect(bounds) || !dialog.expand(1.0).contains_rect(bounds) {
                        continue;
                    }
                    if text.galley.text() == title {
                        title_bounds = Some(bounds);
                    } else {
                        // The source galley text can remain whole even when the final glyphs were elided
                        credit_visible |= text.galley.rows.last().and_then(|row| row.glyphs.last()).is_some_and(|glyph| glyph.chr == '.');
                    }
                }
                _ => {}
            }
        }
        let title_bounds = title_bounds.expect("the title paints fully inside the dialog");
        assert!((title_bounds.center().x - dialog.center().x).abs() < 2.0, "the title is centered over the full dialog");
        assert!(credit_visible, "the credit paints through its last character without clipping");
    }

    #[test]
    fn about_links_open_in_new_tabs() {
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut h = harness();
        let ctx = h.ctx.clone();
        open_about(h.state_mut(), &ctx);
        h.run_steps(2);

        h.get_by_role_and_label(egui::Role::Link, "Join the ArtCraft community on Discord").click();
        h.step();
        let opened = h.output().platform_output.commands.clone();
        assert!(
            opened.contains(&egui::OutputCommand::OpenUrl(egui::OpenUrl::new_tab("https://discord.gg/artcraft"))),
            "the Discord link opens in a new browser tab"
        );
    }

    #[test]
    fn mode_buttons_use_the_menu_names_and_shortcuts() {
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut h = harness();
        h.run_steps(2);
        h.ctx.all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);

        for label in ["Bake Mesh Maps (F8)", "Painting (F9)", "Rendering (path traced) (F10)"] {
            let button = h.get_by_label(label);
            let tooltip_count = h.query_all_by_label(label).count();
            button.hover();
            h.run_steps(6);
            assert_eq!(h.query_all_by_label(label).count(), tooltip_count + 1, "hovering exposes the expected tooltip: {label}");
        }
    }

    /// The file picker waiting now is answered as cancelled
    fn cancel_pending_pick(h: &mut Harness<'static, TextureCraftApp>) {
        assert!(h.state().framework_host.files().pending_pick().is_some(), "a picker waits to be answered");
        let ctx = h.ctx.clone();
        let reply = crate::control::handle(h.state_mut(), &ctx, "ui.pick", &json!({"cancel": true}));
        assert!(reply.get("error").is_none(), "{reply}");
    }

    #[test]
    fn the_unsaved_prompt_distinguishes_quitting_and_keeps_cancel_first() {
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for (pending, ending) in [(Unsaved::Quit, "before closing?"), (Unsaved::Command("file.close".into()), "first?")] {
            let mut h = harness();
            let expected = format!("Save the changes to {} {ending}", h.state().session.doc.project.name);
            h.state_mut().session.modified = true;
            assert!(ask_to_save(h.state_mut(), pending));
            h.run_steps(2);

            let dialog = h.get_by_role_and_label(egui::Role::AlertDialog, "Unsaved Changes");
            assert_eq!(dialog.accesskit_node().description().as_deref(), Some(expected.as_str()));
            let [cancel, discard, save] = ["Cancel", "Don't save", "Save"].map(|label| h.get_by_role_and_label(egui::Role::Button, label).rect());
            assert!(cancel.right() <= discard.left() && discard.right() <= save.left(), "Cancel and Don't save stand before Save");

            let buttons = [cancel, discard, save];
            let mut fills = [None; 3];
            let mut paint: Vec<_> = h.output().shapes.iter().map(|shape| (&shape.shape, shape.clip_rect, shape.transform_after_tessellation)).collect();
            while let Some((shape, clip, transform)) = paint.pop() {
                match shape {
                    egui::Shape::Vec(children) => paint.extend(children.iter().map(|child| (child, clip, transform))),
                    egui::Shape::PaintChunk(children) => {
                        paint.extend(
                            children
                                .iter()
                                .map(|child| (&child.shape, clip.intersect(transform * child.clip_rect), transform * child.transform_after_tessellation)),
                        );
                    }
                    egui::Shape::Rect(face) if face.fill.a() > 0 => {
                        let bounds = transform * face.rect;
                        for (fill, button) in fills.iter_mut().zip(buttons) {
                            if clip.contains(button.center()) && button.expand(2.0).contains_rect(bounds) && bounds.expand(2.0).contains_rect(button) {
                                *fill = Some(face.fill);
                            }
                        }
                    }
                    _ => {}
                }
            }
            let [Some(cancel_fill), Some(discard_fill), Some(save_fill)] = fills else { panic!("all three actions paint filled faces") };
            assert_eq!(cancel_fill, discard_fill, "Cancel and Don't save use the same neutral fill");
            assert_ne!(save_fill, cancel_fill, "Save uses the primary fill");
        }
    }

    #[test]
    fn settings_and_export_titles_paint_at_their_dialog_centers() {
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for (title, settings) in [("Settings", true), ("Export textures", false)] {
            let mut h = harness();
            h.state_mut().ui.windows.settings = settings;
            h.state_mut().ui.windows.export = !settings;
            h.run_steps(4);

            let dialog = h.get_by_role_and_label(egui::Role::Dialog, title).rect();
            let mut paint: Vec<_> = h.output().shapes.iter().map(|shape| (&shape.shape, shape.clip_rect, shape.transform_after_tessellation)).collect();
            let mut heading: Option<egui::Rect> = None;
            while let Some((shape, clip, transform)) = paint.pop() {
                match shape {
                    egui::Shape::Vec(children) => paint.extend(children.iter().map(|child| (child, clip, transform))),
                    egui::Shape::PaintChunk(children) => paint.extend(
                        children
                            .iter()
                            .map(|child| (&child.shape, clip.intersect(transform * child.clip_rect), transform * child.transform_after_tessellation)),
                    ),
                    egui::Shape::Text(text) if text.galley.text() == title => {
                        let bounds = transform * shape.visual_bounding_rect();
                        if bounds.is_positive()
                            && clip.expand(1.0).contains_rect(bounds)
                            && dialog.expand(1.0).contains_rect(bounds)
                            && heading.is_none_or(|previous| bounds.top() < previous.top())
                        {
                            heading = Some(bounds);
                        }
                    }
                    _ => {}
                }
            }
            let heading = heading.unwrap_or_else(|| panic!("{title} paints inside the dialog"));
            assert!((heading.center().x - dialog.center().x).abs() < 2.0, "{title} is centered over the dialog");
        }
    }

    #[test]
    fn a_canceled_save_dialog_does_not_answer_the_prompt() {
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut h = harness();
        let app = h.state_mut();
        app.ui.windows.unsaved = Some(Unsaved::Quit);

        // A script saved the project while the dialog was open
        app.session.modified = false;
        app.saving_for_prompt = true;
        ask_save_project(app, "file.saveAs");
        cancel_pending_pick(&mut h);
        h.run_steps(3);
        assert_eq!(h.state().ui.windows.unsaved, Some(Unsaved::Quit), "the prompt still waits for an answer");
    }

    #[test]
    fn the_prompts_buttons_wait_for_its_save_dialog() {
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut h = harness();
        let app = h.state_mut();
        app.ui.windows.unsaved = Some(Unsaved::Quit);
        app.session.modified = true;
        h.run_steps(2);
        for label in REPLIES {
            assert!(!h.get_by_role_and_label(egui::Role::Button, label).accesskit_node().is_disabled(), "{label} answers while no save runs");
        }
        h.state_mut().saving_for_prompt = true;
        h.run_steps(2);
        for label in REPLIES {
            assert!(h.get_by_role_and_label(egui::Role::Button, label).accesskit_node().is_disabled(), "{label} waits for the save");
        }
        h.state_mut().saving_for_prompt = false;
        h.run_steps(2);
        for label in REPLIES {
            assert!(!h.get_by_role_and_label(egui::Role::Button, label).accesskit_node().is_disabled(), "{label} answers again");
        }
    }

    #[test]
    fn a_save_a_copy_answer_does_not_end_the_prompts_wait() {
        // The harness draws the UI, and the i18n tests switch the process-wide language to ones its fonts cannot draw
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut h = harness();
        let app = h.state_mut();
        app.saving_for_prompt = true;
        ask_save_project(app, "file.saveCopy");
        cancel_pending_pick(&mut h);
        h.run_steps(3);
        assert!(h.state().saving_for_prompt, "only the prompt's own Save As ends the wait");
    }

    #[test]
    fn a_save_as_already_on_its_way_ends_the_prompts_wait() {
        // The harness draws the UI, and the i18n tests switch the process-wide language to ones its fonts cannot draw
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut h = harness();
        let app = h.state_mut();

        // One call site, as File › Save As and the prompt's Save share one
        for waiting in [false, true] {
            app.saving_for_prompt = waiting;
            ask_save_project(app, "file.saveAs");
        }
        assert!(app.framework_host.files().pending_pick().is_some(), "the first picker still waits");
        assert!(!app.saving_for_prompt, "the prompt's buttons work again");
    }

    /// A change that lands after the Save dialog saved (a bake finishing that frame) keeps the
    /// question open with buttons that still answer.
    #[test]
    fn a_change_after_the_dialog_saved_leaves_the_prompt_usable() {
        // The harness keeps the process-wide language at English while this asserts on labels
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut h = harness();
        let app = h.state_mut();
        app.ui.windows.unsaved = Some(Unsaved::Quit);
        app.session.modified = true;
        app.prompt_saved = true;
        h.run_steps(2);
        assert_eq!(h.state().ui.windows.unsaved, Some(Unsaved::Quit), "the project has unsaved changes again");
        assert!(!h.state().saving_for_prompt);
        h.get_by_role_and_label(egui::Role::Button, "Cancel").click();
        h.run_steps(2);
        assert!(h.state().ui.windows.unsaved.is_none());
    }
}
