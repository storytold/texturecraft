use serde::{Deserialize, Serialize};

use crate::i18n::n_;

/// The pointer shown while a painting brush is over either canvas.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BrushCursor {
    FullStamp,
    Crosshair,
    #[default]
    #[serde(other)]
    Outline,
}

impl BrushCursor {
    pub(crate) const ALL: [Self; 3] = [Self::FullStamp, Self::Outline, Self::Crosshair];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::FullStamp => n_("Full Stamp"),
            Self::Outline => n_("Outline"),
            Self::Crosshair => n_("Crosshair"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BrushCursor;

    #[test]
    fn cursor_choices_persist_and_unknown_values_keep_the_outline_default() {
        assert_eq!(serde_json::from_str::<BrushCursor>("\"fullStamp\"").unwrap(), BrushCursor::FullStamp);
        assert_eq!(serde_json::from_str::<BrushCursor>("\"futureCursor\"").unwrap(), BrushCursor::Outline);
    }
}
