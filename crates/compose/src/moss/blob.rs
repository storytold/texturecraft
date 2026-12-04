/// One blob as [`super::blobs`] hands it to its profile
pub(super) struct Blob {
    /// The distance from the blob's middle over its radius, nudged by the ragged edge
    pub(super) reach: f32,
    /// The blob's own tone, 0..1
    pub(super) tone: f32,
    /// The blob's radius, in cells
    pub(super) radius: f32,
    /// How far the blob's middle lies below the point (cells): positive when the point is above it
    pub(super) above: f32,
}
