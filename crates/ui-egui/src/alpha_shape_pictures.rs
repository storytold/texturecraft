//! The built-in alpha shape pictures the alpha tiles draw, kept in egui's memory

use std::collections::HashMap;

use egui::TextureHandle;

/// Built-in alpha shape pictures by shape, hardness in hundredths and side in pixels
#[derive(Clone, Default)]
pub(crate) struct AlphaShapePictures(pub(crate) HashMap<(u8, u8, usize), TextureHandle>);
