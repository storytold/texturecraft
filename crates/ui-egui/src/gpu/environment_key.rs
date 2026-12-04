//! Which environment the viewport filters: its name and the identity of the image it shows

use std::sync::{Arc, Weak};

use texturecraft_engine::compose::ImageRes;

/// An environment by name and image identity (a re-imported or reloaded image differs); the weak pointer keeps the address from being reused
#[derive(Clone, Debug)]
pub(super) struct EnvironmentKey {
    pub(super) name: String,
    image: Option<Weak<ImageRes>>,
}

impl EnvironmentKey {
    pub(super) fn new(name: &str, image: Option<&Arc<ImageRes>>) -> EnvironmentKey {
        EnvironmentKey { name: name.to_owned(), image: image.map(Arc::downgrade) }
    }

    /// Whether it names environment `name` showing `image`
    pub(super) fn is(&self, name: &str, image: Option<&Arc<ImageRes>>) -> bool {
        self.name == name
            && match (&self.image, image) {
                (Some(kept), Some(image)) => std::ptr::eq(kept.as_ptr(), Arc::as_ptr(image)),
                (None, None) => true,
                _ => false,
            }
    }

    /// Whether its image still exists: a key whose image was dropped (its project closed, a starter one evicted) never matches again
    pub(super) fn is_live(&self) -> bool {
        self.image.as_ref().is_none_or(|image| image.strong_count() > 0)
    }
}

impl PartialEq for EnvironmentKey {
    fn eq(&self, other: &EnvironmentKey) -> bool {
        self.name == other.name
            && match (&self.image, &other.image) {
                (Some(a), Some(b)) => Weak::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}
