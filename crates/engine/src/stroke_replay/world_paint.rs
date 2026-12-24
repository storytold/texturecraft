use std::sync::Arc;

use serde::{Deserialize, Serialize};
use texturecraft_formats::MAX_IMAGE_SIZE;
use texturecraft_paint::Stamp;

use crate::stroke_view::StrokeView;

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct WorldPaint {
    pub(crate) view: Arc<StrokeView>,
    pub(crate) dabs: Vec<Stamp>,
    pub(crate) material: usize,
}

impl WorldPaint {
    pub(super) fn valid(&self) -> bool {
        let (width, height) = self.view.size;
        let camera = &self.view.camera;
        (64..=MAX_IMAGE_SIZE).contains(&width)
            && (64..=MAX_IMAGE_SIZE).contains(&height)
            && camera.eye().is_finite()
            && camera.view_proj(width as f32 / height.max(1) as f32).is_finite()
            && !self.dabs.is_empty()
            && self.dabs.iter().all(|dab| {
                dab.source.is_none()
                    && dab.center.is_finite()
                    && dab.normal.is_finite()
                    && dab.tangent.is_finite()
                    && dab.bitangent.is_finite()
                    && dab.radius.is_finite()
                    && dab.radius >= 0.0
                    && (0.0..=1.0).contains(&dab.flow)
                    && (0.0..=1.0).contains(&dab.hardness)
                    && (0.05..=4.0).contains(&dab.depth)
                    && dab.world_extent().is_finite()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use texturecraft_geom::{
        OrbitCamera,
        glam::{Vec2, Vec3},
    };

    fn world_paint(width: f32, height: f32) -> WorldPaint {
        let view = StrokeView::with_hidden_materials(OrbitCamera::default(), Vec2::new(width * 2.0, height * 2.0), BTreeSet::new());
        let dab = Stamp {
            center: Vec3::ZERO,
            normal: Vec3::Z,
            tangent: Vec3::X,
            bitangent: Vec3::Y,
            radius: 0.1,
            flow: 1.0,
            hardness: 0.5,
            depth: 1.0,
            seed: 0,
            source: None,
        };
        WorldPaint { view: Arc::new(view), dabs: vec![dab], material: 0 }
    }

    #[test]
    fn view_size_is_bounded() {
        assert!(world_paint(64.0, 64.0).valid());
        assert!(world_paint(MAX_IMAGE_SIZE as f32, 64.0).valid());
        assert!(!world_paint(100_000.0, 100_000.0).valid());
        assert!(!world_paint(64.0, (MAX_IMAGE_SIZE + 1) as f32).valid());
    }
}
