//! The strip at the top of the window: the app icon at the very left, the menus and the mode label,
//! and the window's title bar unless the system draws one. As the title bar it is craft-ui's
//! `shell::TitleBar`: its free area moves the window and follows the system's double-click
//! setting, and on a window without an OS frame it has the caption buttons of the desktop's
//! layout. Where the app draws the frame, [`window_edges`] puts craft-ui's resize grips on the
//! window's edges and corners on every system (on Windows they answer the window's hit test)
//!
//! Who draws the frame is decided once at startup ([`TitleBar::decide`]): Windows draws no OS
//! frame, macOS keeps its traffic lights over the strip (a full-size content view with a hidden
//! title), Linux and the BSDs follow craft-window's probe (the app draws the frame where the
//! compositor leaves it to the app, as GNOME does). `TEXTURECRAFT_TITLEBAR=app` or `=system`
//! overrides that, and Settings › Interface › System title bar brings the OS frame back on the
//! next start. The web build has no window frame: the strip is the menu bar.

use craft_ui::contract::overlay::{Resize, ResizeEdges};
use craft_ui::contract::{Common, ContainerProps, Mount, Props as _, ShowContainer as _};
use craft_ui::runtime::windows::WindowHost;
use craft_window::policy::{Decision, TitleBarPref};
use craft_window::{Frame, Layout};
use egui::emath::GuiRounding as _;
use egui::{Color32, Id, Rect, Ui, ViewportCommand, pos2, vec2};

mod window_edges;
mod window_edges_style;

use window_edges::WindowEdges;

use crate::TextureCraftApp;
use crate::theme::Tokens;

/// Who draws the window's title bar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TitleBar {
    /// The system (or the browser) draws it: the strip is the menu bar.
    #[default]
    System,
    /// macOS: the traffic lights sit over the strip, which keeps room for them at its left.
    Integrated,
    /// No OS frame: the strip is the title bar, with the window buttons in this layout.
    App(Layout),
}

/// The app icon's side, in points.
const ICON: f32 = 16.0;
/// The space between the icon and the menus.
const PAD: f32 = 8.0;

/// The app icon's PNGs (`assets/app-icon/hicolor`), smallest first: the strip draws the one that
/// fills [`ICON`] points at the screen's scale without being stretched.
const ICONS: [(f32, &[u8]); 5] = [
    (16.0, include_bytes!("../../../assets/app-icon/hicolor/16x16/apps/ai.storyteller.texturecraft.png")),
    (24.0, include_bytes!("../../../assets/app-icon/hicolor/24x24/apps/ai.storyteller.texturecraft.png")),
    (32.0, include_bytes!("../../../assets/app-icon/hicolor/32x32/apps/ai.storyteller.texturecraft.png")),
    (48.0, include_bytes!("../../../assets/app-icon/hicolor/48x48/apps/ai.storyteller.texturecraft.png")),
    (64.0, include_bytes!("../../../assets/app-icon/hicolor/64x64/apps/ai.storyteller.texturecraft.png")),
];

/// The override variable's prefix: `TEXTURECRAFT_TITLEBAR`.
const PREFIX: craft_window::Prefix = craft_window::Prefix::new("TEXTURECRAFT");

/// The Nightly strip's icon PNGs, same sizes: the deeper background tells the two windows apart at
/// a glance and matches the packaged Nightly icon.
const NIGHTLY_ICONS: [(f32, &[u8]); 5] = [
    (16.0, include_bytes!("../../../assets/app-icon/nightly/16.png")),
    (24.0, include_bytes!("../../../assets/app-icon/nightly/24.png")),
    (32.0, include_bytes!("../../../assets/app-icon/nightly/32.png")),
    (48.0, include_bytes!("../../../assets/app-icon/nightly/48.png")),
    (64.0, include_bytes!("../../../assets/app-icon/nightly/64.png")),
];

impl TitleBar {
    /// Decide who draws the title bar; call once at startup, before the window is created, and
    /// hand the decision to the window ([`viewport`]) and the runtime (`framework::install`).
    /// `system` is Settings › Interface › System title bar; `backend` is the one the window opens on.
    pub fn decide(system: bool, backend: craft_host::target::Backend) -> Decision {
        let choice = craft_window::Choice::probe(PREFIX);
        let wanted = Self::from_choice(choice.frame(), choice.overridden(), system);
        let pref = if wanted == TitleBar::System { TitleBarPref::System } else { TitleBarPref::Integrated };
        craft_window::policy::decide_for(PREFIX, backend, pref)
    }

    /// The bar a decided `frame` gives.
    pub fn of(frame: &craft_window::policy::Frame) -> TitleBar {
        use craft_window::policy::Frame as Decided;
        match frame {
            Decided::Native => TitleBar::System,
            Decided::Inset(_) => TitleBar::Integrated,
            Decided::Integrated(captions) => TitleBar::App(captions.layout.clone()),
        }
    }

    /// `TEXTURECRAFT_TITLEBAR` (`overridden`) wins, then the System title bar setting. Otherwise
    /// Windows draws its own caption, macOS integrates the traffic lights and the other systems
    /// take craft-window's `frame`.
    fn from_choice(frame: &Frame, overridden: Option<bool>, system: bool) -> TitleBar {
        if overridden.is_none() && system {
            return TitleBar::System;
        }

        match frame {
            Frame::App(layout) => TitleBar::App(layout.clone()),
            Frame::Desktop if overridden.is_some() => TitleBar::System,
            Frame::Desktop if cfg!(windows) => TitleBar::App(Layout::default()),
            Frame::Desktop if cfg!(target_os = "macos") => TitleBar::Integrated,
            Frame::Desktop => TitleBar::System,
        }
    }

    /// The name `ui.inspect` reports: `app`, `integrated` or `system`.
    pub fn name(&self) -> &'static str {
        match self {
            TitleBar::System => "system",
            TitleBar::Integrated => "integrated",
            TitleBar::App(_) => "app",
        }
    }
}

/// `builder` with the decided frame: decorations off for the app's own, and on macOS the content
/// under a transparent title bar without its title.
pub fn viewport(decision: &Decision, builder: egui::ViewportBuilder) -> egui::ViewportBuilder {
    craft_window::policy::apply(builder, &decision.frame)
}

/// The strip's height: the body text with room around it, 28 to 32 points (so the macOS traffic
/// lights and Windows-sized caption buttons fit it).
pub fn height(ui: &Ui) -> f32 {
    (ui.text_style_height(&egui::TextStyle::Body) + 14.0).clamp(28.0, 32.0)
}

/// The strip: the app icon, then the menus; the menu bar, or craft-ui's title bar where the app draws the frame
pub fn show(app: &mut TextureCraftApp, ui: &mut Ui) {
    let tokens = Tokens::get(ui.ctx());
    let frame = WindowHost::of(ui.ctx()).frame();
    if matches!(frame, craft_window::policy::Frame::Native) {
        egui::Panel::top("menu_bar").exact_size(height(ui)).show_separator_line(false).frame(egui::Frame::NONE.fill(tokens.chrome)).show(ui, |ui| {
            let rect = ui.max_rect();
            let content = Rect::from_min_max(pos2(rect.left() + PAD, rect.top()), pos2(rect.right() - PAD, rect.bottom()));
            ui.scope_builder(egui::UiBuilder::new().max_rect(content).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                paint_icon(ui);
                crate::menus::menu_bar(app, ui);
            });
        });
        return;
    }

    egui::Panel::top("menu_bar").show_separator_line(false).frame(egui::Frame::NONE.fill(tokens.chrome)).show(ui, |ui| {
        let bar = craft_ui::shell::TitleBar::new()
            .show(ui, |ui, _| {
                paint_icon(ui);
                crate::menus::menu_bar(app, ui);
            })
            .output;
        if bar.close_requested {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    });
}

/// The app icon at the cursor, [`ICON`] points square, centred on the row and on whole pixels.
fn paint_icon(ui: &mut Ui) {
    let ppp = ui.ctx().pixels_per_point();
    let icons = if crate::os_window::stable_services_allowed() { &ICONS } else { &NIGHTLY_ICONS };
    let Some(&(px, png)) = icons.iter().find(|(px, _)| *px >= ICON * ppp - 0.5).or(icons.last()) else { return };
    let id = Id::unique(("app_icon", px as u32));
    let texture = match ui.data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)) {
        Some(t) => t,
        None => {
            // Decoded once per size; a PNG that doesn't decode leaves the space empty.
            let t = craft_image_codecs::decode(png).ok().map(|img| {
                let size = [img.width() as usize, img.height() as usize];
                let rgba = img.to_rgba8();
                ui.ctx().load_texture("app_icon", egui::ColorImage::from_rgba_unmultiplied(size, &rgba), egui::TextureOptions::LINEAR)
            });
            ui.data_mut(|d| d.insert_temp(id, t.clone()));
            t
        }
    };
    let row = ui.max_rect();
    let min = pos2(ui.cursor().min.x, row.center().y - ICON / 2.0).round_to_pixels(ppp);
    if let Some(t) = texture {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(t.id(), Rect::from_min_size(min, vec2(ICON, ICON)), uv, Color32::WHITE);
    }
    // The menu titles have no padding of their own: the gap the strip keeps at its edges.
    ui.add_space(ICON + PAD);
}

/// The window's resize grips; first in the root pass, so the empty container lies under every widget
pub fn window_edges(ui: &mut Ui) {
    let ctx = ui.ctx().clone();

    // The system's frame has its own edges, and craft-ui lays no grips there: the container would cost every frame for nothing
    if matches!(WindowHost::of(&ctx).frame(), craft_window::policy::Frame::Native) {
        return;
    }

    // An open popup keeps its presses: Windows' hit test would answer an edge before the popup saw them
    let edges = if egui::Popup::is_any_open(&ctx) { Resize::edges(ResizeEdges::NONE) } else { Resize::GRIPS };
    let mut window = ui.new_child(egui::UiBuilder::new().max_rect(ctx.content_rect()));
    let props = ContainerProps::new().mount(Mount::window(edges));
    WindowEdges { common: Common::new(), props }.id_salt("window_edges").show(&mut window, |_, _| {});
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(target_arch = "wasm32"))]
    use egui_kittest::kittest::Queryable as _;

    #[test]
    fn the_override_wins_then_the_setting_then_the_platform() {
        let gnome = Frame::App(Layout::parse("appmenu:close"));

        // The environment override wins regardless of the saved setting
        for system in [false, true] {
            assert_eq!(TitleBar::from_choice(&gnome, Some(true), system), TitleBar::App(Layout::parse("appmenu:close")));
            assert_eq!(TitleBar::from_choice(&Frame::Desktop, Some(false), system), TitleBar::System);
        }

        // The saved setting selects the system frame without an override
        assert_eq!(TitleBar::from_choice(&gnome, None, true), TitleBar::System);
        assert_eq!(TitleBar::from_choice(&Frame::Desktop, None, true), TitleBar::System);

        // Otherwise the desktop determines who draws the frame
        assert_eq!(TitleBar::from_choice(&gnome, None, false), TitleBar::App(Layout::parse("appmenu:close")));
        let desktop = TitleBar::from_choice(&Frame::Desktop, None, false);
        let expected = if cfg!(windows) {
            TitleBar::App(Layout::default())
        } else if cfg!(target_os = "macos") {
            TitleBar::Integrated
        } else {
            TitleBar::System
        };
        assert_eq!(desktop, expected);
    }

    /// How far in from an edge the tests press: as deep as the old resize zones of the other systems reached
    #[cfg(not(target_arch = "wasm32"))]
    const EDGE_INSET_POINTS: f32 = 5.0;

    /// TextureCraft's whole window, framed by the app, at `ppp` physical pixels per point
    #[cfg(not(target_arch = "wasm32"))]
    fn framed_app(ppp: f32) -> egui_kittest::Harness<'static, TextureCraftApp> {
        app_window(ppp, crate::framework::install_framed)
    }

    /// TextureCraft's whole window at `ppp` physical pixels per point, its runtime installed by `install`
    #[cfg(not(target_arch = "wasm32"))]
    fn app_window(ppp: f32, install: fn(&egui::Context)) -> egui_kittest::Harness<'static, TextureCraftApp> {
        let session = texturecraft_engine::sample_session(256, 64).expect("the sample project opens");
        let mut harness = egui_kittest::Harness::builder()
            .with_size(vec2(1000.0, 700.0))
            .with_pixels_per_point(ppp)
            .with_context_setup(install)
            .build_eframe(|cc| TextureCraftApp::new(cc, session));
        harness.run_steps(4);
        harness
    }

    /// What the window's hit test answers at `at` (on Windows the window procedure asks the same)
    #[cfg(not(target_arch = "wasm32"))]
    fn hit(harness: &egui_kittest::Harness<'_, TextureCraftApp>, at: egui::Pos2) -> Option<craft_ui::runtime::windows::WindowHit> {
        WindowHost::of(&harness.ctx).caption_regions(egui::ViewportId::ROOT).and_then(|regions| regions.hit(at))
    }

    /// Windows had no resize zones at all (#1017): a window the app frames resizes from its edges and corners
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_window_resizes_from_every_edge_and_corner() {
        use craft_ui::runtime::windows::{ResizeEdge, WindowHit};
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for ppp in [1.0, 1.5, 2.0] {
            let harness = framed_app(ppp);
            let window = harness.ctx.content_rect();
            let center = window.center();
            let cases = [
                (pos2(center.x, window.top() + EDGE_INSET_POINTS), ResizeEdge::Top),
                (pos2(center.x, window.bottom() - EDGE_INSET_POINTS), ResizeEdge::Bottom),
                (pos2(window.left() + EDGE_INSET_POINTS, center.y), ResizeEdge::Left),
                (pos2(window.right() - EDGE_INSET_POINTS, center.y), ResizeEdge::Right),
                (window.left_top() + vec2(EDGE_INSET_POINTS, EDGE_INSET_POINTS), ResizeEdge::TopLeft),
                (window.right_top() + vec2(-EDGE_INSET_POINTS, EDGE_INSET_POINTS), ResizeEdge::TopRight),
                (window.left_bottom() + vec2(EDGE_INSET_POINTS, -EDGE_INSET_POINTS), ResizeEdge::BottomLeft),
                (window.right_bottom() + vec2(-EDGE_INSET_POINTS, -EDGE_INSET_POINTS), ResizeEdge::BottomRight),
            ];

            for (at, edge) in cases {
                assert_eq!(hit(&harness, at), Some(WindowHit::Resize(edge)), "{at:?} at {ppp}x resizes from {edge:?}");
            }
            assert!(!matches!(hit(&harness, center), Some(WindowHit::Resize(_))), "the middle of the window resizes nothing at {ppp}x");
        }
    }

    /// An open menu keeps its presses at the window's edge, and the edge resizes again once it closes
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn an_open_menu_takes_the_window_edges() {
        use craft_ui::runtime::windows::WindowHit;
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut harness = framed_app(1.0);
        let window = harness.ctx.content_rect();
        let edge = pos2(window.left() + EDGE_INSET_POINTS, window.center().y);
        assert!(matches!(hit(&harness, edge), Some(WindowHit::Resize(_))), "the left edge resizes with no menu open");

        harness.get_by_label("File").click();
        harness.run_steps(3);
        assert!(egui::Popup::is_any_open(&harness.ctx), "the File menu opened");
        assert!(!matches!(hit(&harness, edge), Some(WindowHit::Resize(_))), "the left edge is the menu's while it is open");

        harness.key_press(egui::Key::Escape);
        harness.run_steps(3);
        assert!(!egui::Popup::is_any_open(&harness.ctx), "Escape closed the menu");
        assert!(matches!(hit(&harness, edge), Some(WindowHit::Resize(_))), "the left edge resizes again");
    }

    /// A window the system frames keeps the system's edges: the app lays no grips of its own there
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_system_frame_keeps_its_own_edges() {
        use craft_ui::runtime::windows::WindowHit;
        let _language = crate::i18n::TEST_LANGUAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let harness = app_window(1.0, crate::framework::install_headless);
        let window = harness.ctx.content_rect();
        let edge = pos2(window.left() + EDGE_INSET_POINTS, window.center().y);
        assert!(!matches!(hit(&harness, edge), Some(WindowHit::Resize(_))), "the left edge is the system's");
    }
}
