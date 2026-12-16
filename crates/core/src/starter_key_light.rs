//! Where a starter environment's shadow-casting light comes from

/// Where a starter environment's shadow-casting light comes from
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StarterKeyLight {
    /// Pulled out of the image (a sun, a lamp), else toward the image's brightest side
    FromImage,
    /// A set direction (the image keeps all its light), for images whose brightest light should not cast the shadows
    Toward {
        /// Degrees above the horizon
        elevation_deg: f32,
        /// Degrees around the vertical axis: 0 at the image's left edge, growing to the right with the equirect's columns
        azimuth_deg: f32,
        /// Multiplies the display's key light strength
        scale: f32,
    },
}
