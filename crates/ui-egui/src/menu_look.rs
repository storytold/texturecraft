//! How TextureCraft's menus look; the shared components keep their own defaults for the other apps

use std::sync::{Arc, OnceLock};

use craft::theme::{AppSizes, SizeValue};
use craft::ui::buttons::ActiveLook;
use craft::ui::contract::overlay::PopupExit;
use craft::ui::list::{ChosenOption, CommandHighlight};
use craft::ui::menu::{BarMenuWidth, MenuGutters, MenuHeadingLook, MenuRowLook, MenuRows, MenuShortcutType, MenuTitleLook};
use craft::ui::pickers::PickListHeading;
use craft::ui::runtime::env::{RootEnv, with_env};
use craft::ui::style::PopupLook;
use egui::{Ui, UiBuilder};

/// Height of a menu's rows, in points: airier than a control, so a long menu is easy to scan
const MENU_ROW_HEIGHT: f32 = 28.0;

/// The least width of a menu, in points: short menus stay as narrow as their rows let them
const MENU_LEAST_WIDTH: f32 = 120.0;

/// The least width of the menu bar's menus, in points, so their shortcuts stand clear of the labels
const BAR_MENU_LEAST_WIDTH: u16 = 220;

/// Size of a menu's text and its line's height, in points: a step over the panels' text
const MENU_TEXT: (f32, f32) = (13.0, 17.0);

/// Gives every menu and open list its look, the same in every panel and window
pub(crate) fn set_root(root: &mut RootEnv) {
    root.sizes = sizes();
    root.values.set(CommandHighlight::Hover);
    root.values.set(MenuTitleLook::Button);
    root.values.set(BarMenuWidth(BAR_MENU_LEAST_WIDTH));
    root.values.set(MenuHeadingLook::Overline);
    root.values.set(PickListHeading::ItalicCaption);
    root.values.set(MenuRows::Large);
    root.values.set(MenuRowLook::Plate);
    root.values.set(MenuGutters::Start);
    root.values.set(MenuShortcutType::Label);
    root.values.set(ChosenOption::Tint);
    root.values.set(PopupExit::AtOnce);
    root.values.set(PopupLook::Card);
}

/// `body` with the menus it opens in rows as high as a panel's; a menu floats, so the scope takes no room beside its button
pub(crate) fn small_menus<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    small_rows(&mut ui.new_child(UiBuilder::new()), body)
}

/// `body`, the rows of a menu that is already open, at the height of a panel's rows
pub(crate) fn small_rows<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(MenuRows::Item);
            overrides.values.set(MenuGutters::Fit);
            overrides.values.set(PopupLook::Tool);
        },
        body,
    )
}

/// `body` with each dropdown and its open list as one light-edged box, the chosen row darker, as the Settings tab of Export textures draws them
pub(crate) fn joined_lists<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(PopupLook::Joined);
            overrides.values.set(ChosenOption::Sunken);
        },
        body,
    )
}

/// `body` with the headings of the menus it opens as written, for a heading that is a sentence rather than a title
pub(crate) fn written_headings<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        &mut ui.new_child(UiBuilder::new()),
        |overrides| {
            overrides.values.set(MenuHeadingLook::Caption);
        },
        body,
    )
}

/// `body` with the icon button of an open menu standing as a tab over it instead of filled with the accent
pub(crate) fn menu_button<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    tab_button(ui, ActiveLook::Tab, body)
}

/// [`menu_button`] for the bar over a list, whose buttons have more room between the icon and its arrow
pub(crate) fn list_menu_button<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    tab_button(ui, ActiveLook::WideTab, body)
}

fn tab_button<R>(ui: &mut Ui, look: ActiveLook, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(look);
        },
        body,
    )
}

/// The size overrides, built once because the root is set on every frame
fn sizes() -> Arc<AppSizes> {
    static SIZES: OnceLock<Arc<AppSizes>> = OnceLock::new();

    SIZES
        .get_or_init(|| {
            let mut sizes = AppSizes::default();
            let (text, line) = MENU_TEXT;
            for (token, value) in [
                ("size.popup_min", MENU_LEAST_WIDTH),
                ("size.row.menu", MENU_ROW_HEIGHT),
                ("typography.body_large.size", text),
                ("typography.body_large.line_height", line),
            ] {
                sizes.all.insert(token.into(), SizeValue::Number(value));
            }
            Arc::new(sizes)
        })
        .clone()
}
