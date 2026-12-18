//! A new Path tool path previewed in the document before it is applied

use serde_json::Value;

use crate::Document;

/// A new path previewed in the document before it is applied
#[derive(Clone)]
pub(crate) struct PathDraft {
    /// The document before the preview
    pub(crate) base: Document,
    /// What painting the preview last reported (the commit's report when nothing changed since)
    pub(crate) painted: Value,
}

/// A group deletion cancels a live edit temporarily so its painted preview can be restored by undo.
#[derive(Clone)]
pub(crate) struct DeletedPathDraft {
    pub(crate) path: crate::path_tool::PathState,
    pub(crate) painted_document: Document,
    pub(crate) draft: PathDraft,
}
