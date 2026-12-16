//! Sampled path curves retained only while the viewport uses them.

use std::collections::HashMap;
use std::sync::Arc;

use egui::cache::CacheTrait;
use texturecraft_engine::{PathState, Session};
use texturecraft_engine::core::{LayerId, PathShape};
use texturecraft_engine::geom::OrbitCamera;
use texturecraft_engine::geom::glam::{Vec2, Vec3};

pub(crate) type SurfaceCurve = Arc<Vec<Vec<Option<Vec3>>>>;

struct LiveCurve {
    view: (u64, u64, u64, OrbitCamera, Vec2),
    path: PathState,
    surface: SurfaceCurve,
    used: bool,
}

#[derive(Default)]
pub(crate) struct PathSurfaceCache {
    // Mesh, effect and path index identify entries; the flag records use during this pass
    curves: HashMap<(u64, LayerId, usize), (PathShape, SurfaceCurve, bool)>,
    live: Option<LiveCurve>,
}

impl PathSurfaceCache {
    /// Reuse an unchanged curve and retain it for this pass; UV or missing paths have no surface curve
    pub(crate) fn get(&mut self, session: &Session, effect: LayerId, index: usize) -> Option<SurfaceCurve> {
        let shape = session.paths(effect)?.get(index)?;
        let key = (session.mesh_id, effect, index);
        if let Some((cached_shape, surface, used)) = self.curves.get_mut(&key)
            && cached_shape == shape
        {
            *used = true;
            return Some(Arc::clone(surface));
        }

        let surface = Arc::new(session.stored_path_surface(effect, index)?);
        self.curves.insert(key, (shape.clone(), Arc::clone(&surface), true));
        Some(surface)
    }

    /// The same active samples serve hit tests, the painted overlay and the length readout.
    pub(crate) fn active(&mut self, session: &Session) -> SurfaceCurve {
        let path = &session.tool.path;
        if let Some((effect, index)) = path.editing
            && let Some(surface) = self.get(session, effect, index)
        {
            return surface;
        }

        let view = (session.project_id, session.mesh_id, session.revision, session.camera, session.viewport);
        if let Some(cached) = &mut self.live
            && cached.view == view
            && cached.path.hidden == path.hidden
            && cached.path.same_curve(path)
        {
            cached.used = true;
            return Arc::clone(&cached.surface);
        }

        let surface = Arc::new(session.live_path_surface(path, session.camera, session.viewport));
        self.live = Some(LiveCurve { view, path: path.clone(), surface: Arc::clone(&surface), used: true });
        surface
    }
}

impl CacheTrait for PathSurfaceCache {
    fn update(&mut self) {
        // egui calls this even when paths stop drawing, so hidden or deleted paths release their buffers
        self.curves.retain(|_, (_, _, used)| std::mem::take(used));
        if self.live.as_mut().is_some_and(|entry| !std::mem::take(&mut entry.used)) {
            self.live = None;
        }
    }

    fn len(&self) -> usize {
        self.curves.len() + usize::from(self.live.is_some())
    }
}
