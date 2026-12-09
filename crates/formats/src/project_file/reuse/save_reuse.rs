use super::entry_identity::EntryIdentity;
use super::source_file::SourceFile;

/// Entry names, identities and copy flags, plus handles to archives used by this save.
#[derive(Default)]
pub(in crate::project_file) struct SaveReuse {
    pub(super) entries: Vec<(String, EntryIdentity, bool)>,
    pub(super) sources: Vec<SourceFile>,
}
