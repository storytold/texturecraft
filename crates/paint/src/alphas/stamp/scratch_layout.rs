//! Where a scratch look's scratches come from

use super::super::AlphaOption;

/// Where a look's scratches come from: hashed per lattice cell, or a list laid out once
#[derive(Clone, Copy)]
pub(super) enum ScratchLayout {
    Cells {
        /// Lattice cell size across the scratch axis at Density 1, in stamp units
        across: f32,
        /// Lattice cell size along the scratch axis at Density 1, in stamp units
        along: f32,
        /// Scratches hashed into each cell
        per_cell: u32,
        /// Half sizes across and along of the central ellipse the scratches pack into
        ellipse: [f32; 2],
        /// Share of scratches kept just outside the ellipse, thinning to none further out
        kept_outside: f32,
        /// A rubbed patch: a brighter middle eaten by ragged holes, scratches never broken along their length
        rubbed: bool,
        /// How much fainter scratches are at the ellipse's rim than at its centre
        centre_glow: f32,
    },
    List {
        /// The control that sets how many scratches there are
        count: AlphaOption,
        /// Lines spread evenly across the stamp in a row, instead of fanned so they cross
        row: bool,
        /// How sharply a scratch narrows to its ends: higher is pointier
        end_exponent: f32,
        /// Full range the scratch axis leans off vertical, in radians
        tilt: f32,
    },
}
