type BeforePaletteWrite = Box<dyn FnOnce(&mut MemoryStorage)>;

/// eframe storage key of the shared palette, mirroring `ui_state_store::SWATCHES_KEY`;
/// this file is also included by standalone tests through `#[path]`, where `super::` has no such key
const SWATCHES_KEY: &str = "ui.swatches.json";

/// eframe's storage held in memory
#[derive(Default)]
pub(crate) struct MemoryStorage {
    pub(crate) values: std::collections::HashMap<String, String>,
    pub(crate) rejected_key: Option<&'static str>,
    pub(crate) quota: Option<usize>,
    pub(crate) before_palette_write: Option<BeforePaletteWrite>,
}

impl eframe::Storage for MemoryStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.values.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        if self.rejected_key == Some(key) {
            return;
        }
        if let Some(limit) = self.quota {
            let used: usize = self.values.iter().filter(|(other, _)| other.as_str() != key).map(|(_, text)| text.len()).sum();
            if used + value.len() > limit {
                return;
            }
        }

        if key == SWATCHES_KEY
            && let Some(interleave) = self.before_palette_write.take()
        {
            interleave(self);
        }

        self.values.insert(key.to_owned(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.values.remove(key);
    }

    fn flush(&mut self) {}
}
