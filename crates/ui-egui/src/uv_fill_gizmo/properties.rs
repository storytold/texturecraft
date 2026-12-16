use egui_phosphor::regular as ic;
use serde_json::{Value, json};
use texturecraft_engine::core::Projection;

use crate::TextureCraftApp;
use crate::fill_panel::run_projection;
use crate::i18n::tr;
use crate::property_sheet::{NumberField, PropertySheet};

const PIVOT_FIELD_SPEED: f32 = 0.005;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum HandleSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl HandleSize {
    const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    fn label(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }

    pub(super) fn radius(self) -> f32 {
        match self {
            Self::Small => 3.5,
            Self::Medium => 5.0,
            Self::Large => 7.0,
        }
    }
}

/// View preferences, independent of the project's 3D projection gizmo visibility.
#[derive(Clone, Copy, Default)]
pub(super) struct Settings {
    pub(super) visible: bool,
    pub(super) size: HandleSize,
}

impl Settings {
    pub(super) fn get(ctx: &egui::Context) -> Self {
        ctx.data(|data| data.get_temp(egui::Id::unique("uv_fill_gizmo_settings"))).unwrap_or_default()
    }

    pub(super) fn set(self, ctx: &egui::Context) {
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique("uv_fill_gizmo_settings"), self));
    }
}

pub(crate) fn controls(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>, projection: &Projection, base: &Value) {
    let Projection::Uv { scale, pivot, .. } = projection else { return };
    sheet.section(tr("UV handles"), false);
    let mut settings = Settings::get(sheet.ui.ctx());
    if sheet.check(tr("Show UV handles"), &mut settings.visible) {
        settings.set(sheet.ui.ctx());
    }
    if let Some(size) = sheet.dropdown(tr("Handle size"), settings.size, &HandleSize::ALL, |size| tr(size.label()).to_owned(), None).0 {
        settings.size = size;
        settings.set(sheet.ui.ctx());
    }

    let mut mirror_u = scale[0].is_sign_negative();
    let mut mirror_v = scale[1].is_sign_negative();
    if sheet.check(tr("Mirror U"), &mut mirror_u) {
        run_projection(app, base, json!({"mirrorU": mirror_u}));
    }
    if sheet.check(tr("Mirror V"), &mut mirror_v) {
        run_projection(app, base, json!({"mirrorV": mirror_v}));
    }

    let mut fields: [NumberField<'_>; 2] = std::array::from_fn(|axis| NumberField {
        tag: ["U", "V"][axis],
        tag_color: None,
        value: pivot[axis],
        speed: PIVOT_FIELD_SPEED,
        decimals: 3,
        suffix: "",
    });
    if let Some((_, merge)) = sheet.number_fields(tr("Pivot"), &mut fields, None, false) {
        run_projection(app, base, json!({"uvPivot": fields.map(|field| field.value), "merge": merge}));
    }
    if sheet.button_enabled(ic::ARROW_COUNTER_CLOCKWISE, tr("Reset UV pivot"), false, *pivot != Projection::DEFAULT_UV_PIVOT).clicked() {
        run_projection(app, base, json!({"uvPivot": Projection::DEFAULT_UV_PIVOT}));
    }
}
