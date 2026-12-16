//! File > Export Mesh asks for the mesh export options first; Export then leads to the file choice

use egui::Ui;

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::theme::Tokens;

/// Indent of an option's checkbox under its choice
const OPTION_INDENT: f32 = 20.0;

/// Width of the Cancel and Export buttons
const BUTTON_WIDTH: f32 = 110.0;

/// The reference dialog's content width
const DIALOG_WIDTH: f32 = 500.0;

/// Width of an info icon's tooltip, as in the reference
const INFO_TOOLTIP_WIDTH: f32 = 250.0;

/// Gap between the two option groups, as in the reference
const GROUP_GAP: f32 = 25.0;

/// The prompt, while File > Export Mesh waits on it
pub(crate) fn show(app: &mut TextureCraftApp, ctx: &egui::Context) {
    if app.ui.windows.mesh_export_options != Some(app.session.project_id) {
        app.ui.windows.mesh_export_options = None;
        return;
    }

    let mut open = true;
    let (mut export, mut cancel) = (false, false);
    let has_polygons = app.session.mesh_has_polygons();
    let can_displace = app.session.mesh_has_displacement();
    let mut displaced = can_displace && app.ui.mesh_export_displaced;
    crate::windows::dialog(ctx, "mesh_export_options", tr("Mesh Export Options"), &mut open).show(ctx, |ui| {
        ui.set_width(DIALOG_WIDTH);

        if ui.radio(!displaced, tr("Without displacement/tessellation")).clicked() {
            displaced = false;
        }
        let mut triangulated = displaced || !has_polygons || !app.ui.mesh_preserve_polygons;
        let triangulation_disabled = if displaced {
            Some(tr("The displaced surface is tessellated into triangles."))
        } else {
            (!has_polygons).then(|| tr("This mesh contains only triangles."))
        };
        option(
            ui,
            &mut triangulated,
            triangulation_disabled,
            tr("Apply triangulation"),
            &[
                tr("Splits every face with more than three corners into triangles; triangles stay as they are."),
                tr("Off keeps the original polygons in OBJ and USD where the UVs allow it. GLB always uses triangles because it cannot store polygon faces."),
            ],
        );
        if triangulation_disabled.is_none() {
            app.ui.mesh_preserve_polygons = !triangulated;
        }
        let mut recompute = displaced || app.ui.mesh_recompute_normals;
        option(
            ui,
            &mut recompute,
            displaced.then(|| tr("Displaced exports always compute normals from the exported surface.")),
            tr("Recompute vertex normals"),
            &[
                tr("Replaces the mesh's vertex normals with newly computed ones in the exported file."),
                tr("On: smooth area-weighted normals from the exported geometry. Off: the project's stored normals. The project itself is not changed."),
            ],
        );
        if !displaced {
            app.ui.mesh_recompute_normals = recompute;
        }
        ui.add_space(GROUP_GAP);
        if ui
            .add_enabled(can_displace, egui::RadioButton::new(displaced, tr("With displacement/tessellation")))
            .on_disabled_hover_text(tr("Enable displacement in the 3D view and choose a texture set with nonzero displacement strength."))
            .clicked()
        {
            displaced = true;
        }
        ui.add_space(8.0);

        // One row keeps the window to its contents; a bare right-to-left layout fills the screen height
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let size = egui::vec2(BUTTON_WIDTH, ui.spacing().interact_size.y);
                export = ui.add(egui::Button::new(tr("Export")).min_size(size)).clicked();
                cancel = ui.add(egui::Button::new(tr("Cancel")).min_size(size)).clicked();
            });
        });
    });

    app.ui.mesh_export_displaced = displaced;
    if export {
        app.ui.windows.mesh_export_options = None;
        crate::windows::file_action(app, ctx, "file.exportMesh");
    } else if cancel || !open {
        app.ui.windows.mesh_export_options = None;
    }
}

/// An option under a choice, with an info icon at the row's right
/// end whose tooltip has the paragraphs `info`.
fn option(ui: &mut Ui, checked: &mut bool, disabled_reason: Option<&str>, label: &str, info: &[&str]) {
    ui.horizontal(|ui| {
        ui.add_space(OPTION_INDENT);
        if let Some(reason) = disabled_reason {
            ui.add_enabled(false, egui::Checkbox::new(checked, label)).on_disabled_hover_text(reason);
        } else {
            ui.checkbox(checked, label);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let icon = ui.label(egui::RichText::new(egui_phosphor::regular::INFO).color(Tokens::get(ui.ctx()).text_dim));
            icon.on_hover_ui(|ui| {
                ui.set_max_width(INFO_TOOLTIP_WIDTH);
                for (k, paragraph) in info.iter().enumerate() {
                    if k > 0 {
                        ui.add_space(ui.text_style_height(&egui::TextStyle::Body));
                    }
                    ui.label(*paragraph);
                }
            });
        });
    });
}
