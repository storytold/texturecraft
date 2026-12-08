/// Which material images a read copies out of the parsed file. glTF is the only format whose
/// reader copies them per material slot (the base color and each PBR map); the other formats
/// move their base color textures out of the parsed file, so there is nothing extra to skip.
/// Each caller asks only for what it keeps, so no copy is made just to be discarded.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MaterialImages {
    /// The base color and the PBR maps (mesh import, which applies them as a fill layer)
    Extract,
    /// The base color only ([`super::import_high_poly_bytes`], which bakes the color map)
    BaseColor,
    /// None ([`super::import_mesh_geometry`]: project open and mesh replace keep only the mesh)
    Skip,
}
