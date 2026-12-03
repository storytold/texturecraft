use texturecraft_geom::glam::{Vec2, Vec3};

/// Where the last finished stroke ended, in the space it was painted in
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum StrokeEnd {
    /// A point on the mesh, after a stroke in the 3D view
    Surface(Vec3),

    /// Texture coordinates, after a stroke in the 2D view
    Texture(Vec2),
}
