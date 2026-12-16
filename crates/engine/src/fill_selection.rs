use serde::{Deserialize, Serialize};

/// The shape of one Polygon Fill gesture. Loop gestures use quad topology in the 3D view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillSelection {
    #[default]
    Rectangle,
    WholeLoop,
    PartialLoop,
}
