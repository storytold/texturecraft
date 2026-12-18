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

#[cfg(not(target_arch = "wasm32"))]
const FORMATS: &[(&str, &str)] = &[
    ("obj", "Wavefront OBJ with MTL, textures alongside"),
    ("glb", "glTF binary with textures"),
    ("usdz", "USDZ with textures"),
    ("usda", "USD text, textures alongside"),
    ("usdc", "USD binary, textures alongside"),
];

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn native_mesh_format(selected: Option<&str>) -> (&'static str, &'static str) {
    FORMATS.iter().copied().find(|(extension, _)| Some(*extension) == selected).unwrap_or(FORMATS[0])
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn mesh_export_picker_only_offers_formats_with_pinned_writers() {
        assert_eq!(FORMATS.iter().map(|(extension, _)| *extension).collect::<Vec<_>>(), ["obj", "glb", "usdz", "usda", "usdc"]);
        for unavailable in ["gltf", "fbx", "dae", "ply"] {
            assert_eq!(native_mesh_format(Some(unavailable)).0, "obj", "{unavailable} is not selectable");
        }
    }
}

/// Open options for the current project. A new dialog needs its own overwrite consent.
pub(crate) fn open(app: &mut TextureCraftApp) {
    let project = Some(app.session.project_id);
    #[cfg(not(target_arch = "wasm32"))]
    {
        app.ui.mesh_export_overwrite &= app.ui.windows.mesh_export_options == project;
    }
    app.ui.windows.mesh_export_options = project;
}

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
    #[cfg(not(target_arch = "wasm32"))]
    let format_only_triangles = native_mesh_format(app.ui.mesh_export_format.as_deref()).0 == "glb";
    #[cfg(target_arch = "wasm32")]
    let format_only_triangles = false;
    crate::windows::dialog(ctx, "mesh_export_options", tr("Mesh Export Options"), &mut open).show(ctx, |ui| {
        ui.set_width(DIALOG_WIDTH);

        if ui.radio(!displaced, tr("Without displacement/tessellation")).clicked() {
            displaced = false;
        }
        let mut triangulated = displaced || format_only_triangles || !has_polygons || !app.ui.mesh_preserve_polygons;
        let triangulation_disabled = if displaced {
            Some(tr("The displaced surface is tessellated into triangles."))
        } else if format_only_triangles {
            Some(tr("glTF formats always use triangles."))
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
                tr("Off keeps the original polygons where the UVs allow it. glTF and GLB always use triangles because glTF cannot store polygon faces."),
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

        #[cfg(not(target_arch = "wasm32"))]
        {
            let (selected_format, selected_label) = native_mesh_format(app.ui.mesh_export_format.as_deref());
            egui::ComboBox::from_label(tr("File format")).selected_text(tr(selected_label)).show_ui(ui, |ui| {
                for &(extension, label) in FORMATS {
                    if ui.selectable_label(selected_format == extension, tr(label)).clicked() {
                        app.ui.mesh_export_format = Some(extension.into());
                    }
                }
            });
            app.ui.mesh_export_overwrite = false;
        }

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
    #[cfg(not(target_arch = "wasm32"))]
    if export || cancel || !open {
        app.ui.mesh_export_overwrite = false;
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
