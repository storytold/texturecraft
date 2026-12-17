//! The Alpha section of a paint tool's Properties: the alpha's slot with its picker, its Parameters beside a picture of the shape they make, and the Text band

use std::ops::RangeInclusive;

use egui::{Color32, CornerRadius, Painter, Rect, Stroke, Ui, pos2};
use egui_phosphor::regular as ic;
use serde_json::{Value, json};
use texturecraft_engine::Session;
use texturecraft_engine::core::{Channel, CookResolution};
use texturecraft_engine::paint::alpha_params::MAX_ALPHA_CONTRAST;
use texturecraft_engine::paint::alpha_resolution::{AlphaResolution, CUSTOM_FACTORS, MAX_ALPHA_SIDE};
use texturecraft_engine::paint::alpha_variation::{AlphaVariation, MAX_VARIATION_ALPHAS, VariationAlpha, VariationOrder};
use texturecraft_engine::paint::alphas::LibraryAlphaParams;
use texturecraft_engine::paint::{BrushAlpha, BrushSettings, alphas};

use crate::TextureCraftApp;
use crate::alpha_choice::AlphaChoice;
use crate::brush_pictures::alpha_image;
use crate::brush_stroke_preview::BrushStrokePreview;
use crate::i18n::{n_, tr, trf};
use crate::picker_group::PickerGroup;
use crate::picker_tab::PickerTab;
use crate::property_sheet::{PropertySheet, StackSlider};
use crate::resolution_band;
use crate::resource_picker;
use crate::resource_picker_item::ResourcePickerItem;
use crate::theme::Tokens;
use crate::tile_picture::TilePicture;

/// Hardness, Roundness and Size X / Y, in percent
const HARDNESS_PERCENT_RANGE: RangeInclusive<f32> = 0.0..=99.9;
const ROUNDNESS_PERCENT_RANGE: RangeInclusive<f32> = 0.0..=100.0;
const ALPHA_SIZE_PERCENT_RANGE: RangeInclusive<f32> = 5.0..=100.0;

/// Turn of the alpha inside the stamp, in degrees
const ALPHA_ROTATION_RANGE: RangeInclusive<f32> = -360.0..=360.0;

/// The factor a Custom resolution starts at: half the texture set
const DEFAULT_CUSTOM_FACTOR: i8 = -1;

/// The Along stroke orders' names, in [`VariationOrder::ALL`]'s order
const ORDER_NAMES: [&str; 5] = [n_("Single"), n_("Random per stroke"), n_("Random per stamp"), n_("In order per stroke"), n_("In order per stamp")];

/// Rows the text box shows before it scrolls
const TEXT_ROWS: usize = 2;

/// Air inside the text box, around its words
const TEXT_BOX_MARGIN: i8 = 6;

/// Corner radius of the text box, as the sheet's fields
const TEXT_BOX_ROUNDING: u8 = 3;

/// Width of the text box's outline
const TEXT_BOX_OUTLINE_WIDTH: f32 = 1.0;

/// The Alpha section: the alpha's slot, its Resolution and Parameters bands and the Text band
pub(crate) fn alpha_section(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>) {
    alpha_slot(app, sheet);
    resolution_band(app, sheet);
    variation_band(app, sheet);
    parameters_band(app, sheet);

    if sheet.band(tr("Text"), false, None, None).open {
        text_rows(app, sheet);
    }
}

/// The alpha's Resolution: Auto (follows the brush size), the texture set's, or Custom, a factor of the texture set's
fn resolution_band(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>) {
    let tokens = Tokens::get(sheet.ui.ctx());
    let resolution = app.session.tool.brush.alpha_resolution;
    let texture_set = crate::fill_material_panel::texture_set_size(app, crate::fill_material_panel::FALLBACK_TEXTURE_SET_SIZE);
    let side = |factor: i8| CookResolution::Relative(factor).size(texture_set).min(MAX_ALPHA_SIDE);
    let (mode, value) = match resolution {
        AlphaResolution::Auto | AlphaResolution::Legacy => (0, tr("Auto").to_owned()),
        AlphaResolution::TextureSet => (1, format!("{0} × {0}", side(0))),
        AlphaResolution::Custom { factor } => (2, format!("{0} × {0}", side(factor))),
    };
    if !sheet.band(tr("Resolution"), true, None, Some(value.as_str())).open {
        return;
    }

    let used = app.session.tool.brush.uses_alpha_resolution();
    let chosen = sheet.greyed(used, Some(tr("Applies only to library alphas; shapes and pictures keep their own detail")), |sheet| {
        resolution_rows(sheet, resolution, mode, texture_set, &tokens)
    });
    if let Some(chosen) = chosen {
        app.run("tool.brush", json!({ "alphaResolution": chosen }));
    }
}

/// The Resolution band's Mode switch, and Custom's Size: the `alphaResolution` the user picked
fn resolution_rows(sheet: &mut PropertySheet<'_>, resolution: AlphaResolution, mode: usize, texture_set: u32, tokens: &Tokens) -> Option<Value> {
    let modes = [tr("Auto"), tr("Texture Set"), tr("Custom")];
    sheet.info(tr("The side a library alpha is drawn at before it is stamped. Auto matches the stroke's size; a side smaller than the stroke makes its edges coarser, a larger one looks the same."));
    let mut chosen = match sheet.switch(tr("Mode"), &modes, mode) {
        Some(0) => Some(json!("auto")),
        Some(1) => Some(json!("textureSet")),
        Some(_) => Some(json!({ "custom": { "factor": DEFAULT_CUSTOM_FACTOR } })),
        None => None,
    };
    if let AlphaResolution::Custom { factor } = resolution {
        let side = |factor: i8| CookResolution::Relative(factor).size(texture_set).min(MAX_ALPHA_SIDE);
        let factors = || {
            resolution_band::fitting_factors(texture_set)
                .filter(|factor| CUSTOM_FACTORS.contains(factor) && CookResolution::Relative(*factor).size(texture_set) <= MAX_ALPHA_SIDE)
        };
        let name = |factor: i8| format!("{}  ·  {}", resolution_band::factor_name(factor), side(factor));
        let draw = |painter: &Painter, rect: Rect, factor: i8| resolution_band::ratio_picture(painter, rect, factor, true, tokens);
        if let (Some(factor), _) = sheet.dropdown_built(tr("Size"), factor, factors, name, Some(&draw)) {
            chosen = Some(json!({ "custom": { "factor": factor } }));
        }
    }
    chosen
}

/// Alphas changing along the stroke: the order, the seed of a random order, then the alphas, each a slot with its picker, and Add alpha
fn variation_band(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>) {
    let before = app.session.tool.brush.alpha_variation.clone();
    let mut variation = before.clone();
    let order_index = VariationOrder::ALL.iter().position(|order| *order == variation.order).unwrap_or_default();
    let current = tr(ORDER_NAMES.get(order_index).copied().unwrap_or_default()).to_owned();
    let band = sheet.band(tr("Variation"), true, None, Some(current.as_str()));
    if band.open {
        let indices: Vec<usize> = (0..VariationOrder::ALL.len()).collect();
        let name = |index: usize| tr(ORDER_NAMES.get(index).copied().unwrap_or_default()).to_owned();
        if let (Some(index), _) = sheet.dropdown(tr("Along stroke"), order_index, &indices, name, None)
            && let Some(order) = VariationOrder::ALL.get(index)
        {
            variation.order = *order;
        }
        if variation.order.is_random() {
            sheet.seed(tr("Seed"), &mut variation.seed);
        }
        if variation.order != VariationOrder::Single {
            variation_alphas(app, sheet, &mut variation);
        }
    }
    if variation != before {
        app.run("tool.brush", json!({ "alphaVariation": variation }));
    }
}

/// The Variation's alphas card: one slot per alpha (its row picks another, its × removes it), then Add alpha with the same picker
fn variation_alphas(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>, variation: &mut AlphaVariation) {
    let ctx = sheet.ui.ctx().clone();
    let hardness = app.session.tool.brush.hardness;
    sheet.card(&trf("Alphas ({count})", &[("count", &variation.alphas.len())]), None);
    let mut removed = None;
    for (index, entry) in variation.alphas.clone().iter().enumerate() {
        let choice = variation_choice(entry);
        let (name, source, thumbnail) = choice_look(app, &ctx, &choice, None);
        let slot = sheet.slot_in_card(&thumbnail, &name, source, true);
        if slot.clear {
            removed = Some(index);
        }
        let popup = sheet.ui.make_persistent_id(("variation_alpha", index));
        if slot.pick.clicked() {
            resource_picker::toggle(&ctx, popup);
        }
        let tabs = || alpha_tabs(&app.session, hardness);
        if let Some(picked) = resource_picker::show(&slot.pick, popup, &mut app.thumbs, Some(&choice), true, tabs).and_then(|picked| picked_alpha(&picked))
            && let Some(entry) = variation.alphas.get_mut(index)
        {
            *entry = picked;
        }
    }
    if let Some(index) = removed {
        variation.alphas.remove(index);
    }

    let full = variation.alphas.len() >= MAX_VARIATION_ALPHAS;
    let add = sheet.button_enabled(ic::PLUS, tr("Add alpha"), false, !full);
    let popup = sheet.ui.make_persistent_id("variation_alpha_add");
    if add.clicked() {
        resource_picker::toggle(&ctx, popup);
    }
    let tabs = || alpha_tabs(&app.session, hardness);
    if let Some(picked) = resource_picker::show(&add, popup, &mut app.thumbs, None, false, tabs).and_then(|picked| picked_alpha(&picked)) {
        variation.alphas.push(picked);
    }
    sheet.close_card();
}

/// The picker's tile for a Variation alpha
fn variation_choice(entry: &VariationAlpha) -> AlphaChoice {
    match entry {
        VariationAlpha::Shape(shape) => AlphaChoice::Shape(*shape),
        VariationAlpha::Library(id) => alphas::find(id).map_or(AlphaChoice::Shape(BrushAlpha::default()), |alpha| AlphaChoice::Library(alpha.id.as_str())),
        VariationAlpha::Image(name) => AlphaChoice::Image(name.clone()),
    }
}

/// The Variation alpha a picked tile is (Import adds none)
fn picked_alpha(choice: &AlphaChoice) -> Option<VariationAlpha> {
    match choice {
        AlphaChoice::Shape(shape) => Some(VariationAlpha::Shape(*shape)),
        AlphaChoice::Library(id) => Some(VariationAlpha::Library((*id).to_owned())),
        AlphaChoice::Image(name) => Some(VariationAlpha::Image(name.clone())),
        AlphaChoice::Import => None,
    }
}

/// The slot showing the alpha in use; a click opens the picker of shapes, library alphas and images, × goes back to the Round shape
fn alpha_slot(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>) {
    let ctx = sheet.ui.ctx().clone();
    let current = current_choice(&app.session);
    let hardness = app.session.tool.brush.hardness;
    let params = app.session.tool.brush.alpha_library_params.clone();
    let (name, source, thumbnail) = choice_look(app, &ctx, &current, Some(&params));

    // The default Round shape has nothing to clear back to
    let clearable = current != AlphaChoice::Shape(BrushAlpha::default());
    let slot = sheet.slot(&thumbnail, &name, source, None, clearable, false);

    let popup = sheet.ui.make_persistent_id("brush_alpha_source");
    if slot.pick.clicked() {
        resource_picker::toggle(&ctx, popup);
    }
    let tabs = || alpha_tabs(&app.session, hardness);
    match resource_picker::show(&slot.pick, popup, &mut app.thumbs, Some(&current), true, tabs) {
        Some(AlphaChoice::Import) => crate::menus::invoke(app, &ctx, "resource.import"),
        Some(choice) if choice != current => {
            app.run("tool.brush", json!({ "alpha": alpha_value(&choice) }));
        }
        _ => {}
    }
    if slot.clear {
        app.run("tool.brush", json!({ "alpha": BrushAlpha::default().label() }));
    }

    // An alpha from the Assets panel, or an image, dropped on the slot becomes the alpha
    crate::shelf::drop_target(app, sheet.ui, &slot.pick, crate::shelf::DropZone::Brush);
    if let Some(name) = crate::dock::image_drop(sheet.ui, &slot.pick) {
        app.run("tool.brush", json!({ "alpha": { "image": name } }));
    }
    sheet.close_card();
}

/// An alpha's name, where it comes from, and its thumbnail drawn on black (an image's picture, a library alpha's with the brush's `params` or, for a listed alpha (None), at its default settings, else the shape at the brush's hardness)
fn choice_look(
    app: &mut TextureCraftApp,
    ctx: &egui::Context,
    choice: &AlphaChoice,
    params: Option<&LibraryAlphaParams>,
) -> (String, &'static str, impl Fn(&Painter, Rect) + use<>) {
    let brush = &app.session.tool.brush;
    let hardness = brush.hardness;
    let (name, source, texture) = match choice {
        AlphaChoice::Image(name) => {
            let texture = app.session.images.get(name).map(|image| app.thumbs.image(ctx, name, image));
            (name.clone(), tr("Imported image"), texture)
        }
        AlphaChoice::Library(id) => {
            let alpha = alphas::find(id);
            // A listed alpha takes the plain swatch: the configured one is the slot's, which would render again every frame once dropped
            let texture = alpha.and_then(|alpha| match params {
                Some(params) => app.thumbs.configured_alpha(ctx, alpha, params),
                None => app.thumbs.alpha(ctx, alpha),
            });
            (alpha.map_or_else(|| (*id).to_owned(), |alpha| tr(&alpha.label).to_owned()), tr("Library alpha"), texture)
        }
        AlphaChoice::Shape(shape) => (tr(shape.label()).to_owned(), tr("Built-in shape"), None),
        AlphaChoice::Import => (tr(brush.alpha.label()).to_owned(), tr("Built-in shape"), None),
    };
    let shape = match choice {
        AlphaChoice::Shape(shape) => *shape,
        _ => brush.alpha,
    };
    let thumbnail = move |painter: &Painter, rect: Rect| {
        painter.rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
        match &texture {
            Some(texture) => {
                painter.image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => crate::thumbs::paint_alpha(painter, rect, shape, hardness),
        }
    };
    (name, source, thumbnail)
}

/// The picker's choice the brush's alpha is
fn current_choice(session: &Session) -> AlphaChoice {
    let brush = &session.tool.brush;
    match (&brush.alpha_image, brush.alpha_library.as_deref().and_then(alphas::find)) {
        (Some(name), _) => AlphaChoice::Image(name.clone()),
        (None, Some(alpha)) => AlphaChoice::Library(alpha.id.as_str()),
        (None, None) => AlphaChoice::Shape(brush.alpha),
    }
}

/// What `tool.brush` takes as `alpha` for `choice`
fn alpha_value(choice: &AlphaChoice) -> Value {
    match choice {
        AlphaChoice::Shape(shape) => json!(shape.label()),
        AlphaChoice::Library(id) => json!({ "library": id }),
        AlphaChoice::Image(name) => json!({ "image": name }),
        AlphaChoice::Import => Value::Null,
    }
}

/// The picker's one tab: the built-in Shapes at the brush's `hardness`, the library's Alphas in their shelf groups, then Textures with Import... first
fn alpha_tabs(session: &Session, hardness: f32) -> Vec<PickerTab<AlphaChoice>> {
    let shapes = BrushAlpha::ALL
        .into_iter()
        .map(|shape| ResourcePickerItem {
            id: AlphaChoice::Shape(shape),
            label: tr(shape.label()).to_owned(),
            caption: None,
            picture: TilePicture::Shape(shape, hardness),
        })
        .collect();
    let library = alphas::library()
        .iter()
        .map(|alpha| ResourcePickerItem {
            id: AlphaChoice::Library(alpha.id.as_str()),
            label: tr(&alpha.label).to_owned(),
            caption: Some(tr(alpha.category)),
            picture: TilePicture::Alpha(alpha),
        })
        .collect();
    let textures = ResourcePickerItem::textures(session, AlphaChoice::Import, |name| AlphaChoice::Image(name.to_owned()));
    let groups = [(n_("Shapes"), shapes), (n_("Alphas"), library), (n_("Textures"), textures)]
        .into_iter()
        .map(|(header, items)| PickerGroup { header: Some(tr(header)), items })
        .collect();
    vec![PickerTab { icon: ic::CIRCLE_HALF, name: tr("Alphas"), groups }]
}

/// Hardness and the parameters every alpha shares beside the shape they make; the band's reset puts them all back
fn parameters_band(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>) {
    let tokens = Tokens::get(sheet.ui.ctx());
    let brush = &app.session.tool.brush;
    let defaults = BrushSettings::default();
    let options = brush.library_alpha().filter(|_| brush.alpha_image.is_none()).map(|alpha| alpha.options()).unwrap_or_default();
    let changed = brush.hardness != defaults.hardness || brush.alpha_params != defaults.alpha_params || !brush.alpha_library_params.is_empty();
    let band = sheet.band(tr("Parameters"), true, Some(changed), None);
    if band.reset {
        let params = defaults.alpha_params;
        let mut reset = json!({
            "hardness": defaults.hardness * 100.0, "alphaRoundness": params.roundness * 100.0,
            "alphaSizeX": params.size_x * 100.0, "alphaSizeY": params.size_y * 100.0,
            "alphaRotation": params.rotation, "alphaContrast": params.contrast, "alphaInvert": params.invert,
        });
        for option in options {
            if brush.alpha_library_params.contains_key(&option.control) {
                reset["alphaLibraryParams"][option.control.key()] = Value::Null;
            }
        }
        app.run("tool.brush", reset);
    }
    if !band.open {
        return;
    }

    let brush = &app.session.tool.brush;
    let image = brush.alpha_image.as_ref().and_then(|name| app.session.images.get(name));
    let ctx = sheet.ui.ctx().clone();
    let tint = tokens.text.to_array();
    let picture = |painter: &Painter, rect: Rect| {
        painter.rect_filled(rect, CornerRadius::ZERO, tokens.field);
        BrushStrokePreview::paint_picture(&ctx, painter, rect, "brush_alpha_picture", (brush, image), |_| [tint[0], tint[1], tint[2]], alpha_image);
    };

    // Only the procedural Round shape has a roundness
    let round = brush.alpha == BrushAlpha::Round && brush.alpha_image.is_none() && brush.alpha_library.is_none();
    let before = [brush.hardness, brush.alpha_params.roundness, brush.alpha_params.size_x, brush.alpha_params.size_y].map(|fraction| fraction * 100.0);
    let [mut hardness, mut roundness, mut size_x, mut size_y] = before;
    let percent = |label: &'static str, value, range: RangeInclusive<f32>| StackSlider {
        label: tr(label),
        value,
        range: range.clone(),
        typed: range,
        decimals: 0,
        suffix: "",
        dial: false,
    };
    if round {
        sheet.picture_sliders(
            &picture,
            &mut [
                percent(n_("Hardness"), &mut hardness, HARDNESS_PERCENT_RANGE),
                percent(n_("Roundness"), &mut roundness, ROUNDNESS_PERCENT_RANGE),
                percent(n_("Size X"), &mut size_x, ALPHA_SIZE_PERCENT_RANGE),
                percent(n_("Size Y"), &mut size_y, ALPHA_SIZE_PERCENT_RANGE),
            ],
        );
    } else {
        sheet.picture_sliders(
            &picture,
            &mut [
                percent(n_("Hardness"), &mut hardness, HARDNESS_PERCENT_RANGE),
                percent(n_("Size X"), &mut size_x, ALPHA_SIZE_PERCENT_RANGE),
                percent(n_("Size Y"), &mut size_y, ALPHA_SIZE_PERCENT_RANGE),
            ],
        );
    }

    // Only what moved is written back, so an untouched value keeps its exact fraction
    let mut edits = serde_json::Map::new();
    for (key, value, original) in
        [("hardness", hardness, before[0]), ("alphaRoundness", roundness, before[1]), ("alphaSizeX", size_x, before[2]), ("alphaSizeY", size_y, before[3])]
    {
        if value != original {
            edits.insert(key.into(), json!(value));
        }
    }

    let mut params = brush.alpha_params;
    sheet.slider_with_suffix(tr("Alpha rotation"), &mut params.rotation, ALPHA_ROTATION_RANGE, 0, "°");
    sheet.slider(tr("Contrast"), &mut params.contrast, 1.0..=MAX_ALPHA_CONTRAST, 2);
    sheet.toggle(tr("Invert"), &mut params.invert);
    if params.rotation != brush.alpha_params.rotation {
        edits.insert("alphaRotation".into(), json!(params.rotation));
    }
    if params.contrast != brush.alpha_params.contrast {
        edits.insert("alphaContrast".into(), json!(params.contrast));
    }
    if params.invert != brush.alpha_params.invert {
        edits.insert("alphaInvert".into(), json!(params.invert));
    }

    let mut library_edits = serde_json::Map::new();
    for option in options {
        let original = option.value(&brush.alpha_library_params);
        let mut value = original;
        let decimals = if option.control.whole_number() { 0 } else { 2 };
        sheet.slider(tr(option.label), &mut value, option.minimum..=option.maximum, decimals);
        if value != original {
            library_edits.insert(option.control.key().into(), json!(value));
        }
    }
    if !library_edits.is_empty() {
        edits.insert("alphaLibraryParams".into(), Value::Object(library_edits));
    }
    if !edits.is_empty() {
        app.run("tool.brush", Value::Object(edits));
    }
}

/// Text drawn in a font, as the brush alpha or a decal (`resource.text`)
fn text_rows(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>) {
    if app.ui.text.fonts.is_empty()
        && let Some(fonts) = app.run("text.fonts", Value::Null)
    {
        let installed = fonts["installed"].as_array().into_iter().flatten().map(|font| {
            let styles = font["styles"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
            (font["family"].as_str().unwrap_or_default().to_string(), styles)
        });
        let built_in = fonts["builtIn"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|name| (name.to_string(), Vec::new()));
        app.ui.text.fonts = installed.chain(built_in).collect();
    }

    // A decal shows the text in the tool's base color; an alpha must stay white
    let color = app.session.tool.values.get(&Channel::BaseColor).copied().unwrap_or([1.0; 3]);
    let tokens = Tokens::get(sheet.ui.ctx());
    let text = &mut app.ui.text;
    sheet.embed(|ui: &mut Ui| {
        let frame = egui::Frame::NONE
            .fill(tokens.field)
            .stroke(Stroke::new(TEXT_BOX_OUTLINE_WIDTH, tokens.field_border))
            .corner_radius(CornerRadius::same(TEXT_BOX_ROUNDING))
            .inner_margin(egui::Margin::same(TEXT_BOX_MARGIN));
        frame.show(ui, |ui| {
            let edit =
                egui::TextEdit::multiline(&mut text.text).frame(egui::Frame::NONE).desired_rows(TEXT_ROWS).desired_width(f32::INFINITY).hint_text(tr("Text"));
            ui.add(edit);
        });
    });

    // Index 0 is the default font, then the families in the order `text.fonts` lists them
    let family = text.fonts.iter().position(|(family, _)| *family == text.font).map_or(0, |index| index + 1);
    let family_name = |index: usize| if index == 0 { tr("Default").to_owned() } else { text.fonts[index - 1].0.clone() };
    let (picked, _) = sheet.dropdown_built(tr("Font"), family, || 0..=text.fonts.len(), family_name, None);
    if let Some(index) = picked {
        text.font = if index == 0 { String::new() } else { text.fonts[index - 1].0.clone() };
        text.style = String::new();
    }

    let styles = text.fonts.iter().find(|(family, _)| *family == text.font).map(|(_, styles)| styles.clone()).unwrap_or_default();
    if styles.len() > 1 {
        let style = styles.iter().position(|style| *style == text.style).map_or(0, |index| index + 1);
        let style_name = |index: usize| if index == 0 { tr("Default").to_owned() } else { styles[index - 1].clone() };
        let (picked, _) = sheet.dropdown_built(tr("Style"), style, || 0..=styles.len(), style_name, None);
        if let Some(index) = picked {
            text.style = if index == 0 { String::new() } else { styles[index - 1].clone() };
        }
    }

    let mut params =
        json!({"text": text.text, "font": (!text.font.is_empty()).then_some(&text.font), "style": (!text.style.is_empty()).then_some(&text.style)});
    let ready = !text.text.trim().is_empty();
    let alpha = sheet.button_enabled(ic::CIRCLE_HALF, tr("Use as brush alpha"), false, ready).clicked();
    let decal = sheet.button_enabled(ic::STAMP, tr("Place as decal"), false, ready).clicked();
    if decal {
        params["color"] = json!(color);
    }
    if (alpha || decal)
        && let Some(name) = app.run("resource.text", params).and_then(|result| result["name"].as_str().map(str::to_string))
    {
        if alpha {
            app.run("tool.brush", json!({"alpha": {"image": name}}));
        } else {
            app.run("layer.add.decal", json!({"image": name}));
        }
    }
}
