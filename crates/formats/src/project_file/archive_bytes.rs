use std::borrow::Borrow;
use std::sync::Arc;

/// Mesh bytes owned by a project file or shared with the document.
pub trait ArchiveBytes: Borrow<Vec<u8>> {
    /// The shared allocation backing the borrowed bytes, when available.
    fn shared(&self) -> Option<&Arc<Vec<u8>>> {
        None
    }
}

impl ArchiveBytes for Vec<u8> {}

impl ArchiveBytes for Arc<Vec<u8>> {
    fn shared(&self) -> Option<&Arc<Vec<u8>>> {
        Some(self)
    }
}
