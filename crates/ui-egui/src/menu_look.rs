//! How TextureCraft's menus look; the shared components keep their own defaults for the other apps

use std::sync::{Arc, OnceLock};

use craft::theme::{AppSizes, SizeValue};
use craft::ui::buttons::ActiveLook;
use craft::ui::contract::overlay::PopupExit;
use craft::ui::list::{ChosenOption, CommandHighlight};
use craft::ui::menu::{MenuHeadingLook, MenuRows, MenuTitleLook};
use craft::ui::pickers::PickListHeading;
use craft::ui::runtime::env::{RootEnv, with_env};
use egui::Ui;

/// Height of a menu's rows, in points: airier than a control, so a long menu is easy to scan
const MENU_ROW_HEIGHT: f32 = 28.0;

/// Size of a menu's text and its line's height, in points: a step over the panels' text
const MENU_TEXT: (f32, f32) = (13.0, 17.0);

/// Gives every menu and open list its look, the same in every panel and window
pub(crate) fn set_root(root: &mut RootEnv) {
    root.sizes = sizes();
    root.values.set(CommandHighlight::Hover);
    root.values.set(MenuTitleLook::Button);
    root.values.set(MenuHeadingLook::Overline);
    root.values.set(PickListHeading::ItalicCaption);
    root.values.set(MenuRows::Large);
    root.values.set(ChosenOption::Tint);
    root.values.set(PopupExit::AtOnce);
}

/// `body` with the menus it opens in rows as high as a panel's: the small menus of a panel's own buttons and rows
pub(crate) fn small_menus<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(MenuRows::Item);
        },
        body,
    )
}

/// `body` with the icon button of an open menu sunken instead of filled with the accent
pub(crate) fn menu_button<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    with_env(
        ui,
        |overrides| {
            overrides.values.set(ActiveLook::Sunken);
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
            for (token, value) in [("size.row.menu", MENU_ROW_HEIGHT), ("typography.body_large.size", text), ("typography.body_large.line_height", line)] {
                sizes.all.insert(token.into(), SizeValue::Number(value));
            }
            Arc::new(sizes)
        })
        .clone()
}
