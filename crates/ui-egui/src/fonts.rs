//! The UI uses Inter from craft-fonts when available and the framework's bundled faces otherwise.
//! Phosphor supplies the icons. Other scripts come from craft-fonts and system fonts.

use craft::ui::fonts::{EmbeddedFace, FontRef, I18nScripts, SEMIBOLD, Stack, UiFonts};
use egui::{FontData, FontTweak};

use crate::i18n::LANGUAGES;

/// The scripts of the interface languages.
static SCRIPTS: I18nScripts = I18nScripts;

/// The craft-fonts faces this build embeds: empty without `CRAFT_FONTS_DIR`.
static CRAFT_FONTS: &[EmbeddedFace] = include!(concat!(env!("OUT_DIR"), "/craft_fonts.rs"));

// `APP_FACES`: the app's Latin faces by stack name, `("inter", ..)` and `("inter-semibold", ..)`; empty without
// the craft-fonts Latin manifest.
include!(concat!(env!("OUT_DIR"), "/app_fonts.rs"));

/// Inter is drawn a little under its size: its letters are wide.
const INTER_SCALE: f32 = 0.92;

/// The icon font's bytes, `None` where the page has not fetched them.
fn icon_font() -> Option<&'static [u8]> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        Some(egui_phosphor::Variant::Regular.font_bytes())
    }
    #[cfg(target_arch = "wasm32")]
    {
        crate::web_assets::icon_font()
    }
}

/// The font configuration for UI language `language`: the app's faces, the craft-fonts faces and the stack's own
/// fallbacks.
pub fn ui_fonts(language: &str) -> UiFonts<'static> {
    let codes: Vec<&str> = LANGUAGES.iter().map(|l| l.code).collect();
    let fonts = UiFonts::new(&SCRIPTS).languages(&codes).ui_language(language).craft_faces(CRAFT_FONTS);
    with_app_faces(fonts, APP_FACES)
}

fn with_app_faces(mut fonts: UiFonts<'static>, faces: &[(&str, &'static [u8])]) -> UiFonts<'static> {
    for &(name, bytes) in faces {
        let family = if name == "inter-semibold" { FontRef::named(SEMIBOLD) } else { FontRef::proportional() };
        let data = FontData::from_static(bytes).tweak(FontTweak { scale: INTER_SCALE, ..Default::default() });
        fonts = fonts.app_face(name, data, &[family]);
    }

    let Some(bytes) = icon_font() else {
        return fonts;
    };

    // Registering any app face displaces the framework's Inter for that family
    // Keep a text face ahead of Phosphor, whose a–z ligature inputs are blank glyphs
    let families = [FontRef::proportional(), FontRef::named(SEMIBOLD)];
    if faces.is_empty() {
        let defaults = craft::ui::fonts::deflated_default_definitions();
        for family in &families {
            if let Some(name) = defaults.families.get(&family.family()).and_then(|chain| chain.first())
                && let Some(data) = defaults.font_data.get(name)
            {
                let mut data = data.as_ref().clone();
                data.tweak.scale = INTER_SCALE;
                fonts = fonts.app_face(name, data, std::slice::from_ref(family));
            }
        }
    }

    fonts.app_face("phosphor", FontData::from_static(bytes), &families)
}

/// The font stack installed in the egui context, and the language it was built for.
pub struct InstalledFonts {
    stack: Stack,
    language: String,
}

impl InstalledFonts {
    /// Rebuilds and installs the stack when the UI language changed, so the language's own script leads.
    pub fn follow(&mut self, ctx: &egui::Context, language: &str) {
        if self.language != language {
            *self = install(ctx, language);
        }
    }

    /// Whether the stack draws the scripts of language `code` (the picker lists a language no font draws by its
    /// English name).
    pub fn covers_language(&self, code: &str) -> bool {
        self.stack.covers_language(code, true)
    }
}

fn install(ctx: &egui::Context, language: &str) -> InstalledFonts {
    InstalledFonts { stack: ui_fonts(language).install(ctx), language: language.to_owned() }
}

/// Installs the app's fonts for `language` in `ctx`, once at startup.
pub fn install_fonts(ctx: &egui::Context, language: &str) -> InstalledFonts {
    #[cfg(target_arch = "wasm32")]
    texturecraft_engine::text_cmds::provide_built_in_fonts(engine_fonts);
    install(ctx, language)
}

/// The engine's built-in text fonts, Ubuntu Light and Hack, copied once from the deflated defaults. Empty when a face
/// is unavailable (the text command then reports the font as unusable).
#[cfg(target_arch = "wasm32")]
fn engine_fonts() -> [&'static [u8]; 2] {
    let fonts = craft::ui::fonts::deflated_default_definitions();
    let face = |name: &str| -> &'static [u8] {
        match fonts.font_data.get(name) {
            Some(data) => Vec::leak((*data.font).as_ref().to_vec()),
            None => &[],
        }
    };
    [face("Ubuntu-Light"), face("Hack")]
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn lowercase_and_icons_draw_without_craft_fonts() {
        let stack = with_app_faces(UiFonts::new(&SCRIPTS), &[]).stack();
        let mut fonts = egui::epaint::text::Fonts::new(Default::default(), stack.flat_definitions());
        let mut view = fonts.with_pixels_per_point(1.0);

        for family in [FontRef::proportional(), FontRef::named(SEMIBOLD)] {
            let id = egui::FontId::new(14.0, family.family());
            for ch in ('a'..='z').chain(egui_phosphor::regular::EYE.chars()) {
                let galley = view.layout_no_wrap(ch.to_string(), id.clone(), egui::Color32::WHITE);
                assert!(view.glyph_width(&id, ch) > 0.0 && galley.mesh_bounds.is_positive(), "{family:?} failed to draw {ch:?}");
            }
        }
    }
}
