use super::Origin;
use crate::pbr_cmds::FileList;
use crate::regular_file::read_regular;

pub(in crate::pbr_cmds) struct Found {
    pub(super) source: Origin,
    pub(in crate::pbr_cmds) files: FileList,
    /// A name for the material (folder, archive or shared file-name prefix).
    pub(in crate::pbr_cmds) name: Option<String>,
    /// Bytes the source keeps in memory for the whole import (a read archive), out of its budget
    pub(in crate::pbr_cmds) held_bytes: u64,
}

impl Found {
    /// The file on disk `name` is read from (None for an archive entry or a name not in the list)
    pub(in crate::pbr_cmds) fn disk_path(&self, name: &str) -> Option<String> {
        let path = match &self.source {
            Origin::Folder { root } => root.join(name),
            Origin::Files(paths) => paths.iter().find(|p| p.file_name().is_some_and(|n| n.to_string_lossy() == name))?.clone(),
            Origin::Zip(_) => return None,
        };
        path.to_str().map(str::to_string)
    }

    /// Reads one file of the list within the import's memory budget. Archive entries are read
    /// through that limit too, since their declared size can lie.
    pub(in crate::pbr_cmds) fn load(&self, name: &str, max_bytes: u64) -> std::result::Result<Vec<u8>, String> {
        match &self.source {
            Origin::Folder { root } => read_regular(&root.join(name), max_bytes),
            Origin::Files(paths) => {
                let path = paths.iter().find(|p| p.file_name().is_some_and(|n| n.to_string_lossy() == name)).ok_or("no such file")?;
                read_regular(path, max_bytes)
            }
            Origin::Zip(zip) => zip.borrow_mut().read(name, max_bytes).map_err(|e| e.to_string()),
        }
    }
}
