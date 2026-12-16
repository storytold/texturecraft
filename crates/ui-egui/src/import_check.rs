//! Import resources: each new file is looked at once (its header only) so a file that is not a
//! picture is marked in its row, with the reason, and left out of the import

use crate::i18n::{tr, trf};
use crate::state::{ImportResources, ImportRow};
use crate::theme::Tokens;

/// Files looked at per frame, so adding a large folder keeps the window responsive
const CHECKS_PER_FRAME: usize = 16;

/// Look at the rows not looked at yet (rows `is_not_picture` picks, such as materials, SVG and font files, are read when imported); asks for another frame while some are left
pub(crate) fn check_new_rows(window: &mut ImportResources, ctx: &egui::Context, is_not_picture: impl Fn(&ImportRow) -> bool) {
    let mut unchecked = window.rows.iter_mut().filter(|row| !row.checked);
    for row in unchecked.by_ref().take(CHECKS_PER_FRAME) {
        row.checked = true;
        row.problem = if is_not_picture(row) { None } else { problem_of(&row.path) };
    }

    if unchecked.next().is_some() {
        ctx.request_repaint();
    }
}

/// Why the file at `path` can't be imported, or None when its header reads as a picture; a file that can't be opened (not there yet, locked) is not marked: Import tries it and keeps its row
fn problem_of(path: &std::path::Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;

    texturecraft_engine::formats::image_file_dimensions(file).err().map(|_| tr("This is not a picture this app can read, or the file is damaged").to_owned())
}

/// The row's file name; a file that can't be imported gets a warning sign and a dim name
pub(crate) fn row_label(row: &ImportRow, name: String, tokens: &Tokens, style: &egui::Style) -> egui::WidgetText {
    if row.problem.is_none() {
        return name.into();
    }

    let font = egui::TextStyle::Button.resolve(style);
    let mut job = egui::text::LayoutJob::default();
    job.append(&format!("{} ", egui_phosphor::regular::WARNING), 0.0, egui::TextFormat::simple(font.clone(), tokens.warning));
    job.append(&name, 0.0, egui::TextFormat::simple(font, tokens.text_dim));
    job.into()
}

/// The row's hover text: the reason a file can't be imported, then where it is
pub(crate) fn row_hover(row: &ImportRow) -> String {
    match &row.problem {
        Some(problem) => format!("{problem}\n{}", row.path.display()),
        None => row.path.display().to_string(),
    }
}

/// List each row that can't be imported in the log; the caller leaves those rows out of the import
pub(crate) fn log_skipped(log: &mut texturecraft_engine::log::SessionLog, rows: &[ImportRow], file_name: impl Fn(&ImportRow) -> String) {
    for row in rows {
        if let Some(reason) = &row.problem {
            log.warn("Import", trf("Skipped {file}: {reason}", &[("file", &file_name(row)), ("reason", reason)]));
        }
    }
}
