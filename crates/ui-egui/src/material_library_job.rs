use std::path::PathBuf;
use std::sync::Arc;

use craft::host::PickRequest;
use craft::host::queue::{Cancel, Priority};
use texturecraft_engine::log::LIBRARY_SOURCE;
use texturecraft_engine::material_library::{self, DEFAULT_MAX_SIZE_PX, Outcome};

use crate::TextureCraftApp;
use crate::file_dialogs::Bound;
use crate::i18n::{tr, trf};
use crate::jobs::{self, Taken};
use crate::material_library_progress::MaterialLibraryProgress;

/// The one key of the app's `material_library_jobs`: one texture library is read at a time
const KEY: () = ();

/// A texture library turning into smart materials on a worker thread: a large one takes minutes
pub struct MaterialLibraryJob {
    /// The library folder's name
    pub library: String,
    progress: Arc<MaterialLibraryProgress>,
}

/// What a library gave
#[derive(Default)]
pub(crate) struct MaterialLibraryReport {
    made: usize,
    /// Materials whose file was in the user's library already
    kept: usize,
    /// Texture sets without a material, and why
    problems: Vec<String>,
}

impl MaterialLibraryJob {
    /// The done part, None while the library is searched
    pub(crate) fn fraction(&self) -> Option<f32> {
        self.progress.fraction()
    }

    /// Stops after the material being written; those made so far stay
    pub(crate) fn stop(&self) {
        self.progress.stop();
    }
}

/// Reads the library at `folder` and writes its materials to `out`, until `cancel` or the user stops it
fn work(folder: &std::path::Path, out: &std::path::Path, progress: &MaterialLibraryProgress, cancel: &Cancel) -> Result<MaterialLibraryReport, String> {
    let scan = material_library::scan(folder, DEFAULT_MAX_SIZE_PX)?;
    progress.start(scan.materials.len());

    let problem = |name: &str, reason: &str| format!("{name}: {reason}");
    let mut report = MaterialLibraryReport { problems: scan.skipped.iter().map(|(name, reason)| problem(name, reason)).collect(), ..Default::default() };
    for material in &scan.materials {
        if cancel.is_cancelled() || progress.is_stopped() {
            break;
        }
        match material_library::make(material, out, false) {
            Outcome::Made(_) => report.made += 1,
            Outcome::Kept(_) => report.kept += 1,
            Outcome::Failed(reason) => report.problems.push(problem(&material.name, &reason)),
        }
        progress.advance();
    }
    Ok(report)
}

/// Asks for a texture library, then makes its smart materials: the folder is the only choice
pub(crate) fn pick(app: &mut TextureCraftApp) {
    app.ask_file(PickRequest::folder("texture-library"), Bound::App, |app, paths| {
        if let Some(folder) = paths.into_iter().next() {
            app.make_smart_materials(folder);
        }
    });
}

impl TextureCraftApp {
    /// Makes a smart material in the user's library from every texture set in `folder`, on a worker thread
    pub fn make_smart_materials(&mut self, folder: PathBuf) {
        if self.material_library_job.is_some() {
            self.toast(tr("Smart materials are being made already"), true);
            return;
        }

        let library = folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned());
        let progress = Arc::<MaterialLibraryProgress>::default();
        self.material_library_job = Some(MaterialLibraryJob { library, progress: progress.clone() });

        let out = crate::library_dir();
        self.material_library_jobs.submit(KEY, Priority::VISIBLE, move |cancel| work(&folder, &out, &progress, cancel));
    }

    /// Shows the new materials and says what became of the library, once its job ends
    pub(crate) fn poll_material_library_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.material_library_job else { return };
        let report = match jobs::take(&self.material_library_jobs, &KEY) {
            Taken::Running => {
                // The worker counts without waking the window
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
                return;
            }
            Taken::Done(report) => report,
            Taken::Lost => Err(tr("The worker stopped").to_owned()),
        };
        let (library, stopped) = (job.library.clone(), job.progress.is_stopped());
        self.material_library_job = None;
        self.library = None;

        let report = match report {
            Ok(report) => report,
            Err(error) => {
                self.toast(trf("Couldn't make smart materials from {name}: {error}", &[("name", &library), ("error", &error)]), true);
                return;
            }
        };
        let MaterialLibraryReport { made, kept, problems } = report;
        self.session.log.warnings(LIBRARY_SOURCE, problems.iter().map(|problem| format!("No smart material for {problem}")));

        if made + kept + problems.len() == 0 && !stopped {
            self.toast(trf("No PBR textures were found in {name}", &[("name", &library)]), true);
            return;
        }
        let mut text = vec![trf("Smart materials made from {name}: {count}", &[("name", &library), ("count", &made)])];
        if kept > 0 {
            text.push(trf("Already in the library: {count}", &[("count", &kept)]));
        }
        if !problems.is_empty() {
            text.push(trf("Not made: {count} (see the Log)", &[("count", &problems.len())]));
        }
        self.toast(text.join("\n"), made + kept == 0);
    }
}
