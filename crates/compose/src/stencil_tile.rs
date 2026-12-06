//! Which screen axes a stencil repeats along past its bounds.

/// Which axes a brush stencil repeats along across the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StencilTile {
    #[default]
    None,
    Horizontal,
    Vertical,
    Both,
}

impl StencilTile {
    /// All four tiling modes in UI picker order.
    pub const ALL: [StencilTile; 4] = [StencilTile::None, StencilTile::Horizontal, StencilTile::Vertical, StencilTile::Both];

    /// Whether the stencil repeats horizontally.
    pub fn horizontal(self) -> bool {
        matches!(self, StencilTile::Horizontal | StencilTile::Both)
    }

    /// Whether the stencil repeats vertically.
    pub fn vertical(self) -> bool {
        matches!(self, StencilTile::Vertical | StencilTile::Both)
    }

    /// Both repeat flags in `(u, v)` order.
    pub fn axes(self) -> (bool, bool) {
        (self.horizontal(), self.vertical())
    }

    /// Packed axis bits (`bit 0` = horizontal, `bit 1` = vertical) for GPU uniforms.
    pub fn bits(self) -> u32 {
        u32::from(self.horizontal()) | (u32::from(self.vertical()) << 1)
    }

    /// Convert from the legacy boolean flag (`true` = repeat on both axes).
    pub fn from_bool(tile: bool) -> StencilTile {
        if tile { StencilTile::Both } else { StencilTile::None }
    }

    /// Wire / serialization id.
    pub fn id(self) -> &'static str {
        match self {
            StencilTile::None => "none",
            StencilTile::Horizontal => "horizontal",
            StencilTile::Vertical => "vertical",
            StencilTile::Both => "both",
        }
    }

    /// User-facing label in Properties.
    pub fn label(self) -> &'static str {
        match self {
            StencilTile::None => "No Tiling",
            StencilTile::Horizontal => "Horizontal Tiling",
            StencilTile::Vertical => "Vertical Tiling",
            StencilTile::Both => "H and V Tiling",
        }
    }

    /// Parse a command parameter or persisted identifier (case- and separator-insensitive).
    pub fn parse(value: &str) -> Option<StencilTile> {
        let normalized = value.trim().to_ascii_lowercase().replace([' ', '_', '-', '&'], "");
        match normalized.as_str() {
            "none" | "notiling" | "off" | "false" => Some(StencilTile::None),
            "horizontal" | "horizontaltiling" | "h" | "x" => Some(StencilTile::Horizontal),
            "vertical" | "verticaltiling" | "v" | "y" => Some(StencilTile::Vertical),
            "both" | "handvtiling" | "hvtiling" | "hv" | "xy" | "true" => Some(StencilTile::Both),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use texturecraft_geom::glam::{Mat4, Vec3};

    use super::*;
    use crate::eval::Stencil;
    use crate::store::ImageRes;

    #[test]
    fn sample_world_repeats_only_along_enabled_axes() {
        let img = Arc::new(ImageRes::new(1, 1, vec![[0.2, 0.4, 0.6, 1.0]], false));
        let stencil = |tile| Stencil {
            image: img.clone(),
            view_proj: Mat4::IDENTITY,
            center: [0.0; 2],
            half: [0.25; 2],
            rotation: 0.0,
            tile,
            colors: true,
            surface_samples: None,
        };

        let inside = Vec3::new(0.0, 0.0, 0.0);
        let right = Vec3::new(0.6, 0.0, 0.0);
        let top = Vec3::new(0.0, 0.6, 0.0);
        let corner = Vec3::new(0.6, 0.6, 0.0);

        assert!(stencil(StencilTile::None).sample_world(inside).is_some());
        assert!(stencil(StencilTile::None).sample_world(right).is_none());
        assert!(stencil(StencilTile::None).sample_world(top).is_none());

        assert!(stencil(StencilTile::Horizontal).sample_world(right).is_some());
        assert!(stencil(StencilTile::Horizontal).sample_world(top).is_none());
        assert!(stencil(StencilTile::Horizontal).sample_world(corner).is_none());

        assert!(stencil(StencilTile::Vertical).sample_world(top).is_some());
        assert!(stencil(StencilTile::Vertical).sample_world(right).is_none());
        assert!(stencil(StencilTile::Vertical).sample_world(corner).is_none());

        assert!(stencil(StencilTile::Both).sample_world(corner).is_some());
    }

    #[test]
    fn parse_recognizes_ids_labels_and_booleans() {
        for mode in StencilTile::ALL {
            assert_eq!(StencilTile::parse(mode.id()), Some(mode));
            assert_eq!(StencilTile::parse(mode.label()), Some(mode));
        }
        assert_eq!(StencilTile::parse("invalid"), None);
    }
}
