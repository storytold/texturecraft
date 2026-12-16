use serde::{Deserialize, Serialize};

/// Component of a channel to display in isolation
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ViewComponent {
    #[default]
    All,
    Red,
    Green,
    Blue,
    Alpha,
}

impl ViewComponent {
    pub fn for_channel(self, channel: crate::Channel) -> Self {
        if channel.components() == 1 && self != Self::Alpha { Self::All } else { self }
    }
}
