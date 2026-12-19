//! A Move on model hold under way, kept in the app's state while its pad is held

use egui::ViewportId;

use crate::move_on_model::MoveOnModel;

/// The Move on model pad held down: the fill it moves, and whether an edit of the hold has changed the project yet
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveHold {
    /// The fill whose projection the hold moves
    pub target: MoveOnModel,
    /// The native viewport whose pad began the hold
    pub(crate) viewport: ViewportId,
    /// The exact pad widget whose pointer press began the hold
    pub(crate) pad: egui::Id,
    /// Whether that pad was rendered during its owner's current viewport pass
    pub(crate) pad_seen_in_pass: bool,
    /// Whether an edit of the hold changed the project, opening its one undo step that later edits join (the edits' `merge` flag is this); a hold whose first edits change nothing opens it with the first that does
    pub(crate) opened: bool,
}

impl MoveHold {
    /// A hold of `target` that has edited nothing yet
    pub(crate) fn new(target: MoveOnModel, viewport: ViewportId, pad: egui::Id) -> MoveHold {
        MoveHold { target, viewport, pad, pad_seen_in_pass: false, opened: false }
    }
}
