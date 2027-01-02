//! Serialize shared swatch updates across tabs, including the first transfer from settings.

use js_sys::{Function, Promise, Reflect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

use crate::TextureCraftApp;

/// The same local storage as eframe, reacquired after its synchronous save callback returns
struct BrowserStorage;

impl eframe::Storage for BrowserStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        eframe::web::storage::local_storage_get(key)
    }

    fn set_string(&mut self, key: &str, value: String) {
        eframe::web::storage::local_storage_set(key, &value);
    }

    fn remove_string(&mut self, key: &str) {
        eframe::web::storage::local_storage_remove(key);
    }

    fn flush(&mut self) {}
}

pub(crate) fn request_save(runner: eframe::WebRunner, ctx: egui::Context, separate: bool, templates_saved: bool) {
    wasm_bindgen_futures::spawn_local(async move {
        if save_under_lock(&runner, separate, templates_saved).await.is_err()
            && let Some(mut app) = runner.app_mut::<TextureCraftApp>()
        {
            app.save_settings(&mut BrowserStorage, false, templates_saved);
        }
        ctx.request_repaint();
    });
}

async fn save_under_lock(runner: &eframe::WebRunner, separate: bool, templates_saved: bool) -> Result<(), JsValue> {
    // web-sys gates LockManager behind unstable bindings. Detect it at runtime instead
    let navigator = web_sys::window().ok_or(JsValue::UNDEFINED)?.navigator();
    let locks = Reflect::get(navigator.as_ref(), &"locks".into())?;
    let request = Reflect::get(&locks, &"request".into())?.dyn_into::<Function>()?;

    // Read the live tab and the latest stored palette only after the exclusive grant
    let owner = runner.clone();
    let callback = Closure::once_aborting(move |lock: JsValue| {
        if let Some(mut app) = owner.app_mut::<TextureCraftApp>() {
            app.save_settings(&mut BrowserStorage, !lock.is_null() && !lock.is_undefined(), templates_saved);
        }
    });

    // Once colours are separate a busy tab can save preferences immediately. During
    // migration, queue the request because ui.json may still be the only palette copy
    let options = js_sys::Object::new();
    Reflect::set(&options, &"ifAvailable".into(), &JsValue::from_bool(separate))?;
    let pending = request.call3(&locks, &"texturecraft.ui.swatches".into(), &options, callback.as_ref())?.dyn_into::<Promise>()?;
    JsFuture::from(pending).await?;
    drop(callback);
    Ok(())
}
