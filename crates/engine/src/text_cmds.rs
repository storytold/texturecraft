//! Text: an image resource drawn from text in an installed font (or a built-in one), to stamp
//! with the brush as its alpha, place as a decal or fill with. The project keeps the words and
//! settings, so the text can be changed and drawn again

use std::sync::Arc;

use serde_json::{Value, json};
use texturecraft_core::{DEFAULT_TEXELS_PER_EM, TextAlign, TextResolution, TextSettings, TextSize, TextVAlign};
use texturecraft_formats::sanitize_resource_name;
use texturecraft_paint::text::{MAX_TEXELS_PER_EM, MIN_TEXELS_PER_EM, SPACING_EMS, TextImage, TextLayout, render_text_laid_out};

use crate::commands::{CommandSpec, always, bad, color_param, f32p, strp};
use crate::{EngineError, Result, Session, cmd};

// A text image is imported as a resource image, so it fits the largest one
const _: () = assert!(texturecraft_paint::text::MAX_TEXT_SIDE == texturecraft_formats::MAX_IMAGE_SIZE);

/// The longest side of a text image with settings: an image's limit, and less in the browser's memory
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_SIDE: u32 = texturecraft_paint::text::MAX_TEXT_SIDE;
#[cfg(target_arch = "wasm32")]
pub const MAX_SIDE: u32 = 4096;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("text.fonts", "List fonts", [], None, "{} — the installed font families with their styles, and the built-in ones", always, |_, _| Ok(fonts())),
        cmd!(
            "resource.text",
            "Add text",
            [],
            None,
            "{text (lines split at \\n), font?: family (text.fonts; default a common sans-serif), style?: e.g. Bold (default Regular), size?: 8..1024 texels per em (default 256) or \"auto\" (as large as fits the resolution), color?: [r,g,b] linear or \"#rrggbb\" sRGB (default white), align?: \"left\" | \"center\" | \"right\", valign?: \"top\" | \"middle\" | \"bottom\", letterSpacing?, lineSpacing?: ems added, -0.9..10 (default 0), offset?: [x, y] pixels, background?: color, backgroundOpacity?: 0..1 (default 0), resolution?: \"auto\" (around the text) | [width, height] pixels, name?} — draws the text as an image resource with an alpha (white for tool.brush {alpha: {image}}, colored for layer.add.decal); the project keeps the settings for resource.text.set",
            always,
            add_text
        ),
        cmd!(
            "resource.text.set",
            "Change text",
            [],
            None,
            "{name, and any setting of resource.text (font: null for the default)} — draws the text resource again, in one undo step; every fill, mask, alpha and decal using it follows → {name, width, height}",
            always,
            set_text
        ),
        cmd!(
            "resource.text.get",
            "Text settings",
            [],
            None,
            "{name} → the words and settings of a text resource, as resource.text takes them",
            always,
            get_text
        ),
        cmd!(
            "text.font.import",
            "Import font",
            [],
            None,
            "{path: a .ttf, .otf, .ttc or .otc file, dir: the fonts folder to copy it into} — copies the font under a free name and lists its families in text.fonts from now on; returns {path, families}",
            always,
            import_font
        ),
    ]
}

/// Fonts bundled with the app (egui's), used when nothing is installed or in the browser.
#[cfg(not(target_arch = "wasm32"))]
const BUILT_IN: [(&str, &[u8]); 2] = [("Ubuntu Light", epaint_default_fonts::UBUNTU_LIGHT), ("Hack", epaint_default_fonts::HACK_REGULAR)];
/// The built-in fonts' names, in [`provide_built_in_fonts`]'s order.
#[cfg(target_arch = "wasm32")]
const BUILT_IN_NAMES: [&str; 2] = ["Ubuntu Light", "Hack"];
#[cfg(target_arch = "wasm32")]
static BUILT_IN_SOURCE: std::sync::OnceLock<fn() -> [&'static [u8]; 2]> = std::sync::OnceLock::new();

/// The web build's built-in fonts, Ubuntu Light and Hack, from `source`. The browser app already carries egui's faces
/// (deflated, for its download budget), so it says where to get them instead of the engine embedding a second, raw
/// copy. `source` runs once, when text first needs a built-in font. Only the first call counts.
#[cfg(target_arch = "wasm32")]
pub fn provide_built_in_fonts(source: fn() -> [&'static [u8]; 2]) {
    let _ = BUILT_IN_SOURCE.set(source);
}

/// The built-in fonts: names and bytes. On the web the bytes are empty without [`provide_built_in_fonts`].
#[cfg(target_arch = "wasm32")]
fn built_in() -> [(&'static str, &'static [u8]); 2] {
    static BYTES: std::sync::OnceLock<[&'static [u8]; 2]> = std::sync::OnceLock::new();
    let bytes = match BUILT_IN_SOURCE.get() {
        Some(source) => *BYTES.get_or_init(*source),
        None => [&[] as &[u8], &[]],
    };
    [(BUILT_IN_NAMES[0], bytes[0]), (BUILT_IN_NAMES[1], bytes[1])]
}

#[cfg(not(target_arch = "wasm32"))]
fn built_in() -> [(&'static str, &'static [u8]); 2] {
    BUILT_IN
}

/// Families tried, in order, when no font is asked for.
#[cfg(not(target_arch = "wasm32"))]
const DEFAULT_FAMILIES: [&str; 6] = ["Arial", "Segoe UI", "Helvetica", "Liberation Sans", "DejaVu Sans", "Noto Sans"];
/// The style names of a family's plain face, picked when the asked style is missing
#[cfg(not(target_arch = "wasm32"))]
const REGULAR_STYLES: [&str; 4] = ["Regular", "Normal", "Book", "Roman"];
/// Largest font file read, in bytes
pub const MAX_FONT_BYTES: u64 = 128 << 20;

#[cfg(not(target_arch = "wasm32"))]
fn installed() -> &'static [texturecraft_formats::fonts::FontFace] {
    static FONTS: std::sync::OnceLock<Vec<texturecraft_formats::fonts::FontFace>> = std::sync::OnceLock::new();
    FONTS.get_or_init(texturecraft_formats::fonts::system_fonts)
}

/// The faces of the fonts imported since the installed ones were read (`text.font.import`)
#[cfg(not(target_arch = "wasm32"))]
static IMPORTED: std::sync::Mutex<Vec<texturecraft_formats::fonts::FontFace>> = std::sync::Mutex::new(Vec::new());

/// The installed faces and the imported ones, sorted by family then style
#[cfg(not(target_arch = "wasm32"))]
fn faces() -> Vec<texturecraft_formats::fonts::FontFace> {
    let mut faces = installed().to_vec();
    if let Ok(imported) = IMPORTED.lock() {
        faces.extend(imported.iter().cloned());
    }
    faces.sort();
    faces.dedup_by(|a, b| a.family == b.family && a.style == b.style);
    faces
}

/// The file extensions of the font files `text.font.import` takes
pub const FONT_EXTENSIONS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

#[cfg(not(target_arch = "wasm32"))]
fn import_font(_: &mut Session, params: &Value) -> Result<Value> {
    const CMD: &str = "text.font.import";
    let source = std::path::PathBuf::from(strp(params, "path").ok_or_else(|| bad(CMD, "`path` (a font file) is required"))?);
    let dir = std::path::PathBuf::from(strp(params, "dir").ok_or_else(|| bad(CMD, "`dir` (the fonts folder) is required"))?);
    let extension = source.extension().and_then(|extension| extension.to_str()).unwrap_or_default().to_ascii_lowercase();
    if !FONT_EXTENSIONS.contains(&extension.as_str()) {
        return Err(bad(CMD, format!("`{}` is not a font file ({})", source.display(), FONT_EXTENSIONS.join(", "))));
    }

    let size = std::fs::metadata(&source).map_err(|error| bad(CMD, format!("cannot read `{}`: {error}", source.display())))?.len();
    if size > MAX_FONT_BYTES {
        return Err(bad(CMD, format!("`{}` is too large", source.display())));
    }

    if texturecraft_formats::fonts::faces_of(&source).unwrap_or_default().is_empty() {
        return Err(bad(CMD, format!("`{}` holds no font this app can read", source.display())));
    }

    std::fs::create_dir_all(&dir).map_err(|error| bad(CMD, format!("cannot create `{}`: {error}", dir.display())))?;
    let stem = source.file_stem().and_then(|stem| stem.to_str()).unwrap_or("Font");
    let target = crate::library_cmds::free_path(&dir, stem, &extension);
    std::fs::copy(&source, &target).map_err(|error| bad(CMD, format!("cannot copy `{}`: {error}", source.display())))?;

    let added = texturecraft_formats::fonts::faces_of(&target).unwrap_or_default();
    let mut families: Vec<String> = added.iter().map(|face| face.family.clone()).collect();
    families.dedup();
    if let Ok(mut imported) = IMPORTED.lock() {
        imported.extend(added);
    }

    Ok(json!({ "path": target.display().to_string(), "families": families }))
}

#[cfg(target_arch = "wasm32")]
fn import_font(_: &mut Session, _: &Value) -> Result<Value> {
    Err(bad("text.font.import", "the browser has no fonts folder"))
}

fn fonts() -> Value {
    #[cfg(not(target_arch = "wasm32"))]
    let families = {
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for face in faces() {
            match out.last_mut() {
                Some((family, styles)) if *family == face.family => styles.push(face.style),
                _ => out.push((face.family, vec![face.style])),
            }
        }
        out
    };
    #[cfg(target_arch = "wasm32")]
    let families: Vec<(String, Vec<String>)> = Vec::new();
    json!({
        "installed": families.into_iter().map(|(family, styles)| json!({"family": family, "styles": styles})).collect::<Vec<_>>(),
        "builtIn": built_in().map(|(name, _)| name),
    })
}

/// The bytes and face index of `family` in `style` (a regular face when the style is missing),
/// or the first default family installed, else the built-in font.
fn font_bytes(family: Option<&str>, style: Option<&str>) -> Result<(std::borrow::Cow<'static, [u8]>, u32)> {
    let same_name = |left: &str, right: &str| left.eq_ignore_ascii_case(right);
    let built_in = built_in();
    if let Some((_, bytes)) = built_in.iter().find(|(name, _)| family.is_some_and(|wanted| same_name(wanted, name))) {
        return Ok((std::borrow::Cow::Borrowed(bytes), 0));
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let faces = faces();
        let pick = |family: &str| {
            let family_faces: Vec<_> = faces.iter().filter(|face| same_name(&face.family, family)).collect();
            let found = style.and_then(|wanted| family_faces.iter().find(|face| same_name(&face.style, wanted)));
            found
                .or_else(|| family_faces.iter().find(|face| REGULAR_STYLES.iter().any(|regular| same_name(&face.style, regular))))
                .or(family_faces.first())
                .copied()
        };
        let face = match family {
            Some(family_name) => Some(pick(family_name).ok_or_else(|| bad("resource.text", format!("no font family `{family_name}` (see text.fonts)")))?),
            None => DEFAULT_FAMILIES.iter().find_map(|default_family| pick(default_family)),
        };

        if let Some(face) = face {
            let size = std::fs::metadata(&face.path).map(|metadata| metadata.len()).unwrap_or(u64::MAX);
            if size > MAX_FONT_BYTES {
                return Err(bad("resource.text", format!("{} is too large", face.path.display())));
            }

            let bytes = std::fs::read(&face.path).map_err(|error| bad("resource.text", format!("cannot read {}: {error}", face.path.display())))?;
            return Ok((std::borrow::Cow::Owned(bytes), face.index));
        }
    }

    #[cfg(target_arch = "wasm32")]
    let _ = style;
    match family {
        Some(family_name) => Err(bad("resource.text", format!("no font family `{family_name}` (see text.fonts)"))),
        None => Ok((std::borrow::Cow::Borrowed(built_in[0].1), 0)),
    }
}

/// The size an automatic size is measured at before it is scaled to fit
const MEASURE_TEXELS_PER_EM: f32 = 128.0;

/// Draw `settings` as PNG bytes; `budget` bounds the image's memory
fn draw(settings: &TextSettings, budget: u64) -> std::result::Result<Vec<u8>, String> {
    let (font, face_index) = font_bytes(settings.font.as_deref(), settings.style.as_deref()).map_err(|error| error.to_string())?;
    let layout = TextLayout { letter_spacing: settings.letter_spacing, line_spacing: settings.line_spacing, align: settings.align };
    let texels_per_em = match (settings.size, settings.resolution) {
        (TextSize::TexelsPerEm(size), _) => size,
        (TextSize::Auto, TextResolution::Auto) => DEFAULT_TEXELS_PER_EM,
        (TextSize::Auto, TextResolution::Pixels([width, height])) => {
            let measured = render_text_laid_out(&font, face_index, &settings.text, MEASURE_TEXELS_PER_EM, layout)?;
            MEASURE_TEXELS_PER_EM * (width as f32 / measured.width as f32).min(height as f32 / measured.height as f32)
        }
    }
    .clamp(MIN_TEXELS_PER_EM, MAX_TEXELS_PER_EM);
    let image = render_text_laid_out(&font, face_index, &settings.text, texels_per_em, layout)?;
    drop(font);

    let srgb = |color: [f32; 3]| color.map(|channel| (texturecraft_texel::linear_to_srgb(channel.clamp(0.0, 1.0)) * 255.0).round() as u8);
    let plain = settings.resolution == TextResolution::Auto && settings.offset == [0.0; 2] && settings.background_opacity <= 0.0;
    if plain {
        // Just the letters, drawn as text always was
        return texturecraft_formats::coverage_png(image.width, image.height, &image.coverage, srgb(settings.color)).map_err(|error| error.to_string());
    }

    // Settings read from a project file were never clamped by `settings_param`
    let max_offset = MAX_SIDE as f32;
    let [dx, dy] = settings.offset.map(|offset| offset.clamp(-max_offset, max_offset).round() as i64);
    let (width, height) = match settings.resolution {
        TextResolution::Auto => (image.width as i64 + dx.abs(), image.height as i64 + dy.abs()),
        TextResolution::Pixels([width, height]) => (i64::from(width), i64::from(height)),
    };
    let (width, height) = (width.clamp(1, i64::from(MAX_SIDE)) as u32, height.clamp(1, i64::from(MAX_SIDE)) as u32);

    // The image is decoded again once it is a resource, which holds more than the pixels and the PNG together
    let needed = u64::from(width) * u64::from(height) * crate::resource_cmds::DECODED_DRAWING_BYTES_PER_TEXEL;
    if needed > budget {
        return Err(format!("a {width} x {height} text image needs more memory than Max RAM allows"));
    }

    let place = |free: i64, start: bool, middle: bool| {
        if start {
            0
        } else if middle {
            free / 2
        } else {
            free
        }
    };
    let (left, top) = match settings.resolution {
        TextResolution::Auto => (dx.max(0), dy.max(0)),
        TextResolution::Pixels(_) => (
            place(i64::from(width) - i64::from(image.width), settings.align == TextAlign::Left, settings.align == TextAlign::Center) + dx,
            place(i64::from(height) - i64::from(image.height), settings.valign == TextVAlign::Top, settings.valign == TextVAlign::Middle) + dy,
        ),
    };
    let rgba = compose(&image, (width, height), (left, top), settings)?;
    drop(image);
    texturecraft_formats::rgba8_png(width, height, rgba).map_err(|error| error.to_string())
}

/// The letters of `image` at `at` over the background, on an image of `size`: straight sRGB pixels
fn compose(image: &TextImage, size: (u32, u32), at: (i64, i64), settings: &TextSettings) -> std::result::Result<Vec<u8>, String> {
    let (width, height) = (size.0 as usize, size.1 as usize);
    let color = settings.color.map(|channel| channel.clamp(0.0, 1.0));
    let background = settings.background.map(|channel| channel.clamp(0.0, 1.0));
    let background_alpha = settings.background_opacity.clamp(0.0, 1.0);
    let encode = |linear: [f32; 3], alpha: f32| {
        let [r, g, b] = linear.map(|channel| (texturecraft_texel::linear_to_srgb(channel) * 255.0).round() as u8);
        [r, g, b, (alpha * 255.0).round() as u8]
    };
    let empty = if background_alpha > 0.0 { encode(background, background_alpha) } else { encode(color, 0.0) };

    let mut rgba = Vec::new();
    rgba.try_reserve_exact(width * height * 4).map_err(|_| format!("Not enough memory for a {width} x {height} text image"))?;
    rgba.extend(std::iter::repeat_n(empty, width * height).flatten());
    for y in 0..image.height as usize {
        let Ok(row) = usize::try_from(at.1 + y as i64) else { continue };
        if row >= height {
            break;
        }

        for x in 0..image.width as usize {
            let coverage = image.coverage[y * image.width as usize + x];
            let Ok(column) = usize::try_from(at.0 + x as i64) else { continue };
            if coverage == 0 || column >= width {
                continue;
            }

            // The letters over the background, in linear light
            let ink = f32::from(coverage) / 255.0;
            let alpha = ink + background_alpha * (1.0 - ink);
            let mixed = std::array::from_fn(|channel| (color[channel] * ink + background[channel] * background_alpha * (1.0 - ink)) / alpha);
            let at = (row * width + column) * 4;
            rgba[at..at + 4].copy_from_slice(&encode(mixed, alpha));
        }
    }
    Ok(rgba)
}

/// The settings `p` gives over `settings`
fn settings_param(command: &str, p: &Value, mut settings: TextSettings) -> Result<TextSettings> {
    if let Some(text) = p.get("text") {
        let text = text.as_str().filter(|text| !text.trim().is_empty()).ok_or_else(|| bad(command, "`text` is words, not empty"))?;
        settings.text = text.to_string();
    }

    for (key, field) in [("font", &mut settings.font), ("style", &mut settings.style)] {
        match p.get(key) {
            None => {}
            Some(Value::Null) => *field = None,
            Some(Value::String(name)) => *field = Some(name.clone()),
            Some(_) => return Err(bad(command, format!("`{key}` is a name, or null for the default"))),
        }
    }

    match p.get("size") {
        None | Some(Value::Null) => {}
        Some(Value::String(text)) if text == "auto" => settings.size = TextSize::Auto,
        Some(_) => match f32p(p, "size").filter(|size| size.is_finite()) {
            Some(size) => settings.size = TextSize::TexelsPerEm(size.clamp(MIN_TEXELS_PER_EM, MAX_TEXELS_PER_EM)),
            None => return Err(bad(command, "`size` is \"auto\" or texels per em")),
        },
    }

    if let Some(color) = color_param(command, p, "color")? {
        settings.color = color;
    }

    if let Some(background) = color_param(command, p, "background")? {
        settings.background = background;
    }

    if let Some(opacity) = p.get("backgroundOpacity") {
        let opacity = opacity.as_f64().filter(|opacity| opacity.is_finite()).ok_or_else(|| bad(command, "`backgroundOpacity` is 0 to 1"))?;
        settings.background_opacity = (opacity as f32).clamp(0.0, 1.0);
    }

    match p.get("align").map(Value::as_str) {
        None => {}
        Some(Some("left")) => settings.align = TextAlign::Left,
        Some(Some("center")) => settings.align = TextAlign::Center,
        Some(Some("right")) => settings.align = TextAlign::Right,
        Some(_) => return Err(bad(command, "`align` is \"left\", \"center\" or \"right\"")),
    }

    match p.get("valign").map(Value::as_str) {
        None => {}
        Some(Some("top")) => settings.valign = TextVAlign::Top,
        Some(Some("middle")) => settings.valign = TextVAlign::Middle,
        Some(Some("bottom")) => settings.valign = TextVAlign::Bottom,
        Some(_) => return Err(bad(command, "`valign` is \"top\", \"middle\" or \"bottom\"")),
    }

    for (key, spacing) in [("letterSpacing", &mut settings.letter_spacing), ("lineSpacing", &mut settings.line_spacing)] {
        if let Some(value) = p.get(key) {
            let value = value
                .as_f64()
                .filter(|value| value.is_finite())
                .ok_or_else(|| bad(command, format!("`{key}` is ems, {} to {}", SPACING_EMS.start(), SPACING_EMS.end())))?;
            *spacing = (value as f32).clamp(*SPACING_EMS.start(), *SPACING_EMS.end());
        }
    }

    if let Some(offset) = p.get("offset") {
        let max = MAX_SIDE as f32;
        let numbers: Option<Vec<f32>> = offset
            .as_array()
            .and_then(|values| values.iter().map(|value| value.as_f64().map(|value| value as f32).filter(|value| value.is_finite())).collect());
        let Some(&[x, y]) = numbers.as_deref() else {
            return Err(bad(command, "`offset` is [x, y] in pixels"));
        };

        settings.offset = [x.clamp(-max, max), y.clamp(-max, max)];
    }

    match p.get("resolution") {
        None | Some(Value::Null) => {}
        Some(Value::String(text)) if text == "auto" => settings.resolution = TextResolution::Auto,
        Some(value) => {
            let sides: Option<Vec<u32>> =
                value.as_array().and_then(|values| values.iter().map(|side| side.as_u64().and_then(|side| u32::try_from(side).ok())).collect());
            match sides.as_deref() {
                Some(&[width, height]) if (1..=MAX_SIDE).contains(&width) && (1..=MAX_SIDE).contains(&height) => {
                    settings.resolution = TextResolution::Pixels([width, height]);
                }
                _ => return Err(bad(command, format!("`resolution` is \"auto\" or [width, height], 1 to {MAX_SIDE} pixels"))),
            }
        }
    }

    Ok(settings)
}

/// The undo step of a change from `before` to `after`: the one setting changed, or all of them
fn step_name(before: &TextSettings, after: &TextSettings) -> &'static str {
    let changed = [
        (before.text != after.text, "Text: Words"),
        (before.font != after.font || before.style != after.style, "Text: Font"),
        (before.size != after.size, "Text: Size"),
        (before.color != after.color, "Text: Color"),
        (before.align != after.align || before.valign != after.valign, "Text: Alignment"),
        (before.letter_spacing != after.letter_spacing || before.line_spacing != after.line_spacing, "Text: Spacing"),
        (before.offset != after.offset, "Text: Offset"),
        (before.background != after.background || before.background_opacity != after.background_opacity, "Text: Background"),
        (before.resolution != after.resolution, "Text: Resolution"),
    ];
    let mut names = changed.iter().filter(|(changed, _)| *changed).map(|(_, name)| *name);
    match (names.next(), names.next()) {
        (Some(name), None) => name,
        _ => "Text: Settings",
    }
}

/// The settings as `resource.text` and `resource.text.set` take them
pub fn settings_json(settings: &TextSettings) -> Value {
    let size = match settings.size {
        TextSize::Auto => json!("auto"),
        TextSize::TexelsPerEm(size) => json!(size),
    };
    let resolution = match settings.resolution {
        TextResolution::Auto => json!("auto"),
        TextResolution::Pixels(sides) => json!(sides),
    };
    let align = match settings.align {
        TextAlign::Left => "left",
        TextAlign::Center => "center",
        TextAlign::Right => "right",
    };
    let valign = match settings.valign {
        TextVAlign::Top => "top",
        TextVAlign::Middle => "middle",
        TextVAlign::Bottom => "bottom",
    };
    json!({
        "text": settings.text,
        "font": settings.font,
        "style": settings.style,
        "size": size,
        "color": settings.color,
        "align": align,
        "valign": valign,
        "letterSpacing": settings.letter_spacing,
        "lineSpacing": settings.line_spacing,
        "offset": settings.offset,
        "background": settings.background,
        "backgroundOpacity": settings.background_opacity,
        "resolution": resolution,
    })
}

impl Session {
    /// Draw `settings` as a new text resource named after `label`, in one undo step; returns its name
    pub fn add_text_resource(&mut self, label: &str, settings: TextSettings) -> Result<String> {
        const MAX_LABEL_CHARS: usize = 32;

        let png = draw(&settings, crate::materialx_cmds::file_work_budget()).map_err(|error| bad("resource.text", error))?;

        let label: String = label.chars().take(MAX_LABEL_CHARS).collect();
        // Treat the label as text before the importer extracts a basename
        let file_name = sanitize_resource_name(&format!("Text {}.png", label.trim()));
        self.edit("Add text", |session| {
            let name = session.add_image_resource(&file_name, png)?;
            session.doc.project.text_resources.insert(name.clone(), settings);
            Ok(name)
        })
    }

    /// Draw text resource `name` again with `settings`, in one undo step; the drawing before stays when this one fails
    pub fn set_text_settings(&mut self, name: &str, settings: TextSettings) -> Result<()> {
        let before = self.doc.project.text_resources.get(name).ok_or_else(|| EngineError::Other(format!("`{name}` is not a text resource")))?;
        if *before == settings {
            return Ok(());
        }

        let step = step_name(before, &settings);
        let png = draw(&settings, crate::materialx_cmds::file_work_budget()).map_err(|error| EngineError::Other(format!("{name}: {error}")))?;
        let png = Arc::new(png);
        self.edit(step, |session| {
            session.doc.resources.insert(name.to_string(), png);
            session.doc.project.text_resources.insert(name.to_string(), settings);
            Ok(())
        })?;

        // The new drawing replaces the decoded pixels of the one before
        self.images.remove(name);
        self.sync_images();
        Ok(())
    }
}

fn add_text(session: &mut Session, params: &Value) -> Result<Value> {
    let command = "resource.text";
    let text = strp(params, "text").ok_or_else(|| bad(command, "`text` is required"))?;
    let settings = settings_param(command, params, TextSettings::new(text))?;
    let label = strp(params, "name").unwrap_or_else(|| text.lines().next().unwrap_or_default()).to_string();
    let name = session.add_text_resource(&label, settings)?;
    let (width, height) = session.images.get(&name).map(|image| (image.width, image.height)).unwrap_or_default();
    Ok(json!({ "name": name, "width": width, "height": height }))
}

fn set_text(session: &mut Session, params: &Value) -> Result<Value> {
    let command = "resource.text.set";
    let name = strp(params, "name").ok_or_else(|| bad(command, "`name` is required"))?.to_string();
    let current = session.doc.project.text_resources.get(&name).cloned().ok_or_else(|| bad(command, format!("`{name}` is not a text resource")))?;
    let settings = settings_param(command, params, current)?;
    session.set_text_settings(&name, settings).map_err(|error| bad(command, error.to_string()))?;
    let (width, height) = session.images.get(&name).map(|image| (image.width, image.height)).unwrap_or_default();
    Ok(json!({ "name": name, "width": width, "height": height }))
}

fn get_text(session: &mut Session, params: &Value) -> Result<Value> {
    let command = "resource.text.get";
    let name = strp(params, "name").ok_or_else(|| bad(command, "`name` is required"))?;
    let settings = session.doc.project.text_resources.get(name).ok_or_else(|| bad(command, format!("`{name}` is not a text resource")))?;
    Ok(settings_json(settings))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn text_resource_name_keeps_the_label_across_a_slash() {
        let mut session = crate::sample_session(128, 32).unwrap();

        let resource = crate::execute(&mut session, "resource.text", &json!({"text": "1/2", "font": "Hack", "size": 16})).unwrap();

        assert_eq!(resource["name"], "Text_1_2.png");
    }

    #[test]
    fn text_resource_name_keeps_the_explicit_label_across_separators() {
        let mut session = crate::sample_session(128, 32).unwrap();

        let resource =
            crate::execute(&mut session, "resource.text", &json!({"text": "Plan", "name": "plan\\detail/page", "font": "Hack", "size": 16})).unwrap();

        assert_eq!(resource["name"], "Text_plan_detail_page.png");
    }

    #[test]
    fn a_budget_that_holds_the_pixels_but_not_their_decode_is_refused() {
        let side = 64;
        let settings = texturecraft_core::TextSettings {
            font: Some("Hack".into()),
            resolution: texturecraft_core::TextResolution::Pixels([side, side]),
            ..texturecraft_core::TextSettings::new("Hi")
        };
        let pixels_and_png = u64::from(side * side) * 4 * 3;

        assert!(super::draw(&settings, pixels_and_png).is_err(), "the image decoded again as a resource needs more");
        assert!(super::draw(&settings, u64::MAX).is_ok());
    }
}
