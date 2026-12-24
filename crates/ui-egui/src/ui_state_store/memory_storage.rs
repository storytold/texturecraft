/// eframe's storage held in memory
#[derive(Default)]
pub(crate) struct MemoryStorage {
    pub(crate) values: std::collections::HashMap<String, String>,
    pub(crate) rejected_key: Option<&'static str>,
    pub(crate) max_value_bytes: Option<usize>,
    pub(crate) writes_left: Option<usize>,
}

impl eframe::Storage for MemoryStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.values.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        if self.rejected_key == Some(key) || self.max_value_bytes.is_some_and(|max| value.len() > max) || self.writes_left == Some(0) {
            return;
        }

        if let Some(left) = &mut self.writes_left {
            *left -= 1;
        }
        self.values.insert(key.to_owned(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.values.remove(key);
    }

    fn flush(&mut self) {}
}
