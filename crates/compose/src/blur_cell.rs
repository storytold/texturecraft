//! One occupied cell of the 3D blur spatial grid

/// Compact 32-byte area-weighted sums accumulated for all covered texels hashing to one 3D grid cell
#[derive(Clone, Copy)]
pub(crate) struct BlurCell {
    /// Area-weighted sum of origin-relative positions during splat, then the cell centroid after finalisation
    pub(crate) pos: [f32; 3],
    /// Sum of covered texel area weights in this cell
    pub(crate) area_sum: f32,
    /// Area-weighted sum of premultiplied texel values (1 component for masks, 4 for content)
    pub(crate) val_sum: [f32; 4],
}

impl BlurCell {
    pub(crate) const EMPTY: BlurCell = BlurCell { pos: [0.0; 3], area_sum: 0.0, val_sum: [0.0; 4] };

    /// Turn the accumulated position sum into the cell's area-weighted centroid
    pub(crate) fn finalize_centroid(&mut self) {
        if self.area_sum > 0.0 {
            let inv = 1.0 / self.area_sum;
            self.pos[0] *= inv;
            self.pos[1] *= inv;
            self.pos[2] *= inv;
        }
    }
}
