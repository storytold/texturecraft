//! The shelf's type row: one icon per type, none picked shows every type; a type without matches is greyed and the row folds into one menu button when narrow

use craft::behavior::cursor::IconId;
use craft::ui::buttons::IconButton;
use craft::ui::choice::{Segmented, SegmentedLayout};
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, TooltipSpec};
use egui::Ui;

use crate::i18n::{n_, tr};
use crate::shelf::{TABS, Tab};

/// The icon of the disabled Fonts filter
const FONTS_ICON: &str = "font_variable";
/// The filter label, disabled until fonts are assets
const FONTS: &str = n_("Fonts");
/// The reason the Fonts filter is disabled
const FONTS_UNAVAILABLE: &str = n_("The Fonts filter is not available yet");
/// `app.ui.shelf_tab` while no type is picked: every type shows
pub(crate) const NO_TYPE: usize = TABS.len();

/// The picked type of a saved tab value: `None` for [`NO_TYPE`] (or anything past the types)
pub(crate) fn tab_at(tab: usize) -> Option<usize> {
    (tab < TABS.len()).then_some(tab)
}

/// The saved tab value of a picked type: [`NO_TYPE`] for none
pub(crate) fn index_of(picked: Option<usize>) -> usize {
    picked.unwrap_or(NO_TYPE)
}

/// The row; `counts[i]` is how many assets of `TABS[i]` match the search. A type without matches is disabled unless it is the picked one, so it can still be cleared
pub(crate) fn row(ui: &mut Ui, tab: &mut usize, counts: &[usize]) {
    let mut picked = tab_at(*tab);
    let entries: Vec<Entry<Option<usize>>> = TABS
        .iter()
        .enumerate()
        .map(|(index, (_, icon, label))| {
            let enabled = picked == Some(index) || counts.get(index).is_some_and(|count| *count > 0);
            Entry::new(Some(index), tr(label)).icon(IconId::new(icon)).enabled(enabled)
        })
        .collect();
    Segmented::optional(tr("Filter by type"), Bind::bound(&mut picked), &entries).layout(SegmentedLayout::Wrap).show(ui);
    let reason = tr(FONTS_UNAVAILABLE).to_owned();
    IconButton::new(IconId::new(FONTS_ICON))
        .label(tr(FONTS).to_owned())
        .enabled(false)
        .tooltip(TooltipSpec::new(reason.clone()).disabled_text(reason))
        .show(ui);
    *tab = index_of(picked);
}

/// Whether `tab` (an index into [`TABS`], or [`NO_TYPE`]) shows assets of type `kind`
pub(crate) fn shows(tab: usize, kind: Tab) -> bool {
    TABS.get(tab).is_none_or(|(shown, _, _)| *shown == kind)
}
