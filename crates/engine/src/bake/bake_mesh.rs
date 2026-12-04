use std::sync::Arc;
use texturecraft_geom::{BaseColor, Mesh};

/// A mesh file the baker reads (high poly or cage): its name, original bytes (saved in the
/// project), parsed mesh and its materials' base colors (high polys).
#[derive(Clone, Debug)]
pub struct BakeMesh {
    pub name: String,
    /// The folder the file was read from, when it was picked from disk this session (projects don't keep it)
    pub folder: Option<String>,
    pub bytes: Arc<Vec<u8>>,
    pub mesh: Arc<Mesh>,
    /// Each material's base color as bakes read it: the file's, or the texture picked for it in the project
    pub base_color: Vec<Option<Arc<BaseColor>>>,
    /// Each material's base color as the file gives it
    pub file_base_color: Vec<Option<Arc<BaseColor>>>,
    /// What bakes from this file record: [`texturecraft_core::fingerprint`] of `bytes`, with the textures picked for it
    pub fingerprint: u64,
    /// [`texturecraft_core::fingerprint`] of `bytes` alone
    pub file_fingerprint: u64,
}
