/// Saved under the tile key until the legacy library can be read back and cleanup completes.
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct BrowserPresetTransfer<T> {
    pub(super) named: T,
    pub(super) outgoing: T,
    pub(super) legacy: u64,
    /// The legacy key can be edited again while cleanup is pending
    #[serde(default)]
    pub(super) destinations: std::collections::HashMap<u64, u64>,
}

/// Identify the destination without duplicating its entire library in browser storage.
pub(super) fn fingerprint(presets: &[impl serde::Serialize]) -> Option<u64> {
    serde_json::to_vec(presets).ok().map(|bytes| texturecraft_engine::core::fingerprint(&bytes))
}
