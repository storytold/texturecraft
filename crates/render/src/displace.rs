//! Displacement for the path tracers: the mesh's dense copy (the one the viewport displaces in its
//! vertex shader) moved along its normals by the height channel, as the viewport moves it, so
//! Rendering mode shows the same silhouettes and the displaced surface casts its own shadows.

use std::sync::Arc;

use texturecraft_compose::displacement::{self, HeightSet};
use texturecraft_core::project::DisplaySettings;
use texturecraft_geom::{Bvh, Mesh};

use crate::trace::TraceSet;

/// The geometry the path tracers trace for `display`: displaced when the display displaces and a
/// set has height to displace by, else `mesh` and `bvh` as they are.
pub fn trace_geometry(mesh: &Arc<Mesh>, bvh: &Arc<Bvh>, sets: &[TraceSet], display: &DisplaySettings) -> (Arc<Mesh>, Arc<Bvh>) {
    match display.displacement.then(|| displaced(mesh, sets)).flatten() {
        Some(m) => {
            let bvh = Arc::new(Bvh::new(&m));
            (Arc::new(m), bvh)
        }
        None => (mesh.clone(), bvh.clone()),
    }
}

/// The viewport's displaced geometry for the path tracers.
pub fn displaced(mesh: &Mesh, sets: &[TraceSet]) -> Option<Mesh> {
    let heights: Vec<_> =
        sets.iter().map(|set| HeightSet { material: set.material, composite: &set.composite, height_strength: set.height_strength }).collect();
    displacement::displaced(mesh, &heights)
}

#[cfg(test)]
mod tests {
    use super::*;
    use texturecraft_compose::Composite;
    use texturecraft_core::Channel;
    use texturecraft_geom::primitives;

    #[test]
    fn trace_geometry_follows_the_display_displacement_toggle() {
        let mesh = Arc::new(primitives::plane(2.0, 1));
        let bvh = Arc::new(Bvh::new(&mesh));
        let set = TraceSet {
            material: 0,
            composite: Composite::new(&[Channel::Height], 64),
            height_strength: 2.0,
            height_y_factor: 1.0,
            height_in_normal: true,
            height_to_normal: texturecraft_core::HeightToNormalMethod::Smooth,
        };
        let off = DisplaySettings::default();
        assert!(Arc::ptr_eq(&trace_geometry(&mesh, &bvh, std::slice::from_ref(&set), &off).0, &mesh));
        let on = DisplaySettings { displacement: true, ..DisplaySettings::default() };
        assert!(!Arc::ptr_eq(&trace_geometry(&mesh, &bvh, &[set], &on).0, &mesh));
    }
}
