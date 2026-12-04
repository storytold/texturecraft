//! One drop thrown from a splash

/// One drop thrown from a splash, drawn out into a streak when `tail` is not `head`
pub(super) struct SplashDroplet {
    pub(super) head: [f32; 2],
    pub(super) tail: [f32; 2],
    pub(super) radius: f32,
    pub(super) bounds: [f32; 4],
}
