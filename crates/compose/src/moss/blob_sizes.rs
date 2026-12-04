/// The sizes of a layer of blobs, in cells, and how their size is spread between the two
#[derive(Clone, Copy)]
pub(super) struct BlobSizes {
    pub(super) smallest: f32,
    pub(super) largest: f32,
    /// The power on a cell's random size: above 1, most blobs stay small
    pub(super) skew: f32,
}
