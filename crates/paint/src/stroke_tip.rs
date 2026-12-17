//! One alpha of a varying stroke with its pixels, as the CPU and the GPU brush both stamp it

use std::sync::Arc;

use texturecraft_compose::ImageRes;

use crate::alphas::AlphaImage;
use crate::brush::BrushAlpha;

/// A listed alpha ready to stamp: a built-in shape, a library alpha rendered at the stroke's side, or a project image
#[derive(Clone)]
pub enum StrokeTip {
    Shape(BrushAlpha),
    Library(Arc<AlphaImage>),
    Image(Arc<ImageRes>),
}
