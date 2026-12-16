/// Static mesh exchange encodings with Craft writers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExchangeFormat {
    Fbx,
    Collada,
    Ply,
    Gltf,
}

impl ExchangeFormat {
    pub fn from_ext(extension: &str) -> Option<Self> {
        match extension {
            "fbx" => Some(Self::Fbx),
            "dae" => Some(Self::Collada),
            "ply" => Some(Self::Ply),
            "gltf" => Some(Self::Gltf),
            _ => None,
        }
    }
}
