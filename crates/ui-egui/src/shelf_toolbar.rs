//! The shelf's footer: the side pane toggles at the start; refresh, reset query, new panel and import at the end.

use craft::behavior::cursor::IconId;
use craft::ui::buttons::IconButton;
use craft::ui::contract::{Gap, PopupKind, Props as _, Show as _, ShowContainer as _};
use craft::ui::layout::RowAlign;
use craft::ui::layout_components::Row;
use egui::Ui;

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::shelf_query::ShelfQuery;

/// The footer bar of an Assets panel
pub(crate) fn footer(app: &mut TextureCraftApp, ui: &mut Ui, query: &mut ShelfQuery) {
    let ctx = ui.ctx().clone();
    let open_id = ui.make_persistent_id("shelf_refresh_open");
    let mut open = ui.data(|data| data.get_temp::<bool>(open_id)).unwrap_or(false);
    let button = |icon: &'static str, label: &'static str| IconButton::new(IconId::new(icon)).label(tr(label)).tooltip(tr(label));
    let footer = Row::new().fill_width().wrap(true).align(RowAlign::SpaceBetween).show(ui, |ui, _| {
        Row::new().gap(Gap::Tight).wrap(true).show(ui, |ui, _| {
            let panes = &mut app.ui.shelf_panes;
            if button("bookmark", "Saved searches").selected(panes.saved_searches).show(ui).clicked() {
                panes.saved_searches = !panes.saved_searches;
            }
            if button("network", "Filter by path").selected(panes.filter_by_path).show(ui).clicked() {
                panes.filter_by_path = !panes.filter_by_path;
            }
        });

        Row::new()
            .gap(Gap::Tight)
            .wrap(true)
            .show(ui, |ui, _| {
                let refresh = button("refresh", "Refresh").popup(PopupKind::Dialog).expanded(open).show(ui).response;
                if button("x_circle", "Reset query").show(ui).clicked() {
                    *query = ShelfQuery::default();
                }
                if button("folder", "New Assets panel").show(ui).clicked() {
                    app.ui.dock.focus(crate::docking::Panel::AssetsSecond);
                }
                if button("plus", "Import resources...").show(ui).clicked() {
                    crate::menus::invoke(app, &ctx, "resource.import");
                }
                refresh
            })
            .inner
    });

    if let Some(refresh) = footer.inner.flatten() {
        if refresh.clicked() {
            open = !open;
        }
        crate::shelf_updates::popover(app, ui, &refresh, &mut open);
    }
    ui.data_mut(|data| data.insert_temp(open_id, open));
}
