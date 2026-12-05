use texturecraft_geom::glam::{Vec2, Vec3};

/// Where the last finished stroke ended, in the space it was painted in
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum StrokeEndPoint {
    /// A point on the mesh, after a stroke in the 3D view
    Surface(Vec3),

    /// Texture coordinates, after a stroke in the 2D view
    Texture(Vec2),
}

/// The last stroke's end, scoped to the mesh and texture set it was painted on
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StrokeEnd {
    mesh_id: u64,
    texture_set: usize,
    point: StrokeEndPoint,
}

impl StrokeEnd {
    pub(crate) fn new(mesh_id: u64, texture_set: usize, point: StrokeEndPoint) -> Self {
        Self { mesh_id, texture_set, point }
    }

    /// The end point, or `None` once the mesh or texture set is not the one it was painted on
    pub(crate) fn point_for(self, mesh_id: u64, texture_set: usize) -> Option<StrokeEndPoint> {
        (self.mesh_id == mesh_id && self.texture_set == texture_set).then_some(self.point)
    }
}
