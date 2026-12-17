//! Export evaluated masks for the explicitly selected layer occurrences.

#[cfg(not(target_arch = "wasm32"))]
use crate::commands::strp;
use crate::commands::{CommandSpec, bad, has_layer};
use crate::{Result, Session, cmd};
#[cfg(target_arch = "wasm32")]
use serde_json::Value;
#[cfg(not(target_arch = "wasm32"))]
use serde_json::{Value, json};

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "mask.exportSelected",
        "Export selected masks to folder...",
        [],
        None,
        "{dir: folder} → {files, skipped}. Writes one evaluated 16-bit grayscale PNG atlas per selected layer with an enabled mask. Existing destinations are refused during preflight",
        has_layer,
        export
    )]
}

#[cfg(not(target_arch = "wasm32"))]
fn export(s: &mut Session, p: &Value) -> Result<Value> {
    use std::path::Path;
    use texturecraft_formats::export::{ExportedFile, StagedExport, sanitize_file_stem};

    let dir = strp(p, "dir").filter(|dir| !dir.trim().is_empty()).ok_or_else(|| bad("mask.exportSelected", "`dir` is required"))?;
    let selected = s.selected_layers();
    if selected.is_empty() {
        return Err(bad("mask.exportSelected", "no layers selected"));
    }

    let mut jobs = Vec::new();
    let mut skipped = Vec::new();
    for id in selected {
        let project = &s.doc.project;
        let layer = project.layers.get(&id).ok_or_else(|| bad("mask.exportSelected", "selected layer no longer exists"))?;
        let mask = project.layers.get(&project.mask_owner(id)).and_then(|owner| owner.mask.as_ref());
        let reason = match mask {
            None => Some("missing mask"),
            Some(mask) if !mask.enabled => Some("disabled mask"),
            _ => None,
        };
        if let Some(reason) = reason {
            skipped.push(json!({"layer": id.0, "name": layer.name, "reason": reason}));
            continue;
        }

        // The occurrence ID separates duplicate names and case aliases on every filesystem
        let name = format!("{}.png", sanitize_file_stem(&format!("{}_mask_{}", id.0, layer.name)));
        jobs.push((id, name));
    }

    if jobs.is_empty() {
        return Ok(json!({"files": [], "skipped": skipped}));
    }
    let mut staged = StagedExport::new(Path::new(dir)).map_err(|error| bad("mask.exportSelected", error.to_string()))?;
    for (id, name) in &jobs {
        let bitmap = s.mask_bitmaps(*id, false)?.into_iter().next().ok_or_else(|| bad("mask.exportSelected", "no mask bitmap"))?;
        let file = ExportedFile { name: name.clone(), width: bitmap.width, height: bitmap.height, bytes: bitmap.to_png16()?, warnings: Vec::new() };
        staged.stage(&file).map_err(|error| bad("mask.exportSelected", error.to_string()))?;
    }
    // StagedExport replaces targets during publication. Check immediately before publishing;
    // a concurrent writer can still race this check.
    for (_, name) in &jobs {
        let target = Path::new(dir).join(name);
        match std::fs::symlink_metadata(&target) {
            Ok(_) => return Err(bad("mask.exportSelected", format!("destination already exists: {}", target.display()))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(bad("mask.exportSelected", format!("cannot inspect {}: {error}", target.display()))),
        }
    }
    let files = staged.publish().map_err(|error| bad("mask.exportSelected", error.to_string()))?;
    let files: Vec<_> = files.iter().map(|path| path.display().to_string()).collect();
    s.log.info("MapExporter", format!("Exported selected masks to {}", files.join(", ")));
    Ok(json!({"files": files, "skipped": skipped}))
}

#[cfg(target_arch = "wasm32")]
fn export(_: &mut Session, _: &Value) -> Result<Value> {
    Err(bad("mask.exportSelected", "writing files is not available in the browser"))
}
