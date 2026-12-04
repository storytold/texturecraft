use texturecraft_geom::glam::Vec2;

use super::CREASE_JITTER;
use crate::pattern_look::{lattice_cell, wrapped_feature, wrapped_run};

/// What a crease network shows at a point: the gap between the distances to its two nearest points (0 on a crease), and the nearest point's own random tone
pub(super) struct NearestTwo {
    pub(super) gap: f32,
    pub(super) tone: f32,
}

impl NearestTwo {
    /// The nearest two points of a jittered lattice at `point` (in cells), meeting itself every `period` cells when given
    pub(super) fn at(point: Vec2, period: Option<u32>, seed: u32) -> NearestTwo {
        let ((ix, fx), (iy, fy)) = (lattice_cell(point.x), lattice_cell(point.y));
        let (columns, rows) = (wrapped_run::<3>(ix.wrapping_sub(1), period), wrapped_run::<3>(iy.wrapping_sub(1), period));

        let (mut first, mut second, mut tone) = (f32::MAX, f32::MAX, 0.0);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let [a, b, random] = wrapped_feature([columns[(dx + 1) as usize], rows[(dy + 1) as usize]], seed, 0);
                let offset_x = dx as f32 + 0.5 + (a - 0.5) * CREASE_JITTER - fx;
                let offset_y = dy as f32 + 0.5 + (b - 0.5) * CREASE_JITTER - fy;
                let squared = offset_x * offset_x + offset_y * offset_y;
                if squared < first {
                    second = first;
                    first = squared;
                    tone = random;
                } else {
                    second = second.min(squared);
                }
            }
        }

        NearestTwo { gap: second.max(0.0).sqrt() - first.max(0.0).sqrt(), tone }
    }
}
