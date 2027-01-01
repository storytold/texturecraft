//! The shelf's type filters fold into a picker when the icon row does not fit.

use craft::behavior::ColumnWidth;
use craft::behavior::cursor::IconId;
use craft::ui::choice::{Segmented, SegmentedLayout};
use craft::ui::contract::{Bind, Entry, Show as _, ShowContainer as _};
use craft::ui::layout::CellAlign;
use craft::ui::layout_components::{Grid, Stack};
use egui::Ui;

use crate::i18n::tr;
use crate::shelf::{TABS, Tab};

/// Filters use the room left by the thumbnail-size control.
const TOOLBAR_COLUMNS: &[ColumnWidth] = &[ColumnWidth::fill(1.0), ColumnWidth::Content];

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

/// The filters and their trailing view control.
pub(crate) fn toolbar(ui: &mut Ui, tab: &mut usize, counts: &[usize], mut view_menu: impl FnMut(&mut Ui)) {
    // The filter strip measures the space left after the thumbnail-size control.
    Grid::new(TOOLBAR_COLUMNS).fill_width().cells(CellAlign::Top).show(ui, |ui, _| {
        Stack::new().fill_width().show(ui, |ui, _| row(ui, tab, counts));
        view_menu(ui);
    });
}

/// Types without matches are disabled unless picked, so they can still be cleared.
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

    Segmented::optional(tr("Filter by type"), Bind::bound(&mut picked), &entries).layout(SegmentedLayout::fold(IconId::new("funnel"))).show(ui);
    *tab = index_of(picked);
}

/// Whether `tab` (an index into [`TABS`], or [`NO_TYPE`]) shows assets of type `kind`
pub(crate) fn shows(tab: usize, kind: Tab) -> bool {
    TABS.get(tab).is_none_or(|(shown, _, _)| *shown == kind)
}
