//! Keeps eframe's saved window entry one the window can be restored to (Windows saves a minimized window as 0 × 0)
//! Restored to maximized, such a window keeps that size, so the next start opens maximized and dragging the title bar
//! shrinks it to a few pixels; the entry saved while the window had an area is kept instead, and one saved before this
//! fix is dropped at start, so that window opens at its default size

use std::collections::HashMap;
use std::path::Path;

/// eframe's key for the saved window position and size
const WINDOW_KEY: &str = "window";

/// The last saved window entry with an area, put back over one without
pub struct SavedWindow {
    kept: Option<String>,
}

impl SavedWindow {
    /// Drops an entry without an area from the settings `file` before eframe reads it and keeps the one that is left
    pub fn open(file: Option<&Path>) -> Self {
        let text = file.and_then(|file| std::fs::read_to_string(file).ok());
        let mut entries = text.and_then(|text| ron::from_str::<HashMap<String, String>>(&text).ok()).unwrap_or_default();
        let Some(saved) = entries.get(WINDOW_KEY) else {
            return Self { kept: None };
        };

        if !without_area(saved) {
            return Self { kept: Some(saved.clone()) };
        }

        entries.remove(WINDOW_KEY);
        let written = file.zip(ron::to_string(&entries).ok()).map(|(file, text)| std::fs::write(file, text));
        if let Some(Err(error)) = written {
            log::warn!("could not drop the saved window size without an area: {error}");
        }
        Self { kept: None }
    }

    /// Run after eframe wrote the window entry: one without an area goes back to the last one with an area
    pub fn keep(&mut self, storage: &mut dyn eframe::Storage) {
        let Some(saved) = storage.get_string(WINDOW_KEY) else {
            return;
        };

        if !without_area(&saved) {
            self.kept = Some(saved);
            return;
        }

        match &self.kept {
            Some(kept) => storage.set_string(WINDOW_KEY, kept.clone()),
            None => storage.remove_string(WINDOW_KEY),
        }
    }
}

/// Whether the window entry `saved` restores the window to less than a point in either direction; one it can't read is left alone
fn without_area(saved: &str) -> bool {
    let Ok(ron::Value::Map(entry)) = ron::from_str::<ron::Value>(saved) else {
        return false;
    };

    let field = |map: &ron::Map, name: &str| map.get(&ron::Value::String(name.to_owned())).cloned();
    let Some(ron::Value::Map(geometry)) = field(&entry, "normal_geometry") else {
        return false;
    };

    let Some(ron::Value::Map(size)) = field(&geometry, "inner_size_points") else {
        return false;
    };

    ["x", "y"].into_iter().any(|side| match field(&size, side) {
        Some(ron::Value::Number(number)) => {
            let points = number.into_f64();
            points.is_nan() || points < 1.0
        }
        _ => false,
    })
}

#[cfg(test)]
mod memory_storage;

#[cfg(test)]
mod tests {
    use super::memory_storage::MemoryStorage;
    use super::{SavedWindow, WINDOW_KEY};
    use eframe::Storage as _;
    use std::collections::HashMap;

    /// eframe's window entry for a window restoring to `width` × `height` points
    fn entry(width: f32, height: f32, maximized: bool) -> String {
        format!(
            "(normal_geometry:(outer_position_pixels:Some((x:-32000.0,y:-32000.0)),scale_factor:1.5,inner_size_points:(x:{width},y:{height})),fullscreen:false,maximized:{maximized})"
        )
    }

    #[test]
    fn a_window_saved_while_minimized_keeps_the_size_it_had_before() {
        let mut saved = SavedWindow::open(None);
        let mut storage = MemoryStorage::default();
        let shown = entry(1600.0, 960.0, true);
        storage.set_string(WINDOW_KEY, shown.clone());
        saved.keep(&mut storage);
        for minimized in [entry(0.0, 0.0, false), entry(0.0, 0.0, true)] {
            storage.set_string(WINDOW_KEY, minimized);
            saved.keep(&mut storage);
            assert_eq!(storage.get_string(WINDOW_KEY), Some(shown.clone()));
        }

        let resized = entry(1200.0, 700.0, false);
        storage.set_string(WINDOW_KEY, resized.clone());
        saved.keep(&mut storage);
        assert_eq!(storage.get_string(WINDOW_KEY), Some(resized));
    }

    #[test]
    fn a_window_size_without_an_area_saved_before_is_dropped_at_start() {
        let dir = std::env::temp_dir().join(format!("tc-saved-window-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("app.ron");
        let others = ("ui".to_owned(), "(prefs:())".to_owned());
        for (window, dropped) in [(entry(0.0, 0.0, true), true), (entry(1600.0, 960.0, true), false)] {
            let entries = HashMap::from([(WINDOW_KEY.to_owned(), window), others.clone()]);
            std::fs::write(&file, ron::to_string(&entries).unwrap()).unwrap();
            let mut saved = SavedWindow::open(Some(&file));
            let left: HashMap<String, String> = ron::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
            assert_eq!(left.contains_key(WINDOW_KEY), !dropped);
            assert_eq!(left.get("ui"), Some(&others.1));

            // A minimized save right after the start puts back what the start kept, or nothing
            let mut storage = MemoryStorage::default();
            storage.set_string(WINDOW_KEY, entry(0.0, 0.0, false));
            saved.keep(&mut storage);
            assert_eq!(storage.get_string(WINDOW_KEY).is_some(), !dropped);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
