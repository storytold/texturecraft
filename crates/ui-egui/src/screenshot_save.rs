//! The toolbar's screenshot button: saves or downloads a PNG of the shown view, named after the project

use texturecraft_engine::formats::export::sanitize_file_stem;

use crate::TextureCraftApp;
use crate::i18n::{tr, trf};
use crate::state::ViewLayout;

/// The keymap and menu id of the screenshot action
pub const ACTION: &str = "ui.viewport.screenshotSave";

/// The view the button captures: the 3D view unless only the 2D view is shown
fn captured_view(layout: ViewLayout) -> u64 {
    if layout == ViewLayout::Only2D { crate::viewport::VIEW_2D } else { crate::viewport::VIEW_3D }
}

/// The file name offered for a screenshot of `project`
fn file_name(project: &str) -> String {
    format!("{} screenshot.png", sanitize_file_stem(project))
}

/// Captures the shown view now and asks where to save it; Cancel writes nothing
#[cfg(not(target_arch = "wasm32"))]
pub fn save(app: &mut TextureCraftApp) {
    use crate::file_dialogs::{Bound, FileDialog};

    let Some((_, _, png)) = crate::control::screenshot(app, captured_view(app.ui.layout)) else {
        app.toast(tr("Couldn't take the screenshot: the view has no picture yet"), true);
        return;
    };

    let name = file_name(&app.session.doc.project.name);
    app.ask_file(FileDialog::save().filter(tr("PNG image"), &["png"]).file_name(name), Bound::App, move |app, paths| {
        let Some(path) = paths.first() else { return };
        match std::fs::write(path, &png) {
            Ok(()) => app.toast(trf("Saved {path}", &[("path", &path.display())]), false),
            Err(error) => app.toast(trf("Couldn't save the screenshot: {error}", &[("error", &error)]), true),
        }
    });
}

/// Where a browser capture leaves the reason it could not be downloaded, for [`show_download_error`]
#[cfg(target_arch = "wasm32")]
fn download_error_id() -> egui::Id {
    egui::Id::unique("screenshot_download_error")
}

/// Downloads the shown view's part of the next frame's window capture (the browser cannot read the view back)
#[cfg(target_arch = "wasm32")]
pub fn download(app: &mut TextureCraftApp, ctx: &egui::Context) {
    let view = if captured_view(app.ui.layout) == crate::viewport::VIEW_2D { crate::viewport::view_2d_id() } else { crate::viewport::view_3d_id() };
    let Some(rect) = ctx.read_response(view).map(|response| response.rect) else {
        app.toast(tr("Couldn't take the screenshot: the view has no picture yet"), true);
        return;
    };

    let name = file_name(&app.session.doc.project.name);
    let pixels_per_point = ctx.pixels_per_point();
    let wake = ctx.clone();
    let shown_name = name.clone();
    let callback = egui::ScreenshotCallback::new(move |image| {
        let png = crop_to_view(&image, rect, pixels_per_point).and_then(|(width, height, rgba)| crate::control::encode_png(width, height, rgba));
        let result = match png {
            Some((_, _, png)) => crate::web_files::download(&name, &png),
            None => Err(tr("the view is outside the window").to_owned()),
        };
        if let Err(error) = result {
            wake.data_mut(|data| data.insert_temp(download_error_id(), error));
        }
        wake.request_repaint();
    });
    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(callback));
    ctx.request_repaint();
    app.toast(trf("Downloading {name}", &[("name", &shown_name)]), false);
}

/// Tells the user when a browser capture could not be downloaded; call every frame
#[cfg(target_arch = "wasm32")]
pub fn show_download_error(app: &mut TextureCraftApp, ctx: &egui::Context) {
    if let Some(error) = ctx.data_mut(|data| data.remove_temp::<String>(download_error_id())) {
        app.toast(trf("Couldn't save the screenshot: {error}", &[("error", &error)]), true);
    }
}

/// The RGBA pixels of window capture `image` inside `rect` (points), clipped to it; `None` when outside
#[cfg(any(target_arch = "wasm32", test))]
fn crop_to_view(image: &egui::ColorImage, rect: egui::Rect, pixels_per_point: f32) -> Option<(u32, u32, Vec<u8>)> {
    let [image_width, image_height] = image.size;
    let to_pixel = |points: f32, limit: usize| ((points * pixels_per_point).round().max(0.0) as usize).min(limit);
    let (left, right) = (to_pixel(rect.left(), image_width), to_pixel(rect.right(), image_width));
    let (top, bottom) = (to_pixel(rect.top(), image_height), to_pixel(rect.bottom(), image_height));
    if left >= right || top >= bottom {
        return None;
    }

    let rows = image.pixels.chunks_exact(image_width).skip(top).take(bottom - top);
    let rgba = rows.flat_map(|row| &row[left..right]).flat_map(|pixel| pixel.to_array()).collect();
    Some(((right - left) as u32, (bottom - top) as u32, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crop_is_the_view_at_the_display_scale_and_stays_inside_the_window() {
        let mut image = egui::ColorImage::filled([8, 6], egui::Color32::BLACK);
        image.pixels[2 * 8 + 4] = egui::Color32::RED;

        let rect = egui::Rect::from_min_max(egui::pos2(1.0, 1.0), egui::pos2(3.0, 2.0));
        let (width, height, rgba) = crop_to_view(&image, rect, 2.0).unwrap();
        assert_eq!((width, height), (4, 2), "points scale to pixels");
        assert_eq!(&rgba[..4], &[0, 0, 0, 255], "the crop starts at the view's corner");
        assert_eq!(&rgba[2 * 4..2 * 4 + 4], &[255, 0, 0, 255], "pixel (4, 2) lands at the crop's (2, 0)");

        let past_the_edge = egui::Rect::from_min_max(egui::pos2(3.0, 2.0), egui::pos2(10.0, 10.0));
        let (width, height, _) = crop_to_view(&image, past_the_edge, 2.0).unwrap();
        assert!(width <= 2 && height <= 2, "the crop never reads outside the window");

        let outside = egui::Rect::from_min_max(egui::pos2(5.0, 5.0), egui::pos2(9.0, 9.0));
        assert!(crop_to_view(&image, outside, 2.0).is_none());
    }
}
