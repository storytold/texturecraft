//! How the shelf shows its assets: small, medium or large tiles, or a list

use craft::ui::patterns::presets::PresetView;
use serde::{Deserialize, Serialize};

/// The grid's zoom for each tile size, as rungs of `TileZoom::LADDER`: the rungs whose tile pictures come nearest 44, 60 and 82 points
/// beside the default card picture of 60 points
const SMALL_ZOOM: f64 = 0.8;
const MEDIUM_ZOOM: f64 = 1.0;
const LARGE_ZOOM: f64 = 1.25;

/// The shelf's tile size, or the list
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShelfView {
    Small,
    /// A 68 x 78 grid step, as in the reference
    #[default]
    Medium,
    Large,
    List,
}

/// The preset browser's view and zoom for `view`
pub(crate) fn state(view: ShelfView) -> (PresetView, f64) {
    match view {
        ShelfView::Small => (PresetView::Grid, SMALL_ZOOM),
        ShelfView::Medium => (PresetView::Grid, MEDIUM_ZOOM),
        ShelfView::Large => (PresetView::Grid, LARGE_ZOOM),
        ShelfView::List => (PresetView::List, MEDIUM_ZOOM),
    }
}
