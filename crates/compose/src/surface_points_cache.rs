//! LRU cache of [`SurfacePoints`] keyed by geometry and atlas layout identity

use std::sync::{Arc, Mutex};

use crate::surface_points::SurfacePoints;

/// Most layouts cached, and the byte budget they may hold (the newest is kept whatever its size)
const CACHE_ENTRIES: usize = 4;
const CACHE_BYTES: usize = 256 << 20;

/// Built [`SurfacePoints`] tables by [`crate::field_cache::field_identity`], most recently used last
pub(crate) struct SurfacePointsCache {
    entries: Mutex<Vec<(u64, Arc<SurfacePoints>)>>,
}

impl SurfacePointsCache {
    pub(crate) const fn new() -> SurfacePointsCache {
        SurfacePointsCache { entries: Mutex::new(Vec::new()) }
    }

    /// Reuse a cached table for `geometry`, running a missing parallel build outside the cache lock
    pub(crate) fn get_or_build(&self, geometry: u64, build: impl FnOnce() -> SurfacePoints) -> Arc<SurfacePoints> {
        let cached = {
            let mut entries = self.entries.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let hit = entries.iter().position(|(cached_id, _)| *cached_id == geometry).map(|index| entries.remove(index));
            hit.map(|(cached_id, table)| {
                entries.push((cached_id, table.clone()));
                table
            })
        };
        if let Some(table) = cached {
            return table;
        }

        let table = Arc::new(build());
        let mut entries = self.entries.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        entries.retain(|(cached_id, _)| *cached_id != geometry);
        entries.push((geometry, table.clone()));
        let mut bytes = 0usize;
        let keep = entries
            .iter()
            .rev()
            .take_while(|(_, built)| {
                bytes = bytes.saturating_add(built.bytes());
                bytes <= CACHE_BYTES
            })
            .count()
            .clamp(1, CACHE_ENTRIES);
        let excess = entries.len().saturating_sub(keep);
        entries.drain(..excess);
        table
    }
}
