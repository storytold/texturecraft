use serde::{Deserialize, Serialize};
use texturecraft_compose::StencilTile;

/// How a stencil sits on screen, without the image (which is a project resource)
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StencilLook {
    pub center: [f32; 2],
    pub scale: f32,
    pub rotation: f32,
    #[serde(with = "tile_serde")]
    pub tile: StencilTile,
    pub opacity: f32,
}

pub(crate) mod tile_serde {
    use serde::{Deserializer, Serializer, de};
    use texturecraft_compose::StencilTile;

    pub(crate) fn serialize<S: Serializer>(tile: &StencilTile, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(tile.id())
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<StencilTile, D::Error> {
        struct TileVisitor;

        impl de::Visitor<'_> for TileVisitor {
            type Value = StencilTile;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a stencil tiling mode (none, horizontal, vertical, both) or boolean")
            }

            fn visit_bool<E: de::Error>(self, value: bool) -> Result<Self::Value, E> {
                Ok(StencilTile::from_bool(value))
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                StencilTile::parse(value).ok_or_else(|| E::unknown_variant(value, &["none", "horizontal", "vertical", "both"]))
            }
        }

        deserializer.deserialize_any(TileVisitor)
    }
}

impl Default for StencilLook {
    fn default() -> Self {
        StencilLook { center: [0.0, 0.0], scale: 0.8, rotation: 0.0, tile: StencilTile::None, opacity: 0.5 }
    }
}

impl StencilLook {
    pub(crate) const MAX_CENTER_OFFSET: f32 = 4.0;
    pub(crate) const MIN_SCALE: f32 = 0.01;
    pub(crate) const MAX_SCALE: f32 = 10.0;

    pub(crate) fn sanitized(mut self) -> Self {
        let defaults = Self::default();
        let finite = |value: f32, fallback| if value.is_finite() { value } else { fallback };
        self.center = self.center.map(|v| finite(v, 0.0).clamp(-Self::MAX_CENTER_OFFSET, Self::MAX_CENTER_OFFSET));
        self.scale = finite(self.scale, defaults.scale).clamp(Self::MIN_SCALE, Self::MAX_SCALE);
        self.rotation = finite(self.rotation, defaults.rotation).rem_euclid(360.0);
        self.opacity = finite(self.opacity, defaults.opacity).clamp(0.0, 1.0);
        self
    }
}
