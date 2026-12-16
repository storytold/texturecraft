//! A text image's settings, under the slot that holds it and in its own window: the words, font, size, colour, layout, background and resolution; a change draws the image again in one undo step

use std::ops::RangeInclusive;

use egui::{Id, Role, WidgetInfo};
use serde_json::Value;
use texturecraft_engine::core::{TextAlign, TextResolution, TextSettings, TextSize, TextVAlign};
use texturecraft_engine::paint::text::{MAX_TEXELS_PER_EM, MIN_TEXELS_PER_EM, SPACING_EMS};
use texturecraft_engine::text_cmds::{MAX_SIDE, settings_json};

use crate::TextureCraftApp;
use crate::fill_material_panel::take_color_pick;
use crate::i18n::{tr, trf};
use crate::property_sheet::{NumberField, PropertySheet};
use crate::theme::Tokens;

/// Texels per em the Size slider spans, as the engine draws them
const SIZE_RANGE: RangeInclusive<f32> = MIN_TEXELS_PER_EM..=MAX_TEXELS_PER_EM;
const OPACITY_RANGE: RangeInclusive<f32> = 0.0..=1.0;
/// Offset and resolution fields change by one pixel per point dragged
const PIXEL_FIELD_SPEED: f32 = 1.0;
/// The window's first width, in points
const WINDOW_WIDTH: f32 = 320.0;
const WINDOW_ID: &str = "text_settings";

/// The rows of text image `name`; edits wait as a draft until the pointer lets go and no field is typed in, so a drag or a typed word is one drawing and one undo step; returns the id of the Words field
pub(crate) fn rows(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>, name: &str) -> Option<Id> {
    let saved = app.session.doc.project.text_resources.get(name).cloned()?;

    let ctx = sheet.ui.ctx().clone();
    let draft_id = draft_id(app, name);
    // The rows can show under a fill slot and in the window at once: each place's field has its own id
    let words_id = sheet.ui.make_persistent_id(("text_settings_words", name));
    let shown = ctx.data(|data| data.get_temp::<TextSettings>(draft_id)).unwrap_or_else(|| saved.clone());
    let mut edited = shown.clone();
    let size = app.session.images.get(name).map_or([1, 1], |image| [image.width, image.height]);
    setting_rows(app, sheet, &mut edited, words_id, size);
    if edited != shown {
        ctx.data_mut(|data| data.insert_temp(draft_id, edited));
    }

    // A typed word or number is done when its field loses focus
    let settled = !ctx.input(|input| input.pointer.any_down()) && !ctx.text_edit_focused();
    if settled
        && let Some(draft) = take_draft(&ctx, draft_id)
        && draft != saved
    {
        apply(app, name, &draft);
    }

    Some(words_id)
}

/// Where the draft of text image `name` waits; a draft belongs to its project, since one opened in its place may have text of the same name
fn draft_id(app: &TextureCraftApp, name: &str) -> Id {
    Id::unique(("text_settings_draft", app.session.project_id, name))
}

/// Draws text image `name` again with `settings`, one undo step
fn apply(app: &mut TextureCraftApp, name: &str, settings: &TextSettings) {
    let mut params = settings_json(settings);
    params["name"] = Value::from(name);
    app.run("resource.text.set", params);
}

/// The draft kept under `id`, taken out
fn take_draft(ctx: &egui::Context, id: Id) -> Option<TextSettings> {
    ctx.data_mut(|data| {
        let draft = data.get_temp::<TextSettings>(id);
        data.remove::<TextSettings>(id);
        draft
    })
}

/// Every setting's row, editing `settings`; `size` is the image's size now, the first pixels when the resolution stops following the text
fn setting_rows(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>, settings: &mut TextSettings, words_id: Id, size: [u32; 2]) {
    let tokens = Tokens::get(sheet.ui.ctx());
    sheet.embed(|ui| {
        let words = crate::alpha_sheet::text_box(ui, egui::TextEdit::multiline(&mut settings.text).id(words_id), &tokens);
        words.widget_info(|| WidgetInfo::labeled(Role::MultilineTextInput, true, tr("Words")));
    });

    font_rows(app, sheet, settings);

    let auto_size = matches!(settings.size, TextSize::Auto);
    if let Some(picked) = sheet.switch(tr("Size"), &[tr("Auto"), tr("Fixed")], usize::from(!auto_size)) {
        settings.size = if picked == 0 { TextSize::Auto } else { TextSize::default() };
    }
    if let TextSize::TexelsPerEm(texels) = &mut settings.size {
        sheet.slider(tr("Letter size"), texels, SIZE_RANGE, 0);
    }

    let pick = sheet.color_bar_led(tr("Color"), settings.color, app.picking_color, &app.session.doc.project.swatches);
    if let Some(color) = take_color_pick(app, pick) {
        settings.color = color;
    }

    let aligns = [TextAlign::Left, TextAlign::Center, TextAlign::Right];
    let current = aligns.iter().position(|align| *align == settings.align).unwrap_or_default();
    if let Some(align) = sheet.switch(tr("Alignment"), &[tr("Left"), tr("Center"), tr("Right")], current).and_then(|index| aligns.get(index)) {
        settings.align = *align;
    }
    let valigns = [TextVAlign::Top, TextVAlign::Middle, TextVAlign::Bottom];
    let current = valigns.iter().position(|valign| *valign == settings.valign).unwrap_or_default();
    if let Some(valign) = sheet.switch(tr("Vertical alignment"), &[tr("Top"), tr("Middle"), tr("Bottom")], current).and_then(|index| valigns.get(index)) {
        settings.valign = *valign;
    }

    sheet.signed_slider(tr("Letter spacing"), &mut settings.letter_spacing, SPACING_EMS, 2);
    sheet.signed_slider(tr("Line spacing"), &mut settings.line_spacing, SPACING_EMS, 2);

    let max = MAX_SIDE as f32;
    let mut offset = pixel_fields(settings.offset);
    if sheet.number_fields(tr("Offset"), &mut offset, None, true).is_some() {
        settings.offset = [offset[0].value, offset[1].value].map(|pixels| pixels.round().clamp(-max, max));
    }

    let pick = sheet.color_bar_led(tr("Background"), settings.background, app.picking_color, &app.session.doc.project.swatches);
    if let Some(color) = take_color_pick(app, pick) {
        settings.background = color;
    }
    sheet.slider(tr("Background opacity"), &mut settings.background_opacity, OPACITY_RANGE, 2);

    resolution_rows(sheet, settings, size);
}

/// The font family, then its style when it has more than one; the first choice of each is the default
fn font_rows(app: &mut TextureCraftApp, sheet: &mut PropertySheet<'_>, settings: &mut TextSettings) {
    crate::alpha_sheet::load_fonts(app);
    let fonts = &app.ui.text.fonts;
    let family = settings.font.as_ref().and_then(|font| fonts.iter().position(|(family, _)| family == font)).map_or(0, |index| index + 1);
    let family_name = |index: usize| if index == 0 { tr("Default").to_owned() } else { fonts[index - 1].0.clone() };
    if let (Some(index), _) = sheet.dropdown_built(tr("Font"), family, || 0..=fonts.len(), family_name, None) {
        settings.font = index.checked_sub(1).map(|index| fonts[index].0.clone());
        settings.style = None;
    }

    let styles = settings.font.as_ref().and_then(|font| fonts.iter().find(|(family, _)| family == font)).map(|(_, styles)| styles.clone()).unwrap_or_default();
    if styles.len() > 1 {
        let style = settings.style.as_ref().and_then(|chosen| styles.iter().position(|style| style == chosen)).map_or(0, |index| index + 1);
        let style_name = |index: usize| if index == 0 { tr("Default").to_owned() } else { styles[index - 1].clone() };
        if let (Some(index), _) = sheet.dropdown_built(tr("Style"), style, || 0..=styles.len(), style_name, None) {
            settings.style = index.checked_sub(1).map(|index| styles[index].clone());
        }
    }
}

/// Around the text, or a width and height in pixels starting from the image's size now
fn resolution_rows(sheet: &mut PropertySheet<'_>, settings: &mut TextSettings, size: [u32; 2]) {
    let fixed = matches!(settings.resolution, TextResolution::Pixels(_));
    if let Some(picked) = sheet.switch(tr("Resolution"), &[tr("Around the text"), tr("Pixels")], usize::from(fixed)) {
        settings.resolution = if picked == 0 { TextResolution::Auto } else { TextResolution::Pixels(size) };
    }
    if let TextResolution::Pixels(sides) = &mut settings.resolution {
        let mut fields = pixel_fields(sides.map(|side| side as f32));
        fields[0].tag = "W";
        fields[1].tag = "H";
        if sheet.number_fields(tr("Size in pixels"), &mut fields, None, true).is_some() {
            *sides = [fields[0].value, fields[1].value].map(|side| side.round().clamp(1.0, MAX_SIDE as f32) as u32);
        }
    }
}

/// Two whole-pixel fields, X and Y
fn pixel_fields(values: [f32; 2]) -> [NumberField<'static>; 2] {
    let tags = ["X", "Y"];
    std::array::from_fn(|axis| NumberField { tag: tags[axis], tag_color: None, value: values[axis], speed: PIXEL_FIELD_SPEED, decimals: 0, suffix: "" })
}

/// Opens the settings window of text image `name`, for text no slot shows, from the control `opener`
pub(crate) fn open(app: &mut TextureCraftApp, ctx: &egui::Context, name: &str, opener: Id) {
    crate::windows::note_opener(ctx, WINDOW_ID, opener);
    app.text_settings = Some(name.to_owned());
}

/// The open settings window, if any, whose Words field takes the keyboard when it opens: closed by its ×, by Escape while it has the keyboard, and when its image is gone or is no longer text
pub(crate) fn show(app: &mut TextureCraftApp, ctx: &egui::Context) {
    // The image the window was drawn for last frame, so a new one is known
    let shown_key = Id::unique((WINDOW_ID, "shown"));
    let Some(name) = app.text_settings.take().filter(|name| app.session.doc.project.text_resources.contains_key(name)) else {
        ctx.data_mut(|data| data.remove::<String>(shown_key));
        crate::windows::note_keyboard(ctx, WINDOW_ID, false);
        return;
    };

    let mut open = true;
    let mut words = None;
    let title = trf("Text: {name}", &[("name", &name)]);
    crate::windows::window(ctx, WINDOW_ID, &title, &mut open).default_width(WINDOW_WIDTH).show(ctx, |ui| {
        PropertySheet::show(ui, ("text_settings", &name), |sheet| words = rows(app, sheet, &name));
    });

    if ctx.data(|data| data.get_temp::<String>(shown_key)).as_ref() != Some(&name) {
        if let Some(words) = words {
            ctx.memory_mut(|memory| memory.request_focus(words));
        }
        ctx.data_mut(|data| data.insert_temp(shown_key, name.clone()));
    }

    crate::windows::note_keyboard(ctx, WINDOW_ID, open);
    app.text_settings = Some(name);
    if !open {
        close(app, ctx);
    }
}

/// Whether Escape closes the window: it had the keyboard, the Words field included
pub(crate) fn escape_closes(app: &TextureCraftApp, ctx: &egui::Context) -> bool {
    app.text_settings.is_some() && crate::windows::had_keyboard(ctx, WINDOW_ID)
}

/// Closes the window as Escape does: the keyboard goes back to the control that opened it
pub(crate) fn close_by_escape(app: &mut TextureCraftApp, ctx: &egui::Context) {
    close(app, ctx);
    crate::windows::give_focus_back(ctx, WINDOW_ID);
}

/// Closes the window, drawing what was typed so far: a field still being typed in holds its words as a draft
pub(crate) fn close(app: &mut TextureCraftApp, ctx: &egui::Context) {
    let Some(name) = app.text_settings.take() else { return };
    if let Some(draft) = take_draft(ctx, draft_id(app, &name))
        && app.session.doc.project.text_resources.get(&name).is_some_and(|saved| *saved != draft)
    {
        apply(app, &name, &draft);
    }
}
