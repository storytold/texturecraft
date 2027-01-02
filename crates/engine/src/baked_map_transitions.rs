//! Changes in generated baked-map resource identities between two document snapshots

use std::collections::{BTreeMap, HashSet};

use crate::tiled_replacement::TiledReplacement;

/// How baked-map resource identities changed between two document snapshots:
/// - `renames`: a surviving baked map moved to a new generated name, or a single-file slot moved to its imported resource
/// - `tiled_replacements`: a UV-tiled baked map was replaced by per-tile imported resources (`UDIM -> resource name`)
/// - `removed`: generated baked-map names whose slot was removed, plus deleted imported resources whose names a surviving baked map took over
#[derive(Default)]
pub(crate) struct BakedMapTransitions {
    pub renames: BTreeMap<String, String>,
    pub tiled_replacements: BTreeMap<String, TiledReplacement>,
    pub removed: HashSet<String>,
}
