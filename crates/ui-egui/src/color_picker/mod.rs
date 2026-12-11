//! The colour picker a colour bar opens: the space its values are shown in, the model its sliders edit, its memory between frames and what it hands back

mod color_model;
mod color_pick;
mod color_space;
mod picker_state;
mod swatch_edit;

pub(crate) use color_model::ColorModel;
pub(crate) use color_pick::ColorPick;
pub(crate) use color_space::ColorSpace;
pub(crate) use picker_state::PickerState;
pub(crate) use swatch_edit::SwatchEdit;

/// Where the open picker window stood and the pass that drew it
fn window_id() -> egui::Id {
    egui::Id::unique("color_picker_window")
}

/// Records the open picker window's `face` this pass, so Escape and the popup it opened from treat it as on top of them
pub(crate) fn remember_window(ctx: &egui::Context, face: egui::Rect, picker: egui::Id) {
    let pass = ctx.cumulative_pass_nr();
    let viewport = ctx.viewport_id();
    ctx.data_mut(|data| data.insert_temp(window_id(), (face, pass, viewport, picker)));
}

/// The picker window closed this pass
pub(crate) fn forget_window(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<(egui::Rect, u64, egui::ViewportId, egui::Id)>(window_id()));
}

/// The picker window drawn in this viewport this pass or the last one
pub(crate) fn open_window(ctx: &egui::Context) -> Option<egui::Rect> {
    let (face, viewport, _) = active_window(ctx)?;
    (viewport == ctx.viewport_id()).then_some(face)
}

fn active_window(ctx: &egui::Context) -> Option<(egui::Rect, egui::ViewportId, egui::Id)> {
    let (face, pass, viewport, picker) = ctx.data(|data| data.get_temp::<(egui::Rect, u64, egui::ViewportId, egui::Id)>(window_id()))?;
    (pass.saturating_add(1) >= ctx.cumulative_pass_nr_for(viewport)).then_some((face, viewport, picker))
}

fn forwarded_id(picker: egui::Id) -> egui::Id {
    picker.with("forwarded_color_paste")
}

/// A floating panel's Paste can arrive through the shared runtime instead of egui's event list.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn forward_paste(ctx: &egui::Context, text: Option<&str>) -> bool {
    let Some((_, viewport, picker)) = active_window(ctx) else {
        return false;
    };
    if let Some(rgb) = text.and_then(parse_color_text) {
        let pass = ctx.cumulative_pass_nr_for(viewport);
        ctx.data_mut(|data| data.insert_temp(forwarded_id(picker), (rgb, pass)));
        ctx.request_repaint_of(viewport);
    }
    true
}

pub(crate) fn take_forwarded_paste(ctx: &egui::Context, picker: egui::Id) -> Option<[u8; 3]> {
    let (rgb, pass) = ctx.data_mut(|data| data.remove_temp::<([u8; 3], u64)>(forwarded_id(picker)))?;
    (pass.saturating_add(1) >= ctx.cumulative_pass_nr()).then_some(rgb)
}

/// Set while the press that closed the picker is still held
fn closing_id() -> egui::Id {
    egui::Id::unique("color_picker_closing")
}

/// A press outside the picker closed it: until it is released the views take no paint or gizmo input from it
pub(crate) fn closed_by_press(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(closing_id(), true));
}

/// Whether a press in a view must leave painting and the projection gizmos alone: a picker is open (the press only closes it), or the press that closed it is still held or just released (the release would paint a dab)
pub(crate) fn blocks_view_press(ctx: &egui::Context) -> bool {
    if !ctx.input(|input| input.pointer.any_down() || input.pointer.any_released()) {
        ctx.data_mut(|data| data.remove::<bool>(closing_id()));
    }
    open_window(ctx).is_some() || ctx.data(|data| data.get_temp::<bool>(closing_id())).unwrap_or(false)
}

/// `rgb` (0..1 each) as 0..255 each, as the hex code and the copied values give it
pub(crate) fn eight_bit(rgb: [f32; 3]) -> [u8; 3] {
    rgb.map(component_byte)
}

/// One colour or coverage component (0..1, clamped) as 0..255
pub(crate) fn component_byte(component: f32) -> u8 {
    (component.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// `rgb` (0..1 each) as six hex digits, as the hex field shows it
pub(crate) fn hex(rgb: [f32; 3]) -> String {
    let [red, green, blue] = eight_bit(rgb);
    format!("{red:02X}{green:02X}{blue:02X}")
}

/// A typed hex code (`#` optional, 6 or 3 digits) as 0..1 components; None when it isn't one
pub(crate) fn parse_hex(text: &str) -> Option<[f32; 3]> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);

    // Only hex digits: a sign ("+F" parses as a number) or a second `#` makes it no code
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }

    let full: String = match digits.len() {
        3 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        6 => digits.to_owned(),
        _ => return None,
    };
    let channel = |at: usize| full.get(at..at + 2).and_then(|pair| u8::from_str_radix(pair, 16).ok()).map(|byte| f32::from(byte) / 255.0);
    Some([channel(0)?, channel(2)?, channel(4)?])
}

/// Reads hex or RGB bytes from clipboard text.
pub(crate) fn parse_color_text(text: &str) -> Option<[u8; 3]> {
    if text.len() > 64 {
        return None;
    }
    let text = text.trim();
    if let Some(rgb) = parse_hex(text) {
        return Some(eight_bit(rgb));
    }
    if text.starts_with('#') {
        return None;
    }
    let rgb = if let Some(inner) = text.strip_prefix("rgb(") { inner.strip_suffix(')')? } else { text };
    let mut parts = rgb.split([',', ' ', ';']).filter(|part| !part.is_empty());
    let mut rgb = [0; 3];
    for channel in &mut rgb {
        let part = parts.next()?.trim();
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *channel = part.parse().ok()?;
    }
    parts.next().is_none().then_some(rgb)
}

/// Returns the last valid colour pasted this frame. The open picker owns all paste events.
pub(crate) fn take_paste(ctx: &egui::Context) -> Option<[u8; 3]> {
    let mut color = None;
    ctx.input_mut(|input| {
        input.events.retain(|event| match event {
            egui::Event::Paste(text) => {
                color = parse_color_text(text).or(color);
                false
            }
            egui::Event::PasteImage(_) => false,
            _ => true,
        });
    });
    color
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_codes_read_back_what_they_show() {
        assert_eq!(hex([1.0, 0.5, 0.0]), "FF8000");
        assert_eq!(parse_hex("#ff8000"), Some([1.0, 128.0 / 255.0, 0.0]));
        assert_eq!(parse_hex("f80"), parse_hex("FF8800"));
        assert_eq!(parse_hex("12345"), None);
        assert_eq!(parse_hex("GG0000"), None);
        assert_eq!(parse_hex("€€€"), None, "multi-byte text is not a code");
        assert_eq!(parse_hex("+F8000"), None, "a sign is not a digit");
        assert_eq!(parse_hex("##f80"), None, "one `#` at most");
    }

    #[test]
    fn each_space_shows_and_reads_back_the_same_linear_colour() {
        let linear = [0.2, 0.5, 0.9];
        for space in ColorSpace::ALL {
            let back = space.linear(space.shown(linear));
            assert!(back.iter().zip(linear).all(|(a, b)| (a - b).abs() < 1e-4), "{space:?}: {back:?}");
        }
        assert!(ColorSpace::Srgb.shown(linear)[0] > linear[0], "sRGB shows dark values brighter");
        assert_eq!(ColorSpace::Linear.shown(linear), linear);
    }
}
