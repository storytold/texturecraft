//! The channel strip: one toggle per channel of the texture set, a click turning one on or off and an Alt-click
//! soloing it

use craft::theme::Variant;
use craft::ui::buttons::{ActiveLook, ToggleButton};
use craft::ui::contract::{Bind, FieldLayout, Props as _, Show as _, ShowContainer as _, SideLabel, Sizing};
use craft::ui::form::Field;
use craft::ui::layout_components::Row;
use craft::ui::runtime::env::Label;
use egui::Ui;
use texturecraft_engine::core::Channel;

use crate::i18n::n_;

/// The pill a click activated this pass
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PillPick {
    /// Its place in the strip's names
    pub index: usize,
    /// Alt was held: the host keeps that channel on alone
    pub solo: bool,
}

/// A caption over the strip, with the note its info mark shows
#[derive(Clone, Debug)]
pub(crate) struct PillCaption {
    /// The caption's text
    pub text: Label,
    /// The info mark's note
    pub note: Option<Label>,
}

/// One filling toggle per entry of `names`, each on as `on` says (off past its end), across the panel's full width.
/// `label` only names the strip; a `caption` shows over it instead, with its note. Each pill shows `hint` on hover.
/// The pill activated this pass, with Alt as its solo flag; the host runs the command.
pub(crate) fn channel_pills(
    ui: &mut Ui,
    label: impl Into<Label>,
    names: &[Label],
    on: &[bool],
    caption: Option<PillCaption>,
    hint: Option<Label>,
) -> Option<PillPick> {
    channel_pills_with_faces(ui, label, names, None, on, caption, hint)
}

/// Optionally paints a shorter face for each pill while retaining its full accessible name.
pub(crate) fn channel_pills_with_faces(
    ui: &mut Ui,
    label: impl Into<Label>,
    names: &[Label],
    painted_names: Option<&[Label]>,
    on: &[bool],
    caption: Option<PillCaption>,
    hint: Option<Label>,
) -> Option<PillPick> {
    let field = match caption {
        Some(PillCaption { text, note }) => {
            let field = Field::new(text).layout(FieldLayout::Above);
            match note {
                Some(note) => field.side(SideLabel::new().info(note)),
                None => field,
            }
        }
        None => Field::new(label).layout(FieldLayout::Inside),
    };
    let shown = field.show(ui, |ui, _| {
        let compact = painted_names.is_some();
        let sizing = if compact { Sizing::Content } else { Sizing::FillWidth };
        let pills = |ui: &mut Ui| {
            let mut picked = None;
            for (index, name) in names.iter().enumerate() {
                let state = on.get(index).copied().unwrap_or(false);
                let mut pill = ToggleButton::new(name.clone(), Bind::given(state)).sizing(sizing);
                if compact {
                    pill = pill.variant(Variant::GHOST);
                }
                if let Some(painted_name) = painted_names.and_then(|names| names.get(index)) {
                    pill = pill.painted(painted_name.clone()).active_look(ActiveLook::Solid);
                }
                if let Some(hint) = &hint {
                    pill = pill.tooltip(hint.clone());
                }
                let pill = pill.show(ui);
                if pill.clicks > 0 {
                    picked = Some(PillPick { index, solo: pill.mods.alt });
                }
            }
            picked
        };
        if compact { ui.horizontal_wrapped(pills).inner } else { Row::new().fill_width().show(ui, |ui, _| pills(ui)).inner.flatten() }
    });
    shown.inner.flatten()
}

/// A channel's full, localized name on its pill
pub(crate) fn pill_name(channel: Channel) -> &'static str {
    match channel {
        Channel::BaseColor => n_("Base color"),
        Channel::Metallic => n_("Metallic"),
        Channel::Roughness => n_("Roughness"),
        Channel::Normal => n_("Normal"),
        Channel::Height => n_("Height"),
        Channel::Opacity => n_("Opacity"),
        other => other.label(),
    }
}

/// A compact, localized face for tool material pills; the full `pill_name` remains their accessible name.
pub(crate) fn tool_pill_name(channel: Channel) -> &'static str {
    match channel {
        Channel::BaseColor => n_("Color"),
        Channel::Metallic => n_("Metal"),
        Channel::Roughness => n_("Rough"),
        other => pill_name(other),
    }
}

#[cfg(test)]
mod tests {
    use super::{pill_name, tool_pill_name};
    use texturecraft_engine::core::Channel;

    #[test]
    fn pills_keep_the_full_material_channel_names() {
        assert_eq!(pill_name(Channel::BaseColor), "Base color");
        assert_eq!(pill_name(Channel::Metallic), "Metallic");
        assert_eq!(pill_name(Channel::Roughness), "Roughness");
        assert_eq!(pill_name(Channel::Normal), "Normal");
        assert_eq!(pill_name(Channel::Height), "Height");
        assert_eq!(pill_name(Channel::Opacity), "Opacity");
    }

    #[test]
    fn tool_pills_use_compact_faces_for_default_material_channels() {
        assert_eq!(tool_pill_name(Channel::BaseColor), "Color");
        assert_eq!(tool_pill_name(Channel::Metallic), "Metal");
        assert_eq!(tool_pill_name(Channel::Roughness), "Rough");
        assert_eq!(tool_pill_name(Channel::Normal), "Normal");
        assert_eq!(tool_pill_name(Channel::Height), "Height");
        assert_eq!(tool_pill_name(Channel::Opacity), "Opacity");
    }
}
