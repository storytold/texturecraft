//! Decoded starter environment images, kept outside the project so they are never saved into it

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::store::ImageRes;

/// Starter images kept at once: the shown one and the last two picked, so switching back is instant
const KEPT_IMAGES: usize = 3;

/// The last few decoded starter environment images by name, least recently used first
pub struct StarterRegistry {
    entries: Mutex<VecDeque<(String, Arc<ImageRes>)>>,
}

static GLOBAL: StarterRegistry = StarterRegistry::new();

impl StarterRegistry {
    /// An empty registry (tests keep their own)
    pub const fn new() -> StarterRegistry {
        StarterRegistry { entries: Mutex::new(VecDeque::new()) }
    }

    /// The registry every environment lookup in the process reads
    pub fn global() -> &'static StarterRegistry {
        &GLOBAL
    }

    /// Keep `image` as starter environment `name`, dropping the least recently used one past the limit
    pub fn register(&self, name: &str, image: Arc<ImageRes>) {
        let mut entries = self.entries.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        entries.retain(|(kept, _)| kept != name);
        entries.push_back((name.to_owned(), image));
        while entries.len() > KEPT_IMAGES {
            entries.pop_front();
        }
    }

    /// The image of starter environment `name`, if it was registered and not dropped since
    pub fn get(&self, name: &str) -> Option<Arc<ImageRes>> {
        let mut entries = self.entries.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let index = entries.iter().position(|(kept, _)| kept == name)?;
        let entry = entries.remove(index)?;
        let image = Arc::clone(&entry.1);
        entries.push_back(entry);
        Some(image)
    }
}

impl Default for StarterRegistry {
    fn default() -> StarterRegistry {
        StarterRegistry::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image() -> Arc<ImageRes> {
        Arc::new(ImageRes::new(1, 1, vec![[1.0; 4]], false))
    }

    /// A lookup counts as a use: the image looked up last survives the next registrations, the oldest unused one goes
    #[test]
    fn looked_up_image_outlives_older_ones() {
        let registry = StarterRegistry::new();
        for name in ["a", "b", "c"] {
            registry.register(name, image());
        }

        assert!(registry.get("a").is_some());
        registry.register("d", image());

        assert!(registry.get("a").is_some());
        assert!(registry.get("b").is_none());
    }
}
