use super::{Binding, CommandRef, Platform};

/// Viewport modes that last while their key is down. These never run a command on release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hold {
    PickLayer,
    Stencil,
    CloneSource,
    IgnoreStencil,
    Resume,
}

impl Hold {
    pub(super) const ALL: [Self; 5] = [Self::PickLayer, Self::Stencil, Self::CloneSource, Self::IgnoreStencil, Self::Resume];

    pub(super) fn binding(self) -> Binding {
        let (id, label, default) = match self {
            Self::PickLayer => ("ui.pickLayer", "Hold and click to pick a layer", Some("Shift+R")),
            Self::Stencil => ("ui.hold.stencil", "Transform stencil", Some("S")),
            Self::CloneSource => ("ui.hold.clone", "Set clone source", Some("V")),
            Self::IgnoreStencil => ("ui.hold.ignoreStencil", "Ignore stencil mask", Some("N")),
            Self::Resume => ("ui.hold.resume", "Resume previous stroke", Some("A")),
        };
        Binding { id, group: "Viewport", label, default }
    }

    pub(super) fn keys(map: &craft_keymap::Keymap) -> [Vec<craft_keymap::Chord>; Self::ALL.len()] {
        Self::ALL.map(|action| map.bindings(&CommandRef::new(action.binding().id)).iter().map(|binding| binding.trigger.chord).collect())
    }

    pub(super) fn held(self, key: craft_keymap::Chord, input: &egui::InputState, platform: Platform, layout: &craft_keymap::Layout) -> bool {
        let mut mods = craft_keymap::Mods::from_egui(&input.modifiers, platform);
        let expected = key.mods.effective(platform);
        // Shift can snap the stencil or the stroke being continued
        if matches!(self, Self::Stencil | Self::IgnoreStencil | Self::Resume) && !expected.shift {
            mods.shift = false;
        }
        input
            .keys_down
            .iter()
            .filter_map(|key| craft_keymap::Key::from_egui(*key))
            .any(|typed| layout.matches(&key, &craft_keymap::KeyInput::new(mods).with_typed(typed), platform))
    }
}
