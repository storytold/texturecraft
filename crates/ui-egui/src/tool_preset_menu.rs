//! The paint tools' Properties right-click menu: save the whole tool, its material or its brush as a preset, named in the menu before it is saved

use egui::{Id, Key, Modifiers, Pos2, Rect, Ui};
use serde_json::json;
use texturecraft_engine::brush_preset_cmds::PresetKind;

use crate::TextureCraftApp;
use crate::i18n::{n_, tr, trf};

/// The menu's id (one Properties page shows at a time)
const MENU_ID: &str = "tool_preset_menu";
/// Width of the menu's name field
const NAME_FIELD_WIDTH: f32 = 180.0;

/// Whether the menu or its name prompt is open, so Escape is left to it
pub(crate) fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<Pos2>(Id::unique(MENU_ID).with("at")).is_some())
}

/// The menu, opened by a right-click anywhere in `area` (the page), or by Shift+F10 or the Menu key on a focused control of the page: the three Create … preset… rows, then the picked one's name field with Save and Cancel
pub(crate) fn show(app: &mut TextureCraftApp, ui: &Ui, area: Rect) {
    let actions = [
        (PresetKind::Tool, n_("Create tool preset…"), n_("Tool preset name")),
        (PresetKind::Material, n_("Create material preset…"), n_("Material preset name")),
        (PresetKind::Brush, n_("Create brush preset…"), n_("Brush preset name")),
    ];
    let ctx = ui.ctx().clone();
    let menu_id = Id::unique(MENU_ID);
    let at_id = menu_id.with("at");
    let naming_id = menu_id.with("naming");
    let return_focus_id = menu_id.with("return_focus");
    let focus_first_id = menu_id.with("focus_first");
    let mut naming: Option<(PresetKind, String)> = ctx.data(|data| data.get_temp(naming_id));

    // Every right-click on the page opens the menu at its rows, where it was clicked; one on a window or popup above the page is theirs
    let clicked = ui
        .input(|input| if input.pointer.secondary_clicked() { input.pointer.interact_pos() } else { None })
        .filter(|at| area.contains(*at) && ctx.layer_id_at(*at) == Some(ui.layer_id()));
    if let Some(at) = clicked {
        ctx.data_mut(|data| {
            data.insert_temp(at_id, at);
            data.remove::<Id>(return_focus_id);
        });
        naming = None;
    }

    // The keyboard opens it below the focused control, on its first row, and gives the focus back when it closes
    let closed = ctx.data(|data| data.get_temp::<Pos2>(at_id)).is_none();
    let focused = ctx.memory(|memory| memory.focused()).and_then(|id| ctx.read_response(id)).filter(|control| closed && area.intersects(control.rect));
    if let Some(control) = focused
        && ui.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::F10) || input.consume_key(Modifiers::NONE, Key::Menu))
    {
        ctx.data_mut(|data| {
            data.insert_temp(at_id, control.rect.left_bottom());
            data.insert_temp(return_focus_id, control.id);
            data.insert_temp(focus_first_id, true);
        });
        naming = None;
    }

    let Some(at) = ctx.data(|data| data.get_temp::<Pos2>(at_id)) else { return };
    let mut close = false;

    let shown = egui::Popup::new(menu_id, ctx.clone(), egui::PopupAnchor::Position(at), ui.layer_id())
        .kind(egui::PopupKind::Menu)
        .layout(egui::Layout::top_down_justified(egui::Align::Min))
        .style(egui::containers::menu::menu_style)
        .open(true)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| match naming.clone() {
            None => {
                let focus_first = ui.data_mut(|data| data.remove_temp::<bool>(focus_first_id)).unwrap_or_default();
                for (index, (kind, row, _)) in actions.into_iter().enumerate() {
                    let button = ui.button(tr(row));
                    if focus_first && index == 0 {
                        button.request_focus();
                    }
                    if button.clicked() {
                        naming = Some((kind, String::new()));
                    }
                }
            }
            Some((kind, mut name)) => {
                // A field and buttons, not menu rows: the app's padding and button frames, so the text sits inside the field
                ui.set_style(ui.ctx().global_style());
                let title = actions.iter().find(|action| action.0 == kind).map_or("", |action| action.2);

                // Read before the field, which takes Escape to drop its focus
                let mut cancel = ui.input(|input| input.key_pressed(Key::Escape));
                let label = ui.label(tr(title));
                let field = ui.add(egui::TextEdit::singleline(&mut name).desired_width(NAME_FIELD_WIDTH)).labelled_by(label.id);
                let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));

                if !field.has_focus() && !entered && !cancel {
                    field.request_focus();
                }
                let mut save = entered && !name.trim().is_empty();
                ui.horizontal(|ui| {
                    save |= ui.add_enabled(!name.trim().is_empty(), egui::Button::new(tr("Save"))).clicked();
                    cancel |= ui.button(tr("Cancel")).clicked();
                });

                if save && let Some(saved) = app.run("brush.preset.store", json!({"name": name.trim(), "kind": kind.id()})) {
                    let saved = saved["name"].as_str().unwrap_or(name.trim()).to_owned();
                    app.toast(trf("Saved {name}", &[("name", &saved)]), false);

                    // The menu closes, so the confirmation is spoken away from the focus
                    app.announce_latest_toast();
                    naming = None;
                    close = true;
                } else if cancel {
                    naming = None;
                    close = true;
                } else {
                    naming = Some((kind, name));
                }
            }
        });

    if close || (clicked.is_none() && shown.is_none_or(|menu| menu.response.should_close())) {
        ctx.data_mut(|data| data.remove_temp::<Pos2>(at_id));
        if let Some(control) = ctx.data_mut(|data| data.get_temp::<Id>(return_focus_id).inspect(|_| data.remove::<Id>(return_focus_id))) {
            ctx.memory_mut(|memory| memory.request_focus(control));
        }
        naming = None;
    }
    ctx.data_mut(|data| match naming {
        Some(naming) => {
            data.insert_temp(naming_id, naming);
        }
        None => {
            data.remove_temp::<(PresetKind, String)>(naming_id);
        }
    });
}
