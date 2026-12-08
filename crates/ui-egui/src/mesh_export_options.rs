//! File > Export Mesh asks for the mesh export options first; Export then leads to the file choice

use craft_behavior::IconId;
use craft_ui::choice::{Checkbox, Radio, RadioGroup};
use craft_ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, TooltipSpec};
use craft_ui::display::Icon;
use craft_ui::dialog::Dialog;
use craft_ui::layout::{BodyLayout, RowAlign};
use craft_ui::layout_components::Row;
use craft_ui::primitives::IconSpec;
use craft_ui::sections::{DialogRole, FooterButton};
use egui::Ui;

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};
use crate::project_form::NOT_AVAILABLE;

/// Value of the "Without displacement/tessellation" choice, the only one TextureCraft offers.
const WITHOUT_DISPLACEMENT: u8 = 1;
/// Value of the "With displacement/tessellation" choice.
const WITH_DISPLACEMENT: u8 = 2;
/// Index of the Export button in the dialog's `buttons` array, which `DialogOutput::picked` reports.
const EXPORT: usize = 0;

/// The prompt, while File > Export Mesh waits on it
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut Ui) {
    if app.ui.windows.mesh_export_options != Some(app.session.project_id) {
        app.ui.windows.mesh_export_options = None;
        return;
    }

    let mut open = true;
    let output = Dialog::new(tr("Mesh Export Options"))
        .opened(Bind::bound(&mut open))
        .buttons([FooterButton::new(tr("Export"), DialogRole::Accept), FooterButton::new(tr("Cancel"), DialogRole::Cancel)])
        .show(ui, |ui, _| {
            // TextureCraft exports the mesh as it is: triangulated, without displacement
            RadioGroup::new(tr("Mesh export mode"), Bind::given(WITHOUT_DISPLACEMENT)).show(ui, |ui, _| {
                Radio::new(WITHOUT_DISPLACEMENT).label(tr("Without displacement/tessellation")).show(ui);
                option(
                    ui,
                    tr("Apply triangulation"),
                    Checkbox::new(Bind::given(true)).label(tr("Apply triangulation")).enabled(false).tooltip(TooltipSpec::new(tr("Apply triangulation")).disabled_text(tr(NOT_AVAILABLE))),
                    &[
                        tr("Splits every face with more than three corners into triangles; triangles stay as they are."),
                        tr("TextureCraft keeps meshes as triangles, so the exported mesh is always triangulated."),
                    ],
                );
                option(
                    ui,
                    tr("Recompute vertex normals"),
                    Checkbox::new(Bind::bound(&mut app.ui.mesh_recompute_normals)).label(tr("Recompute vertex normals")),
                    &[
                        tr("Replaces the mesh's vertex normals with newly computed ones in the exported file."),
                        tr("On: smooth area-weighted normals from the exported geometry. Off: the project's stored normals. The project itself is not changed."),
                    ],
                );
                Radio::new(WITH_DISPLACEMENT)
                    .label(tr("With displacement/tessellation"))
                    .enabled(false)
                    .tooltip(TooltipSpec::new(tr("With displacement/tessellation")).disabled_text(tr(NOT_AVAILABLE)))
                    .show(ui);
            });
        });

    if output.closed.is_some() || !open {
        app.ui.windows.mesh_export_options = None;
    }
    if output.picked == Some(EXPORT) {
        let ctx = ui.ctx().clone();
        crate::windows::file_action(app, &ctx, "file.exportMesh");
    }
}

/// An option row under the "Without displacement" choice: the check box at the start edge, inset as a child of the radio,
/// and an info icon at the end edge whose tooltip holds the paragraphs `info`, separated by a blank line. The icon is
/// named for its option, so each one is told apart.
fn option(ui: &mut Ui, name: &str, check: impl craft_ui::contract::Show, info: &[&str]) {
    // PLAN: assumed `Props::child_level(self, level: u8) -> Self`, the framework's child inset role (decision 20, controls-w1)
    // PLAN: assumed `Row::layout(BodyLayout)`, forwarded from `ContainerProps::layout`, with `BodyLayout`/`RowAlign` in `craft_ui::layout`
    Row::new().child_level(1).layout(BodyLayout::row().align(RowAlign::SpaceBetween)).show(ui, |ui, _| {
        check.show(ui);
        Icon::new(IconSpec::svg(IconId::new("info")))
            .label(trf("About {option}", &[("option", name)]))
            .tooltip(TooltipSpec::new(info.join("\n\n")))
            .show(ui);
    });
}
