//! Sections and fields that New Project and Edit > Project Configuration share: the settings the engine does not
//! have yet (shown disabled, with a hint that says so), the UV tile layout, physical size and colour management.

use craft::behavior::{IconId, Proposal};
use craft::ui::buttons::IconButton;
use craft::ui::choice::{Checkbox, Radio, RadioGroup};
use craft::ui::contract::{Bind, Entry, FieldLayout, InspectorLabelColumn, Props, Show as _, ShowContainer as _, TooltipSpec};
use craft::ui::display::{Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout::RowAlign;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Label;
use craft::ui::sections::{HeaderStrength, Section};
use craft::ui::style::TypeRole;
use craft::ui::text::TextField;
use egui::Ui;

pub use crate::color_management::ColorManagement;
use crate::i18n::{n_, tr, trf};

/// Hint of a control whose function TextureCraft does not have yet.
pub(crate) const NOT_AVAILABLE: &str = n_("Not available yet");

/// Hint of the Color management dropdown while OpenColorIO is chosen.
pub const OCIO_NOT_AVAILABLE: &str = n_("OpenColorIO is not available yet. The project uses Legacy.");

/// Each colour management mode with the id automation reads and sets it by.
pub(crate) const COLOR_MANAGEMENT_IDS: [(ColorManagement, &str); 2] = [(ColorManagement::Legacy, "legacy"), (ColorManagement::OpenColorIo, "openColorIo")];

/// Give the project forms one control start, including fields in separately measured sections.
pub(crate) fn project_label_column(ui: &Ui) -> InspectorLabelColumn {
    let labels = [
        tr("Document resolution (px)"),
        tr("Normal map format"),
        tr("Working color space"),
        tr("Configuration file"),
        tr("OpenColorIO configuration"),
        tr("Standard sRGB color space"),
        tr("Floating point images"),
    ];
    let width = labels.into_iter().map(|label| Text::new(label).role(TypeRole::Label).measure_in(ui, Proposal::Ideal).x).fold(0.0, f32::max);
    InspectorLabelColumn::at_least(width)
}

/// Shows a focusable, named explanation of a form field or section.
pub(crate) fn show_info_icon(ui: &mut Ui, label: String, info: String) {
    let accessible_name = trf("{field} information", &[("field", &label)]);
    IconButton::new(IconId::new("info")).label(accessible_name).tooltip(TooltipSpec::new(info)).show(ui);
}

/// A form field whose explanation is available from an information icon rather than taking space below its control.
pub(crate) fn info_field(label: String, info: String) -> Field<'static> {
    Field::new(label.clone()).trailing(move |ui, _| show_info_icon(ui, label.clone(), info.clone()))
}

/// Keep a disabled option's label muted while leaving its explanation available to the keyboard.
pub(crate) fn option_with_info<R>(ui: &mut Ui, label: &'static str, info: &'static str, enabled: bool, mut control: impl FnMut(&mut Ui) -> R) -> Option<R> {
    Row::new()
        .fill_width()
        .align(RowAlign::SpaceBetween)
        .show(ui, |ui, _| {
            let option = Field::new(label).layout(FieldLayout::After).enabled(enabled).show(ui, |ui, _| control(ui)).inner;
            show_info_icon(ui, label.to_owned(), info.to_owned());
            option
        })
        .inner
        .flatten()
}

/// `control` disabled, with the not-available hint as its tooltip.
pub(crate) fn unavailable<C: Props>(control: C) -> C {
    control.enabled(false).tooltip(tr(NOT_AVAILABLE))
}

/// "Compute tangent space per fragment", shown as the fixed mode it is: ticked and disabled. The 3D view, renderer and
/// baker reconstruct the bitangent from the interpolated normal and tangent at each sample.
pub(crate) fn tangent_space_field(ui: &mut Ui) {
    unavailable(Checkbox::new(Bind::given(true)).label(tr("Compute tangent space per fragment")))
        .description(tr("Compute the tangent space of normal maps per pixel instead of per vertex"))
        .show(ui);
}

/// The UV tile workflow radios under "Use UV Tile workflow": per material (what the UV tile workflow does) or one
/// texture set per tile (not available yet). `enabled` while the workflow can be chosen and is on; `reason` says why
/// it cannot while it is not.
pub(crate) fn uv_layout_radios(ui: &mut Ui, enabled: bool, reason: Label) {
    let together_info = tr("Each material keeps its UV tiles in one texture set, and strokes paint across tiles");
    let separate_info = tr("Each UV tile becomes a texture set of its own");
    Stack::new().indent(1).fill_width().show(ui, |ui, _| {
        RadioGroup::new(tr("UV tile layout"), Bind::given(true)).show(ui, |ui, _| {
            option_with_info(ui, tr("Keep UV tiles together per material"), together_info, enabled, |ui| {
                let together = Radio::new(true).enabled(enabled);
                let together = if enabled { together.tooltip(together_info) } else { together.tooltip(reason.clone()).description(together_info) };
                together.show(ui);
            });
            option_with_info(ui, tr("Use a separate texture set for each tile"), separate_info, false, |ui| {
                unavailable(Radio::new(false)).description(separate_info).show(ui);
            });
        });
    });
}

/// Import settings ▸ Auto-unwrap and its options. Meshes without UVs are always unwrapped, so the box is ticked;
/// turning it off and the options are not available yet.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn auto_unwrap_field(ui: &mut Ui) {
    option_with_info(ui, tr("Auto-unwrap"), tr("Generate UVs for meshes that have none"), false, |ui| {
        Row::new().show(ui, |ui, _| {
            unavailable(Checkbox::new(Bind::given(true))).description(tr("Generate UVs for meshes that have none")).show(ui);
            unavailable(craft::ui::buttons::Button::new(tr("Auto-unwrap options"))).show(ui);
        });
    });
}

/// The Physical size section: the mesh file's own unit scale is what TextureCraft uses; a custom scale and
/// physical-size fill layers are not available yet. `id` keeps the section's open state apart per window; `open` is
/// whether it starts open.
pub(crate) fn physical_size_section(ui: &mut Ui, id: &str, open: bool) {
    Section::new(tr("Physical size"))
        .id_salt(id)
        .initially_open(open)
        .description(tr("The real-world size of one unit of the mesh"))
        .controls(|ui, _| {
            show_info_icon(ui, tr("Physical size").to_owned(), tr("The real-world size of one unit of the mesh").to_owned());
        })
        .show(ui, |ui, _| {
            let scale: Bind<'_, bool> = Bind::given(true);
            RadioGroup::new(tr("Unit scale"), scale).show(ui, |ui, _| {
                info_field(tr("Use the mesh file’s unit scale").to_owned(), tr("Use the unit scale stored in the mesh file").to_owned())
                    .layout(FieldLayout::After)
                    .show(ui, |ui, _| {
                        Radio::new(true).tooltip(tr("Use the unit scale stored in the mesh file")).show(ui);
                    });
                info_field(tr("Custom unit scale").to_owned(), tr("Set the size of one unit yourself").to_owned()).layout(FieldLayout::After).show(
                    ui,
                    |ui, _| {
                        unavailable(Radio::new(false)).description(tr("Set the size of one unit yourself")).show(ui);
                    },
                );
            });
            Field::new(tr("1 unit =")).show(ui, |ui, _| {
                Row::new().show(ui, |ui, _| {
                    unavailable(TextField::new(tr("1 unit ="), Bind::given(String::new()))).show(ui);
                    Text::new(tr("cm")).show(ui);
                });
            });
            info_field(
                tr("Scale material fills in real-world units").to_owned(),
                tr("Fill layers of applied materials are scaled in physical size instead of UV space").to_owned(),
            )
            .layout(FieldLayout::After)
            .show(ui, |ui, _| {
                unavailable(Checkbox::new(Bind::given(false)))
                    .description(tr("Fill layers of applied materials are scaled in physical size instead of UV space"))
                    .show(ui);
            });
        });
}

/// Rows of the OpenColorIO settings: (label, shown value, info). They are not available yet.
const OCIO_CONFIGURATION: [(&str, &str, Option<&str>); 1] =
    [(n_("OpenColorIO configuration"), "ACES 2.0", Some(n_("The OpenColorIO configuration that defines the color spaces")))];
const OCIO_IMPORT: [(&str, &str, Option<&str>); 4] = [
    (n_("8 bit images"), "sRGB Encoded Rec.709 (sRGB)", None),
    (n_("16 bit images"), "sRGB Encoded Rec.709 (sRGB)", None),
    (n_("Floating point images"), "Linear Rec.709 (sRGB)", None),
    (n_("Auto detect color spaces"), n_("Parse file name"), Some(n_("Read an imported image's color space from its file name"))),
];
const OCIO_EXPORT: [(&str, &str, Option<&str>); 3] = [
    (n_("8 bit images"), "sRGB Encoded Rec.709 (sRGB)", None),
    (n_("16 bit images"), "sRGB Encoded Rec.709 (sRGB)", None),
    (n_("Floating point images"), "ACEScg", None),
];

/// A field showing `value` in a dropdown that cannot be opened, with the not-available hint.
fn disabled_select(ui: &mut Ui, id: &str, label: &'static str, value: &'static str, info: Option<&'static str>) {
    let entries = [Entry::new((), value)];
    let field = Field::new(label);
    let field = match info {
        Some(info) => info_field(label.to_owned(), info.to_owned()),
        None => field,
    };
    field.show(ui, |ui, _| {
        unavailable(Select::new(label, Bind::given(()), &entries)).id_salt((id, label)).show(ui);
    });
}

/// The rows of one OpenColorIO table, under the caption `title`.
fn ocio_rows(ui: &mut Ui, id: &str, title: &'static str, rows: &[(&'static str, &'static str, Option<&'static str>)]) {
    Section::fixed(title).strength(HeaderStrength::Caption).show(ui, |ui, _| {
        for &(label, value, info) in rows {
            disabled_select(ui, id, tr(label), tr(value), info.map(tr));
        }
    });
}

/// The Color management section. `value` is the dropdown's choice: Legacy shows the working color space. OpenColorIO
/// previews disabled settings while the project continues to use Legacy. `id` keeps the section's open state apart
/// per window.
pub(crate) fn color_management_section(ui: &mut Ui, id: &str, value: &mut ColorManagement) {
    let modes: Vec<Entry<ColorManagement>> = COLOR_MANAGEMENT_IDS.iter().map(|(mode, _)| Entry::new(*mode, tr(mode.label()))).collect();
    Section::new(tr("Color management")).id_salt(id).show(ui, |ui, _| {
        Section::fixed(tr("Configuration")).strength(HeaderStrength::Caption).show(ui, |ui, _| {
            info_field(tr("Color management").to_owned(), tr("Legacy works in linear sRGB. OpenColorIO manages color through a configuration").to_owned())
                .show(ui, |ui, _| {
                    let open_color_io = *value == ColorManagement::OpenColorIo;
                    let select = Select::new(tr("Color management"), Bind::bound(&mut *value), &modes);
                    let select = if open_color_io { select.tooltip(tr(OCIO_NOT_AVAILABLE)) } else { select };
                    select.show(ui);
                });
            if *value == ColorManagement::OpenColorIo {
                for (label, shown, info) in OCIO_CONFIGURATION {
                    disabled_select(ui, id, tr(label), tr(shown), info.map(tr));
                }
                info_field(tr("Configuration file").to_owned(), tr("A custom OpenColorIO configuration file").to_owned()).show(ui, |ui, _| {
                    unavailable(TextField::new(tr("Configuration file"), Bind::given(String::new()))).show(ui);
                });
            }
        });

        let open_color_io = *value == ColorManagement::OpenColorIo;
        Section::fixed(tr("Color settings")).strength(HeaderStrength::Caption).show(ui, |ui, _| {
            let working_space = if open_color_io { "ACEScg" } else { "Linear - sRGB Chrominance (ITU-R BT.709)" };
            info_field(tr("Working color space").to_owned(), tr("The color space layers are blended in").to_owned()).value(working_space).show(ui, |ui, _| {
                Text::new(working_space).shade(Shade::Normal).show(ui);
            });
            if open_color_io {
                disabled_select(ui, id, tr("Standard sRGB color space"), "sRGB Encoded Rec.709 (sRGB)", Some(tr("The color space of sRGB images and colors")));
            }
        });
        if !open_color_io {
            return;
        }

        ocio_rows(ui, id, tr("Bitmap import color space defaults"), &OCIO_IMPORT);
        Section::fixed(tr("Materials")).strength(HeaderStrength::Caption).show(ui, |ui, _| {
            disabled_select(
                ui,
                id,
                tr("Material color space default"),
                "sRGB Encoded Rec.709 (sRGB)",
                Some(tr("The color space of material inputs that do not state one")),
            );
        });
        ocio_rows(ui, id, tr("Export color spaces"), &OCIO_EXPORT);
    });
}
