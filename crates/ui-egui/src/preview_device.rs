//! The device the preview jobs composite shelf and orb material previews on, set by the app each frame (None: GPU
//! compositing off or no GPU, the previews composite on the CPU), and where their GPU errors reach the user.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError, RwLock, Weak};

use craft::theme::variant::Tone;
use craft::ui::notices::{NoticeCenter, PostedNotice};
use texturecraft_engine::composite_device::CompositeDevice;

type Device = Option<Arc<dyn CompositeDevice>>;

static DEVICE: RwLock<Option<Weak<dyn CompositeDevice>>> = RwLock::new(None);

/// The preview GPU errors and notice texts told since the device was set
static REPORTED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// The window's notice center, which preview errors are posted to from any thread
static NOTICES: Mutex<Option<NoticeCenter>> = Mutex::new(None);

/// Composite the next previews on `device`, and post their errors to `notices`
pub(crate) fn set(device: Device, notices: &NoticeCenter) {
    *NOTICES.lock().unwrap_or_else(PoisonError::into_inner) = Some(notices.clone());

    let mut registered = DEVICE.write().unwrap_or_else(PoisonError::into_inner);
    let next = device.as_ref().map(Arc::downgrade);
    let same = match (&*registered, &next) {
        (Some(current), Some(next)) => current.ptr_eq(next),
        (None, None) => true,
        _ => false,
    };
    if same {
        return;
    }

    *registered = next;
    REPORTED.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

/// The device previews composite on now
pub(crate) fn current() -> Device {
    DEVICE.read().unwrap_or_else(PoisonError::into_inner).as_ref().and_then(Weak::upgrade)
}

/// Tell the user the GPU error of preview `id`, once per distinct error: when the device fails, every preview
/// reports the same error. True when it was new.
pub(crate) fn report_error(id: &str, error: &str) -> bool {
    let new = REPORTED.lock().unwrap_or_else(PoisonError::into_inner).insert(error.to_string());
    if new {
        show_error(format!("The preview of {id} failed on the GPU: {error}"));
    }
    new
}

/// Log a preview failure and post it as an error notice: no preview falls back to the CPU, so the user learns why it
/// stays empty.
// PLAN: chrome-w5's `post_once` (nothing while the same text is shown) is an app method; the center has no such rule,
// so a repeated text is enqueued again. The center should dedupe against shown notices (chrome-w5).
pub(crate) fn show_error(message: impl AsRef<str>) {
    let message = message.as_ref();
    let text = crate::i18n::trf("GPU error: {error}", &[("error", &message)]);
    log::error!("{message}");
    if let Some(notices) = NOTICES.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
        notices.enqueue(PostedNotice::new(text).tone(Tone::Bad));
    }
}

#[cfg(test)]
mod tests {
    const MARKER: &str = "assets-w6 preview test";

    /// One GPU error from several previews is one notice; another error is another
    #[test]
    fn a_preview_gpu_error_reaches_the_ui() {
        // PLAN: assumed `Notices::default()` and `Notices::shown(&self)` with `Debug` items (chrome-w5, L-44)
        let notices = crate::notices::Notices::default();
        // The device stays as it is: other tests install theirs
        super::set(super::current(), notices.center());
        let ours = || format!("{:?}", notices.shown()).matches(MARKER).count();

        assert!(super::report_error("material:a", &format!("{MARKER}: adapter lost")));
        let first = ours();
        assert!(!super::report_error("material:b", &format!("{MARKER}: adapter lost")));
        assert_eq!(ours(), first, "the same error from another preview adds no notice");
        assert!(super::report_error("material:b", &format!("{MARKER}: out of memory")));

        assert!(first > 0 && ours() > first, "another error is another notice");
    }
}
