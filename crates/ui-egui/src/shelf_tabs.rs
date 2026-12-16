//! The shelf's type row: one icon per type (none picked shows every type, Ctrl+click picks several), greyed without matches, one filter button with a tick list when narrow

use egui::{Ui, vec2};

use crate::TextureCraftApp;
use crate::i18n::{n_, tr};
use crate::shelf::{TABS, Tab};
use crate::widgets::{icon_button, icon_dropdown_button};

/// The gap between the row's icons in points
const ICON_GAP_POINTS: f32 = 2.0;
/// The size of the dot that marks the collapsed row's dropdown while a type is picked, in points
const FILTER_DOT_RADIUS_POINTS: f32 = 2.5;

/// The tick list's last entry: no type picked
const SHOW_ALL: &str = n_("Show all");

/// `app.ui.shelf_tab` while no type is picked: every type shows. It is the type count before Fonts, so values saved then keep their meaning: one picked type below it is its index, any other pick (Fonts too) is [`SEVERAL`] with bits
pub(crate) const NO_TYPE: usize = 8;
/// Set in `app.ui.shelf_tab` while several types (or Fonts alone) are picked, its low bits then holding them (bit i: `TABS[i]`)
const SEVERAL: usize = 1 << 16;
const _: () = assert!(NO_TYPE < TABS.len() && TABS.len() < SEVERAL.trailing_zeros() as usize);

/// The types `tab` picks as bits (bit i: `TABS[i]`; none: every type shows)
fn picked_types(tab: usize) -> u32 {
    let every_type = (1u32 << TABS.len()) - 1;
    if tab & SEVERAL != 0 {
        u32::try_from(tab & (SEVERAL - 1)).unwrap_or_default() & every_type
    } else if tab < NO_TYPE {
        1 << tab
    } else {
        0
    }
}

/// The `app.ui.shelf_tab` value that picks the types `bits`
pub(crate) fn from_picked(bits: u32) -> usize {
    match bits.count_ones() {
        0 => NO_TYPE,
        1 if (bits.trailing_zeros() as usize) < NO_TYPE => bits.trailing_zeros() as usize,
        _ => SEVERAL | bits as usize,
    }
}

/// The row, then `trailing` at its right end; `counts[i]` is how many assets of `TABS[i]` match the search
pub(crate) fn row(app: &mut TextureCraftApp, ui: &mut Ui, counts: &[usize], trailing: impl FnOnce(&mut TextureCraftApp, &mut Ui, f32)) {
    let size = ui.spacing().interact_size.y;

    // Reserve a slot for the thumbnail size control after the type buttons
    let row_width = (TABS.len() + 1) as f32 * (size + ICON_GAP_POINTS);
    let mut picked = picked_types(app.ui.shelf_tab);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(ICON_GAP_POINTS, ICON_GAP_POINTS);
        if ui.available_width() >= row_width {
            // Leave the active types enabled so they can be turned off
            for (index, (_, icon, label)) in TABS.iter().enumerate() {
                let bit = 1 << index;
                let selected = picked & bit != 0;
                let enabled = selected || counts.get(index).is_some_and(|count| *count > 0);
                if ui.add_enabled_ui(enabled, |ui| icon_button(ui, icon, tr(label), selected, size)).inner.clicked() {
                    let several = ui.input(|input| input.modifiers.command);
                    picked = click(picked, bit, several);
                }
            }
        } else {
            collapsed(ui, &mut picked, counts, size);
        }

        let remaining_width = ui.available_width() - size;
        ui.add_space(remaining_width.max(0.0));
        trailing(app, ui, size);
    });
    app.ui.shelf_tab = from_picked(picked);
}

/// The picked types after a click on the type `bit`: Ctrl+click (Cmd on macOS) adds it or takes it out, a plain click shows it alone, or every type again when it was the only one
fn click(picked: u32, bit: u32, several: bool) -> u32 {
    if several {
        picked ^ bit
    } else if picked == bit {
        0
    } else {
        bit
    }
}

/// One filter button whose popup ticks the shown types one by one, dotted while any is ticked
fn collapsed(ui: &mut Ui, picked: &mut u32, counts: &[usize], size: f32) {
    let filtering = *picked != 0;
    let label = tr("Filter by type");
    let response = icon_dropdown_button(ui, egui_phosphor::regular::FUNNEL_SIMPLE, label, filtering, size).on_hover_text(label);

    if filtering {
        let tokens = crate::theme::Tokens::get(ui.ctx());
        let dot = response.rect.left_top() + vec2(size - FILTER_DOT_RADIUS_POINTS, FILTER_DOT_RADIUS_POINTS);
        ui.painter().circle_filled(dot, FILTER_DOT_RADIUS_POINTS, tokens.accent);
    }

    // Ticking keeps the list open, so several types can be ticked in a row
    egui::Popup::menu(&response).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        for (index, (_, icon, label)) in TABS.iter().enumerate() {
            let bit = 1 << index;
            let mut ticked = *picked & bit != 0;
            let enabled = ticked || counts.get(index).is_some_and(|count| *count > 0);
            // The icon is drawn as in the wide row; the accessible name is the type alone
            let tick = ui.add_enabled(enabled, egui::Checkbox::new(&mut ticked, format!("{icon}  {}", tr(label))));
            tick.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, ticked, tr(label)));
            if tick.changed() {
                *picked ^= bit;
            }
        }
        ui.separator();

        if ui.add_enabled(*picked != 0, egui::Button::new(tr(SHOW_ALL))).clicked() {
            *picked = 0;
            ui.close();
        }
    });
}

/// The names (English, shown through `tr`) of the types `tab` picks, in the row's order; none while every type shows
pub(crate) fn picked_labels(tab: usize) -> impl Iterator<Item = &'static str> {
    let picked = picked_types(tab);
    TABS.iter().enumerate().filter(move |(index, _)| picked & (1 << index) != 0).map(|(_, (_, _, label))| *label)
}

/// Whether `tab` (an index into [`TABS`], several picked types, or [`NO_TYPE`]) shows assets of type `kind`
pub(crate) fn shows(tab: usize, kind: Tab) -> bool {
    let picked = picked_types(tab);
    picked == 0 || TABS.iter().position(|(shown, _, _)| *shown == kind).is_some_and(|index| picked & (1 << index) != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_click_adds_and_removes_a_type_and_a_plain_click_shows_one() {
        let [first, second] = [1 << 0, 1 << 3];
        let both = click(first, second, true);
        assert_eq!(both.count_ones(), 2);
        assert!(shows(from_picked(both), TABS[0].0) && shows(from_picked(both), TABS[3].0) && !shows(from_picked(both), TABS[1].0));
        assert_eq!(click(both, second, true), first, "Ctrl+click on a picked type takes it out");
        assert_eq!(click(both, second, false), second, "a plain click shows that type alone");
        assert_eq!(from_picked(click(first, first, false)), NO_TYPE, "a plain click on the only type shows every type");
    }

    #[test]
    fn one_picked_type_keeps_the_value_saved_before_several_types() {
        for index in 0..NO_TYPE {
            assert_eq!(from_picked(picked_types(index)), index);
        }
        assert_eq!(from_picked(picked_types(NO_TYPE)), NO_TYPE);

        // A type added after the saved values (Fonts) is picked alone without taking the old "every type" value
        let fonts = TABS.iter().position(|(tab, _, _)| *tab == Tab::Fonts).expect("a Fonts type");
        let fonts_alone = from_picked(1 << fonts);
        assert_ne!(fonts_alone, NO_TYPE);
        assert!(shows(fonts_alone, Tab::Fonts) && !shows(fonts_alone, Tab::Textures));
        assert!(shows(NO_TYPE, Tab::Fonts) && shows(NO_TYPE, Tab::Textures), "the old every-type value still shows every type");
    }
}
