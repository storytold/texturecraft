//! Display Settings' Environment Map: a drop slot that shows the environment's name and opens a grid of environment thumbnails with a search

use egui::{Sense, Stroke, Ui};
use egui_phosphor::regular as ic;
use texturecraft_engine::core::project::{DisplaySettings, ENV_RESOURCE_PREFIX};
use texturecraft_engine::core::starter_environment::StarterEnvironment;

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::query_field;
use crate::shelf_preview::ShelfPreview;
use crate::theme::Tokens;

/// What the picker's query starts with (and returns to)
const ENVIRONMENT_QUERY: &str = "environment ";

/// Size of the picker's popup
const PICKER_WIDTH: f32 = 290.0;
const PICKER_HEIGHT: f32 = 270.0;

/// Outline of the environment in use
const CURRENT_OUTLINE_WIDTH: f32 = 1.5;
const TILE_ROUNDING: f32 = 3.0;

/// The slot's border width, its name's font size and the name's least inset from either side, in points
const SLOT_BORDER_WIDTH: f32 = 1.0;
const SLOT_FONT_SIZE: f32 = 13.0;
const SLOT_TEXT_INSET: f32 = 6.0;

/// The label, the slot and the picker; true when Import HDR was picked
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut Ui, display: &mut DisplaySettings) -> bool {
    let tokens = Tokens::get(ui.ctx());
    let shown = match display.environment_resource() {
        Some(resource) => resource.to_owned(),
        None if StarterEnvironment::find(&display.environment).is_some() => tr(&display.environment).to_owned(),
        None => display.environment.clone(),
    };
    let mut import_hdr = false;
    ui.horizontal(|ui| {
        ui.label(tr("Environment Map"));
        let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
        let (rect, slot) = ui.allocate_exact_size(size, Sense::click());
        slot.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &shown));

        let fill = if slot.hovered() { tokens.row_hover } else { tokens.field };
        ui.painter().rect(rect, TILE_ROUNDING, fill, Stroke::new(SLOT_BORDER_WIDTH, tokens.field_border), egui::StrokeKind::Inside);
        let galley = crate::widgets::elided(ui.painter(), shown.clone(), SLOT_FONT_SIZE, tokens.text, rect.width() - 2.0 * SLOT_TEXT_INSET);
        ui.painter().galley(slot_text_origin(rect, galley.size()), galley, tokens.text);

        let slot = slot.on_hover_text(&shown);

        // An image dragged from the Assets panel becomes the environment
        if let Some(name) = crate::dock::image_drop(ui, &slot)
            && app.session.images.contains_key(&name)
        {
            display.environment = format!("{ENV_RESOURCE_PREFIX}{name}");
        }

        let popup_id = ui.make_persistent_id("environment_picker");
        if slot.clicked() {
            if !egui::Popup::is_id_open(ui.ctx(), popup_id) {
                query_field::reset(ui.ctx(), popup_id.with("query"));
            }
            egui::Popup::toggle_id(ui.ctx(), popup_id);
        }
        egui::Popup::from_response(&slot)
            .id(popup_id)
            .open_memory(None)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .align(egui::RectAlign::BOTTOM_START)
            .width(PICKER_WIDTH)
            .show(|ui| {
                ui.set_width(PICKER_WIDTH);
                import_hdr = grid(app, ui, display, popup_id);
            });
    });
    import_hdr
}

/// Where the slot paints its name: centred in the slot, as an enum field shows its value
fn slot_text_origin(slot: egui::Rect, text: egui::Vec2) -> egui::Pos2 {
    slot.center() - text * 0.5
}

/// The query field and the environments matching it as thumbnails; Import HDR under them
fn grid(app: &mut TextureCraftApp, ui: &mut Ui, display: &mut DisplaySettings, popup_id: egui::Id) -> bool {
    let tokens = Tokens::get(ui.ctx());
    let words = query_field::words(&query_field::show(ui, popup_id.with("query"), ENVIRONMENT_QUERY), ENVIRONMENT_QUERY);
    let mut hdrs: Vec<String> = app.session.images.iter().filter(|(_, image)| !image.srgb).map(|(name, _)| name.clone()).collect();
    hdrs.sort();
    let starter_dir = app.session.starter_dir.clone();
    let starters = app.starter_environments.in_folder(starter_dir.as_deref());
    let mut picked = None;

    egui::ScrollArea::vertical().max_height(PICKER_HEIGHT).show(ui, |ui| {
        ui.set_min_height(PICKER_HEIGHT);
        crate::shelf::tiles(ui, |ui| {
            for name in crate::installed_starter_environments::InstalledStarterEnvironments::drawn_listed(&starters)
                .iter()
                .copied()
                .filter(|name| query_field::matches(&words, name))
            {
                let response = crate::shelf::environment_tile(
                    ui,
                    &mut app.thumbs,
                    |ui, thumbs| thumbs.environment(ui.ctx(), name),
                    || ShelfPreview::Environment(name),
                    name,
                );
                if outline_current_and_clicked(ui, &response, display.environment == name, &tokens) {
                    picked = Some(name.to_owned());
                }
            }

            // Installed starter environments exist only with a starter folder
            for (entry, dir) in starters.iter().filter_map(|entry| Some((entry, starter_dir.as_deref()?))) {
                let label = tr(entry.name);
                if !query_field::matches(&words, entry.name) && !query_field::matches(&words, label) {
                    continue;
                }

                let response = crate::shelf::environment_tile(
                    ui,
                    &mut app.thumbs,
                    |ui, thumbs| thumbs.starter_environment(ui.ctx(), entry, dir),
                    || ShelfPreview::StarterEnvironment { entry, dir: dir.to_path_buf() },
                    label,
                );
                if outline_current_and_clicked(ui, &response, display.environment == entry.name, &tokens) {
                    picked = Some(entry.name.to_owned());
                }
            }

            for name in hdrs.iter().filter(|name| query_field::matches(&words, name)) {
                let Some(image) = app.session.images.get(name).cloned() else { continue };
                let response = crate::shelf::environment_tile(
                    ui,
                    &mut app.thumbs,
                    |ui, thumbs| Some(thumbs.image(ui.ctx(), name, &image)),
                    || ShelfPreview::Image(name.clone(), image.clone()),
                    name,
                );
                let key = format!("{ENV_RESOURCE_PREFIX}{name}");
                if outline_current_and_clicked(ui, &response, display.environment == key, &tokens) {
                    picked = Some(key);
                }
            }
        });
    });

    if let Some(environment) = picked {
        display.environment = environment;
        egui::Popup::close_id(ui.ctx(), popup_id);
    }

    let import = ui
        .selectable_label(false, format!("{} {}", ic::FILE_ARROW_UP, tr("Import HDR...")))
        .on_hover_text(tr("Use an equirectangular .hdr or .exr image as the environment"))
        .clicked();
    if import {
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    import
}

/// Outlines the tile of the environment in use; true when the tile was clicked
fn outline_current_and_clicked(ui: &Ui, response: &egui::Response, current: bool, tokens: &Tokens) -> bool {
    if current {
        ui.painter().rect_stroke(response.rect, TILE_ROUNDING, Stroke::new(CURRENT_OUTLINE_WIDTH, tokens.accent), egui::StrokeKind::Inside);
    }

    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_name_is_centred_in_the_slot() {
        let slot = egui::Rect::from_min_size(egui::pos2(100.0, 20.0), egui::vec2(180.0, 22.0));
        let text = egui::vec2(60.0, 14.0);
        let name = egui::Rect::from_min_size(slot_text_origin(slot, text), text);
        assert!(slot.contains_rect(name));
        assert!((name.left() - slot.left() - (slot.right() - name.right())).abs() < 0.01, "left and right gaps differ: {name:?} in {slot:?}");
        assert!((name.top() - slot.top() - (slot.bottom() - name.bottom())).abs() < 0.01);
    }
}
