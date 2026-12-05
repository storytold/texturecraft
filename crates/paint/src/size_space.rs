//! What a brush size is measured in.

use serde::{Deserialize, Serialize};

/// What the brush size is measured in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SizeSpace {
    /// A share of the object: the stamp keeps its world size.
    #[default]
    Object,
    /// A share of the view: the stamp keeps its size on screen.
    Viewport,
    /// A share of the painted texture: the stamp covers the same texels on every UV island.
    Texture,
}

impl SizeSpace {
    pub const ALL: [SizeSpace; 3] = [SizeSpace::Object, SizeSpace::Viewport, SizeSpace::Texture];

    /// The name shown in the brush settings.
    pub fn label(self) -> &'static str {
        match self {
            SizeSpace::Object => "Object",
            SizeSpace::Viewport => "Viewport",
            SizeSpace::Texture => "Texture",
        }
    }

    /// A size space by label, case ignored.
    pub fn parse(name: &str) -> Option<SizeSpace> {
        SizeSpace::ALL.into_iter().find(|space| space.label().eq_ignore_ascii_case(name))
    }

    /// The size space of the `screen_space` flag brushes had before there were three.
    pub fn from_screen_space(screen_space: bool) -> SizeSpace {
        if screen_space { SizeSpace::Viewport } else { SizeSpace::Object }
    }
}
