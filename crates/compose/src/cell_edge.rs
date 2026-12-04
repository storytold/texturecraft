//! An edge between two cells, each around a point scattered about a lattice

use texturecraft_texel::noise;

/// Salt of each edge's random darkness
const EDGE_SALT: i32 = 3;

/// Mixes each coordinate of the two cells into one hash input, wider than any lattice a look draws per repeat
const EDGE_PAIR_STRIDE: i32 = 0x01F3;

/// An edge between two cells
pub(crate) struct CellEdge {
    /// From the point being drawn, in cells
    pub(crate) distance: f32,
    /// The two cells it parts, brought into the period
    pub(crate) cells: [(i32, i32); 2],
}

impl CellEdge {
    /// A random value 0..1 of the edge, the same from either cell
    pub(crate) fn random(&self, seed: u32) -> f32 {
        let [first, second] = self.cells;
        let (low, high) = if first <= second { (first, second) } else { (second, first) };
        noise::cell_hash(low.0.wrapping_mul(EDGE_PAIR_STRIDE).wrapping_add(high.0), low.1.wrapping_mul(EDGE_PAIR_STRIDE).wrapping_add(high.1), EDGE_SALT, seed)
    }
}
