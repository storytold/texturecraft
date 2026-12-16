//! SVG image resources: the project keeps the SVG file and how it is drawn, and holds a PNG of the current drawing as the resource, so every fill, mask, alpha and stencil uses it as it uses any image; a new resolution, crop or element draws the file again

use std::sync::Arc;

use craft_svg::tree::draw::{render, resvg::tiny_skia};
use craft_svg::tree::usvg;
use serde_json::{Value, json};
use texturecraft_core::{SvgCrop, SvgElement, SvgResolution, SvgSettings};

use crate::commands::{CommandSpec, always, bad, strp};
use crate::{EngineError, Result, Session, cmd};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "resource.svg",
            "Import SVG",
            [],
            None,
            "{path — an .svg or .svgz file, resolution?: \"auto\" (the largest texture set, default) | \"file\" (the file's own size) | pixels of the longer side, crop?: \"page\" (default) | \"bounds\" (around what is drawn) | \"square\" (bounds made square) | [x, y, width, height] in the file's units, element?: {index, class?} (one top-level element alone, as `resource.svg.parts` lists them), name?} → {name, width, height, warnings}",
            always,
            import
        ),
        cmd!(
            "resource.svg.set",
            "Set SVG drawing",
            [],
            None,
            "{name, resolution?, crop?, element? (null: the whole drawing)} — draws the kept SVG again, one undo step → {name, width, height, warnings}",
            always,
            set
        ),
        cmd!(
            "resource.svg.parts",
            "List SVG elements",
            [],
            None,
            "{name} → {parts: [{index, class, shared}]}: the top-level elements of an SVG resource, for `element`",
            always,
            parts
        ),
    ]
}

/// The longest side a drawing may have: an image's limit, and less in the browser's memory
#[cfg(not(target_arch = "wasm32"))]
const MAX_SIDE: u32 = texturecraft_formats::MAX_IMAGE_SIZE;
#[cfg(target_arch = "wasm32")]
const MAX_SIDE: u32 = 4096;

/// The side of an automatic drawing in a project with no texture set to match, in texels
const SIDE_WITHOUT_TEXTURE_SET: u32 = 1024;

/// usvg recurses while it converts; native drawing runs on a thread with this stack, so the default nesting limits of craft-svg hold
#[cfg(not(target_arch = "wasm32"))]
const DRAW_STACK_BYTES: usize = 32 << 20;

/// A drawn SVG: PNG bytes, and what the drawing left out
pub(crate) struct Drawn {
    pub png: Vec<u8>,
    pub warnings: Vec<String>,
}

/// A drawn SVG as straight RGBA pixels, and what the drawing left out
struct Pixels {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    warnings: Vec<String>,
}

fn limits() -> craft_svg::tree::Limits {
    let limits = craft_svg::tree::Limits::default();

    // The browser draws on its own stack, which holds about 34 levels
    #[cfg(target_arch = "wasm32")]
    let limits = craft_svg::tree::Limits { depth: 32, tree_depth: 32, ..limits };
    limits
}

/// Options that never read an image the SVG names: neither a file nor embedded data
fn options() -> usvg::Options<'static> {
    usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver { resolve_data: Box::new(|_, _, _| None), resolve_string: Box::new(|_, _| None) },
        ..usvg::Options::default()
    }
}

/// Draw SVG file `bytes` with `settings`; `auto` is the automatic resolution's side
pub(crate) fn draw(bytes: &[u8], settings: &SvgSettings, auto: u32, budget: u64) -> std::result::Result<Drawn, String> {
    on_draw_stack(|| {
        let drawn = draw_pixels(bytes, settings, auto, budget)?;
        let png = texturecraft_formats::rgba8_png(drawn.width, drawn.height, drawn.rgba).map_err(|error| error.to_string())?;
        Ok(Drawn { png, warnings: drawn.warnings })
    })
}

/// Part `element` of SVG file `bytes` alone, cropped to what it draws, `side` pixels on its longer side: width, height and straight RGBA pixels, for a part picker's small pictures
pub fn draw_part_preview(bytes: &[u8], element: SvgElement, side: u32) -> std::result::Result<(u32, u32, Vec<u8>), String> {
    let settings = SvgSettings { resolution: SvgResolution::Pixels(side), crop: SvgCrop::Bounds, element: Some(element) };
    let budget = crate::materialx_cmds::file_work_budget();
    on_draw_stack(|| draw_pixels(bytes, &settings, side, budget).map(|drawn| (drawn.width, drawn.height, drawn.rgba)))
}

/// Runs `job` natively on a thread with [`DRAW_STACK_BYTES`]; the browser draws on its own stack
fn on_draw_stack<T: Send>(job: impl FnOnce() -> std::result::Result<T, String> + Send) -> std::result::Result<T, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::thread::scope(|scope| {
            std::thread::Builder::new()
                .name("svg-draw".into())
                .stack_size(DRAW_STACK_BYTES)
                .spawn_scoped(scope, job)
                .map_err(|error| format!("could not start drawing: {error}"))?
                .join()
                .map_err(|_| "the SVG could not be drawn".to_string())?
        })
    }

    #[cfg(target_arch = "wasm32")]
    job()
}

fn draw_pixels(bytes: &[u8], settings: &SvgSettings, auto: u32, budget: u64) -> std::result::Result<Pixels, String> {
    let limits = limits();
    let text = craft_svg::tree::text(bytes, &limits).map_err(|error| error.to_string())?;
    let checked = craft_svg::tree::preflight(&text, &limits).map_err(|error| error.to_string())?;

    let mut warnings: Vec<String> = checked
        .unsupported_elements()
        .into_iter()
        .map(|(element, count)| format!("{count} <{element}> element{} left out: not drawn from SVG files", if count == 1 { "" } else { "s" }))
        .collect();
    let images = count_images(&text);
    if images > 0 {
        warnings.push(format!("{images} <image> element{} left out: pictures inside SVG files are not read", if images == 1 { "" } else { "s" }));
    }

    // One element alone: the file without the other top-level elements, its shared definitions kept
    let alone = match &settings.element {
        Some(element) => match only_element(&text, &checked.top_level_parts(), element) {
            Some(alone) => Some(alone),
            None => {
                warnings.push(format!("the file has no element {} any more: the whole drawing is drawn", element.index + 1));
                None
            }
        },
        None => None,
    };
    let tree = match alone {
        Some(alone) => craft_svg::tree::parse_text(&alone, &limits, &options()),
        None => checked.parse(&options()),
    }
    .map_err(|error| error.to_string())?;

    let area = crop_area(&tree, settings.crop).ok_or_else(|| "the drawing has nothing in it to crop to".to_string())?;
    let side = match settings.resolution {
        SvgResolution::Auto => auto,
        SvgResolution::File => area.width().max(area.height()).ceil() as u32,
        SvgResolution::Pixels(pixels) => pixels,
    };
    if side > MAX_SIDE {
        return Err(format!("{side} px is over the largest drawing, {MAX_SIDE} px"));
    }

    let side = side.max(1);
    let scale = side as f32 / area.width().max(area.height());
    let width = ((area.width() * scale).round() as u32).clamp(1, MAX_SIDE);
    let height = ((area.height() * scale).round() as u32).clamp(1, MAX_SIDE);
    let transform = tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, -area.x() * scale, -area.y() * scale);

    // The drawing is decoded again once it is a resource, which holds more than drawing it
    let texels = u64::from(width) * u64::from(height);
    if texels.saturating_mul(crate::resource_cmds::DECODED_DRAWING_BYTES_PER_TEXEL) > budget {
        return Err(format!("a {width} x {height} drawing needs more memory than Max RAM allows"));
    }

    // The PNG is held beside the pixmap, whose own buffer becomes the straight copy
    let held = texels * 4;
    let pixmap = render(&tree, transform, width, height, held, budget).map_err(|refusal| refusal.message)?;

    let rgba = pixmap.take_demultiplied();
    Ok(Pixels { width, height, rgba, warnings })
}

/// `<image>` elements, which [`options`] never reads
fn count_images(text: &str) -> usize {
    const IMAGE_TAG_START: &str = "<image";
    text.match_indices(IMAGE_TAG_START)
        .filter(|(at, _)| text[at + IMAGE_TAG_START.len()..].starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>'))
        .count()
}

/// The SVG text with only top-level element `element` and the shared ones (`defs`, `style`); none when the file has no such element or its class, when given, changed
fn only_element(text: &str, parts: &[craft_svg::tree::TopLevelPart<'_>], element: &SvgElement) -> Option<String> {
    let chosen = parts.get(element.index).filter(|part| !part.shared && element.class.as_deref().is_none_or(|class| part.class == Some(class)))?;
    let (first, last) = (parts.first()?, parts.last()?);
    let mut alone = String::with_capacity(text.len());
    alone.push_str(text.get(..first.span.start)?);
    for part in parts.iter().filter(|part| part.shared || part.span == chosen.span) {
        alone.push_str(text.get(part.span.clone())?);
    }
    alone.push_str(text.get(last.span.end..)?);
    Some(alone)
}

/// The part of the drawing kept, in the file's units
fn crop_area(tree: &usvg::Tree, crop: SvgCrop) -> Option<tiny_skia::Rect> {
    let page = || tiny_skia::Rect::from_xywh(0.0, 0.0, tree.size().width(), tree.size().height());
    match crop {
        SvgCrop::Page => page(),
        SvgCrop::Bounds => tree.root().abs_stroke_bounding_box().to_non_zero_rect().map(|rect| rect.to_rect()),
        SvgCrop::Square => {
            let bounds = tree.root().abs_stroke_bounding_box().to_non_zero_rect()?;
            let side = bounds.width().max(bounds.height());
            let (cx, cy) = (bounds.x() + bounds.width() / 2.0, bounds.y() + bounds.height() / 2.0);
            tiny_skia::Rect::from_xywh(cx - side / 2.0, cy - side / 2.0, side, side)
        }
        SvgCrop::Area([x, y, width, height]) => tiny_skia::Rect::from_xywh(x, y, width, height).filter(|rect| rect.width() > 0.0 && rect.height() > 0.0),
    }
}

/// The settings `p` gives over `settings`
fn settings_param(command: &str, p: &Value, mut settings: SvgSettings) -> Result<SvgSettings> {
    match p.get("resolution") {
        None | Some(Value::Null) => {}
        Some(Value::String(text)) if text == "auto" => settings.resolution = SvgResolution::Auto,
        Some(Value::String(text)) if text == "file" => settings.resolution = SvgResolution::File,
        Some(value) => match value.as_u64().and_then(|pixels| u32::try_from(pixels).ok()).filter(|pixels| (1..=MAX_SIDE).contains(pixels)) {
            Some(pixels) => settings.resolution = SvgResolution::Pixels(pixels),
            None => return Err(bad(command, format!("`resolution` is \"auto\", \"file\" or 1 to {MAX_SIDE} pixels"))),
        },
    }

    match p.get("crop") {
        None | Some(Value::Null) => {}
        Some(Value::String(text)) if text == "page" => settings.crop = SvgCrop::Page,
        Some(Value::String(text)) if text == "bounds" => settings.crop = SvgCrop::Bounds,
        Some(Value::String(text)) if text == "square" => settings.crop = SvgCrop::Square,
        Some(Value::Array(values)) => {
            let numbers: Vec<f32> = values.iter().filter_map(Value::as_f64).map(|value| value as f32).filter(|value| value.is_finite()).collect();
            match numbers[..] {
                [x, y, width, height] if numbers.len() == values.len() && width > 0.0 && height > 0.0 => settings.crop = SvgCrop::Area([x, y, width, height]),
                _ => return Err(bad(command, "`crop` as an area is [x, y, width, height] with a width and height over 0")),
            }
        }
        Some(_) => return Err(bad(command, "`crop` is \"page\", \"bounds\", \"square\" or [x, y, width, height]")),
    }

    match p.get("element") {
        None => {}
        Some(Value::Null) => settings.element = None,
        Some(value) => {
            let index = value.get("index").and_then(Value::as_u64).and_then(|index| usize::try_from(index).ok());
            let class = match value.get("class") {
                None | Some(Value::Null) => Ok(None),
                Some(Value::String(class)) => Ok(Some(class.clone())),
                Some(_) => Err(()),
            };
            let (Some(index), Ok(class)) = (index, class) else {
                return Err(bad(command, "`element` is {index, class?}"));
            };

            settings.element = Some(SvgElement { index, class });
        }
    }

    Ok(settings)
}

impl Session {
    /// The side of an automatic SVG drawing: the project's largest texture set
    fn svg_auto_side(&self) -> u32 {
        self.doc.project.texture_sets.iter().map(|set| set.size().0.max(set.size().1)).max().unwrap_or(SIDE_WITHOUT_TEXTURE_SET).min(MAX_SIDE)
    }

    /// Import SVG file `bytes` as an image resource drawn with `settings`, in one undo step; returns its name and what the drawing left out
    pub fn import_svg_bytes(&mut self, file_name: &str, bytes: Vec<u8>, settings: SvgSettings) -> Result<(String, Vec<String>)> {
        let budget = crate::materialx_cmds::file_work_budget();
        let drawn = draw(&bytes, &settings, self.svg_auto_side(), budget).map_err(|error| EngineError::Other(format!("{file_name}: {error}")))?;
        let name = self.edit("Import SVG", |session| {
            let name = session.add_image_resource_bytes(file_name, drawn.png)?;
            session.doc.svg_sources.insert(name.clone(), Arc::new(bytes));
            session.doc.project.svg_resources.insert(name.clone(), settings);
            Ok(name)
        })?;
        self.sync_images();
        Ok((name, drawn.warnings))
    }

    /// Draw SVG resource `name` again with `settings`, in one undo step; returns what the drawing left out, and the drawing before stays when this one fails
    pub fn set_svg_settings(&mut self, name: &str, settings: SvgSettings) -> Result<Vec<String>> {
        let source = self.doc.svg_sources.get(name).cloned().ok_or_else(|| EngineError::Other(format!("`{name}` is not an SVG resource")))?;
        let budget = crate::materialx_cmds::file_work_budget();
        let drawn = draw(&source, &settings, self.svg_auto_side(), budget).map_err(|error| EngineError::Other(format!("{name}: {error}")))?;
        let png = Arc::new(drawn.png);
        self.edit("Set SVG drawing", |session| {
            session.doc.resources.insert(name.to_string(), png);
            session.doc.project.svg_resources.insert(name.to_string(), settings);
            Ok(())
        })?;

        // The new drawing replaces the decoded pixels of the one before
        self.images.remove(name);
        self.sync_images();
        Ok(drawn.warnings)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn import(s: &mut Session, p: &Value) -> Result<Value> {
    let command = "resource.svg";
    let path = strp(p, "path").ok_or_else(|| bad(command, "`path` is required"))?;
    let settings = settings_param(command, p, SvgSettings::default())?;
    let max_bytes = craft_svg::tree::Limits::default().bytes as u64;
    let bytes = crate::resource_cmds::read_image_file(command, path, max_bytes)?;
    let file_name = match strp(p, "name") {
        Some(name) => format!("{}.svg", name.trim_end_matches(".svg")),
        None => std::path::Path::new(path).file_name().and_then(|name| name.to_str()).unwrap_or("drawing.svg").to_string(),
    };
    let (name, warnings) = s.import_svg_bytes(&file_name, bytes, settings).map_err(|error| bad(command, error.to_string()))?;
    let (width, height) = s.images.get(&name).map(|image| (image.width, image.height)).unwrap_or_default();
    Ok(json!({ "name": name, "width": width, "height": height, "warnings": warnings }))
}

#[cfg(target_arch = "wasm32")]
fn import(_: &mut Session, _: &Value) -> Result<Value> {
    Err(bad("resource.svg", "file paths are not available in the browser; drop the SVG file on the window"))
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    let command = "resource.svg.set";
    let name = strp(p, "name").ok_or_else(|| bad(command, "`name` is required"))?.to_string();
    let current = s.doc.project.svg_resources.get(&name).cloned().ok_or_else(|| bad(command, format!("`{name}` is not an SVG resource")))?;
    let settings = settings_param(command, p, current)?;
    let warnings = s.set_svg_settings(&name, settings).map_err(|error| bad(command, error.to_string()))?;
    let (width, height) = s.images.get(&name).map(|image| (image.width, image.height)).unwrap_or_default();
    Ok(json!({ "name": name, "width": width, "height": height, "warnings": warnings }))
}

fn parts(s: &mut Session, p: &Value) -> Result<Value> {
    let command = "resource.svg.parts";
    let name = strp(p, "name").ok_or_else(|| bad(command, "`name` is required"))?;
    let source = s.doc.svg_sources.get(name).ok_or_else(|| bad(command, format!("`{name}` is not an SVG resource")))?;
    let limits = limits();
    let text = craft_svg::tree::text(source, &limits).map_err(|error| bad(command, error.to_string()))?;
    let checked = craft_svg::tree::preflight(&text, &limits).map_err(|error| bad(command, error.to_string()))?;
    let parts: Vec<Value> =
        checked.top_level_parts().iter().enumerate().map(|(index, part)| json!({ "index": index, "class": part.class, "shared": part.shared })).collect();
    Ok(json!({ "parts": parts }))
}
