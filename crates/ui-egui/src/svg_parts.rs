//! An SVG image's parts window: the drawing's top-level parts as small pictures found by a search, and the whole drawing; a pick draws that part alone

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use egui::{Align2, Color32, CornerRadius, FontId, Rect, Response, Role, Sense, Stroke, TextureHandle, Ui, WidgetInfo, pos2, vec2};
use serde_json::json;
use texturecraft_engine::core::SvgElement;

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};
use crate::theme::Tokens;

/// A part's small picture: its longer side, in pixels and in points
const PICTURE_SIDE: u32 = 48;
/// A part tile: the picture, then its name and class under it
const TILE_SIZE: egui::Vec2 = vec2(76.0, 84.0);
const TILE_ROUNDING: u8 = 3;
/// Gap between a chosen tile's tick and its top-right corner, inside the margin beside the picture
const TICK_INSET: f32 = 2.0;
/// From the tile's top to the picture, and from the picture to the name
const PICTURE_TOP: f32 = 4.0;
const NAME_GAP: f32 = 4.0;
const NAME_SIZE: f32 = 11.0;
const LINE_HEIGHT: f32 = 13.0;
/// The tile list scrolls past this height, in points
const LIST_HEIGHT: f32 = 320.0;
/// The window's first width, in points: five tiles a row
const WINDOW_WIDTH: f32 = 420.0;
/// Parts drawn as pictures at most: a file of thousands of parts lists them all, the first ones with a picture
const MAX_PICTURES: usize = 256;
const WINDOW_ID: &str = "svg_parts";

/// The open window: the SVG image it picks for, the parts it lists, the search, and the pictures drawn so far
pub(crate) struct SvgParts {
    name: String,
    parts: Vec<SvgElement>,
    search: String,
    pictures: HashMap<usize, TextureHandle>,
    drawing: Option<Receiver<(usize, egui::ColorImage)>>,
    /// The search takes the keyboard on the first frame
    focus_search: bool,
}

/// Opens the parts window of SVG image `name` from the control `opener`; its pictures are drawn off the UI thread
pub(crate) fn open(app: &mut TextureCraftApp, ctx: &egui::Context, name: &str, opener: egui::Id) {
    let Some(listed) = app.run("resource.svg.parts", json!({ "name": name })) else { return };

    // `defs` and `style` are shared by every part, not parts to pick
    let parts: Vec<SvgElement> = listed["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|part| part["shared"] != true)
        .filter_map(|part| Some(SvgElement { index: usize::try_from(part["index"].as_u64()?).ok()?, class: part["class"].as_str().map(str::to_owned) }))
        .collect();
    let drawing =
        app.session.doc.svg_sources.get(name).cloned().and_then(|bytes| draw_pictures(bytes, parts.iter().take(MAX_PICTURES).cloned().collect(), ctx));
    crate::windows::note_opener(ctx, WINDOW_ID, opener);
    app.svg_parts = Some(SvgParts { name: name.to_owned(), parts, search: String::new(), pictures: HashMap::new(), drawing, focus_search: true });
}

/// Draws `parts` of SVG file `bytes` one after another on a thread; dropping the receiver stops it
#[cfg(not(target_arch = "wasm32"))]
fn draw_pictures(bytes: Arc<Vec<u8>>, parts: Vec<SvgElement>, ctx: &egui::Context) -> Option<Receiver<(usize, egui::ColorImage)>> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let ctx = ctx.clone();
    std::thread::Builder::new()
        .name("tc-svg-parts".into())
        .spawn(move || {
            for part in parts {
                let index = part.index;
                let Ok((width, height, rgba)) = texturecraft_engine::svg_cmds::draw_part_preview(&bytes, part, PICTURE_SIDE) else { continue };
                let picture = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba);
                if sender.send((index, picture)).is_err() {
                    return;
                }

                ctx.request_repaint();
            }
        })
        .ok()?;
    Some(receiver)
}

/// The browser has no thread to draw on: its parts window lists the parts by name
#[cfg(target_arch = "wasm32")]
fn draw_pictures(_: Arc<Vec<u8>>, _: Vec<SvgElement>, _: &egui::Context) -> Option<Receiver<(usize, egui::ColorImage)>> {
    None
}

/// The open parts window, if any: closed by its ×, by Escape while it has the keyboard, and when its image is gone
pub(crate) fn show(app: &mut TextureCraftApp, ctx: &egui::Context) {
    let Some(mut window) = app.svg_parts.take() else { return };
    let Some(settings) = app.session.doc.project.svg_resources.get(&window.name).cloned() else {
        crate::windows::note_keyboard(ctx, WINDOW_ID, false);
        return;
    };

    if let Some(drawing) = &window.drawing {
        for (index, picture) in drawing.try_iter() {
            let texture = ctx.load_texture(format!("svg-part-{}-{index}", window.name), picture, egui::TextureOptions::LINEAR);
            window.pictures.insert(index, texture);
        }
    }

    let tokens = Tokens::get(ctx);
    let mut open = true;
    let mut picked: Option<Option<SvgElement>> = None;
    let title = trf("Parts of {name}", &[("name", &window.name)]);
    crate::windows::window(ctx, WINDOW_ID, &title, &mut open).default_width(WINDOW_WIDTH).show(ctx, |ui| {
        let search = ui.add(egui::TextEdit::singleline(&mut window.search).hint_text(tr("Search parts")).desired_width(f32::INFINITY));
        search.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, tr("Search parts")));
        if std::mem::take(&mut window.focus_search) {
            search.request_focus();
        }
        let whole = settings.element.is_none();
        if ui.add(egui::Button::selectable(whole, tr("The whole drawing"))).clicked() && !whole {
            picked = Some(None);
        }

        let terms = crate::search_terms::SearchTerms::parse(&window.search);
        let mut listed = 0;
        egui::ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for part in &window.parts {
                    let name = part_name(part);
                    if !terms.matches([name.as_str(), part.class.as_deref().unwrap_or_default()]) {
                        continue;
                    }

                    listed += 1;
                    let chosen = settings.element.as_ref() == Some(part);
                    if part_tile(ui, &name, part.class.as_deref(), window.pictures.get(&part.index), chosen, &tokens).clicked() && !chosen {
                        picked = Some(Some(part.clone()));
                    }
                }
            });
            if listed == 0 {
                ui.colored_label(tokens.text_dim, tr("No results"));
            }
        });
    });

    if let Some(element) = picked {
        let element = element.map(|element| json!({ "index": element.index, "class": element.class }));
        app.run("resource.svg.set", json!({ "name": window.name, "element": element }));
    }

    crate::windows::note_keyboard(ctx, WINDOW_ID, open);
    if open {
        app.svg_parts = Some(window);
    }
}

/// Closes the window as Escape does: the keyboard goes back to the control that opened it
pub(crate) fn close_by_escape(app: &mut TextureCraftApp, ctx: &egui::Context) {
    app.svg_parts = None;
    crate::windows::note_keyboard(ctx, WINDOW_ID, false);
    crate::windows::give_focus_back(ctx, WINDOW_ID);
}

/// Whether Escape closes the window: it had the keyboard, the search field included
pub(crate) fn escape_closes(app: &TextureCraftApp, ctx: &egui::Context) -> bool {
    app.svg_parts.is_some() && crate::windows::had_keyboard(ctx, WINDOW_ID)
}

/// A part's shown name: its place in the file, counted from 1 as the drawing's warnings count it
fn part_name(part: &SvgElement) -> String {
    trf("Part {n}", &[("n", &(part.index + 1))])
}

/// A part's tile: its picture (an empty card while it draws), its name, and its class when it has one
fn part_tile(ui: &mut Ui, name: &str, class: Option<&str>, picture: Option<&TextureHandle>, chosen: bool, tokens: &Tokens) -> Response {
    let (rect, response) = ui.allocate_exact_size(TILE_SIZE, Sense::click());
    let spoken = class.map_or_else(|| name.to_owned(), |class| format!("{name} {class}"));
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, &spoken));

    // A long class name stays inside its tile
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if chosen {
        painter.rect_filled(rect, CornerRadius::same(TILE_ROUNDING), tokens.row_selected);
    } else if response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(TILE_ROUNDING), tokens.row_hover);
    }
    if response.has_focus() {
        painter.rect_stroke(rect, CornerRadius::same(TILE_ROUNDING), Stroke::new(1.0, tokens.accent), egui::StrokeKind::Inside);
    }

    // A tick, like the menu's chosen rows, so the choice does not show by colour alone
    if chosen {
        let tick_at = rect.right_top() + vec2(-TICK_INSET, TICK_INSET);
        painter.text(tick_at, Align2::RIGHT_TOP, egui_phosphor::regular::CHECK, FontId::proportional(NAME_SIZE), tokens.text);
    }

    let side = PICTURE_SIDE as f32;
    let card = Rect::from_min_size(pos2(rect.center().x - side / 2.0, rect.top() + PICTURE_TOP), vec2(side, side));
    painter.rect_filled(card, CornerRadius::ZERO, tokens.field);
    if let Some(picture) = picture {
        let [width, height] = picture.size().map(|length| length as f32);
        let scale = side / width.max(height);
        let shown = Rect::from_center_size(card.center(), vec2(width * scale, height * scale));
        painter.image(picture.id(), shown, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }

    let name_top = card.bottom() + NAME_GAP;
    painter.text(pos2(rect.center().x, name_top), Align2::CENTER_TOP, name, FontId::proportional(NAME_SIZE), tokens.text);
    if let Some(class) = class {
        painter.text(pos2(rect.center().x, name_top + LINE_HEIGHT), Align2::CENTER_TOP, class, FontId::proportional(NAME_SIZE), tokens.text_dim);
    }
    response
}
