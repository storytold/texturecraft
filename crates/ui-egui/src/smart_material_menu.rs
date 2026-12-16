//! "Create smart material" in a layer's context menu: the layer goes to the user library as a `.tcmat` file the shelf lists

use serde_json::json;
use texturecraft_engine::core::Layer;
use texturecraft_engine::library_cmds::free_path;
use texturecraft_engine::material_lib::SMART_MATERIAL_EXT;

use crate::TextureCraftApp;
use crate::i18n::trf;

/// Save `layer` into `dir` under the layer's name (a number is added when the name is taken, so no earlier file is overwritten)
pub(crate) fn save(app: &mut TextureCraftApp, layer: &Layer, dir: &std::path::Path) {
    let stem = texturecraft_engine::formats::sanitize_resource_name(&layer.name);
    let file = free_path(dir, &stem, SMART_MATERIAL_EXT);

    if let Some(saved) = app.run("material.save", json!({"layer": layer.id.0, "path": file.display().to_string(), "name": layer.name})) {
        let path = saved.get("path").and_then(|path| path.as_str()).unwrap_or_default().to_string();
        app.toast(trf("Smart material saved to {path}", &[("path", &path)]), false);
        app.library = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_a_layer_twice_keeps_both_smart_materials() {
        let dir = std::env::temp_dir().join(format!("tc-smart-material-menu-{}", std::process::id()));
        let mut session = texturecraft_engine::sample_session(128, 16).unwrap();
        let id = texturecraft_engine::execute(&mut session, "layer.add.fill", &serde_json::Value::Null).unwrap()["layer"].as_u64().unwrap();
        let mut app = TextureCraftApp::new(&eframe::CreationContext::_new_kittest(egui::Context::default()), session);
        let layer = app.session.doc.project.layer(texturecraft_engine::core::LayerId(id)).unwrap().clone();
        std::fs::create_dir_all(&dir).unwrap();

        save(&mut app, &layer, &dir);
        save(&mut app, &layer, &dir);

        let saved = std::fs::read_dir(&dir)
            .map_or(0, |entries| entries.flatten().filter(|entry| entry.path().extension().is_some_and(|ext| ext == SMART_MATERIAL_EXT)).count());
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(saved, 2, "the second save gets its own file instead of replacing the first");
    }
}
