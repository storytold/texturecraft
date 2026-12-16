use std::collections::HashMap;
use std::path::Path;

use texturecraft_core::{fingerprint, fingerprint_words};
use texturecraft_formats::{ExportOptions, PlannedFile};

/// One command whose maps the USD writer will reference
pub(super) struct UsdAssetExport {
    pub sets: Vec<usize>,
    pub options: ExportOptions,
    pub reserved: HashMap<String, Option<usize>>,
    pub expected_plan: Option<String>,
}

/// Include earlier reservations because they decide which maps the command actually publishes
pub(super) fn tile_plan(dir: &Path, options: &ExportOptions, reserved: &HashMap<String, Option<usize>>) -> Option<u64> {
    if !options.preset.maps.iter().any(|map| map.file.contains("$uvTileName")) {
        return None;
    }

    let mut names: Vec<_> = reserved.keys().collect();
    names.sort_unstable();
    let folder = fingerprint(dir.as_os_str().as_encoded_bytes());
    Some(fingerprint_words([folder].into_iter().chain(names.into_iter().map(|name| fingerprint(name.as_bytes())))))
}

/// Fold in the paths before reservation, including the tile and map that own each path
pub(super) fn record_outputs(plan: &mut Option<u64>, set: usize, files: &[PlannedFile]) {
    let Some(state) = plan else { return };
    let entries = files.iter().flat_map(|file| {
        [
            file.map as u64,
            u64::from(file.tile.unwrap_or_default()),
            fingerprint(file.name.as_bytes()),
            file.udim_name.as_ref().map_or(0, |name| fingerprint(name.as_bytes())),
        ]
    });

    *state = fingerprint_words([*state, set as u64].into_iter().chain(entries));
}
