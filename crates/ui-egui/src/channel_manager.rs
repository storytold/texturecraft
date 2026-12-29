//! The dialog that adds and removes a texture set's channels: every channel by group, ticked when the set has it

use craft::behavior::IconId;
use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, TooltipSpec};
use craft::ui::dialog::{DialogId, DialogResult, DialogStack, FieldRefusal, StackDialog, dialog_id};
use craft::ui::display::{Icon, Shade, Text};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::patterns::form_dialogs::FormDialog;
use craft::ui::primitives::IconSpec;
use craft::ui::sections::GroupBox;
use egui::Ui;
use serde_json::{Value, json};
use texturecraft_engine::core::{Channel, ChannelGroup, TextureSet};

use crate::TextureCraftApp;
use crate::i18n::tr;

/// The columns, left to right, and the groups each lists; the User group splits into two columns of its own
const COLUMNS: [&[ChannelGroup]; 4] = [
    &[ChannelGroup::Base, ChannelGroup::Specular, ChannelGroup::Transmission, ChannelGroup::Subsurface],
    &[ChannelGroup::Coat, ChannelGroup::Sheen, ChannelGroup::Emission, ChannelGroup::ThinFilm],
    &[ChannelGroup::Geometry, ChannelGroup::Miscellaneous],
    &[ChannelGroup::User],
];

/// The automation field of "Apply to all Texture Sets"; every other field is a channel id
const ALL_SETS: &str = "allSets";

/// A draft checkbox and whether an action explicitly set it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ChannelTick {
    on: bool,
    edited: bool,
}

impl ChannelTick {
    fn set(&mut self, on: bool) {
        self.on = on;
        self.edited = true;
    }
}

/// The Channels dialog on texture set `ts` of mesh `mesh_id`: each channel's tick (indexed like [`Channel::ALL`]) and
/// whether Apply goes to every set
pub(crate) struct ChannelsDialog {
    ts: usize,
    ticked: Vec<ChannelTick>,
    all_sets: bool,
    mesh_id: u64,
}

/// What Apply answers: the set the dialog was opened on, each channel's tick (indexed like [`Channel::ALL`]) and whether
/// it goes to every set
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ChannelPick {
    /// The set the dialog was opened on, which `poll` reads after the dialog has closed
    ts: usize,
    /// The mesh the set belonged to when the dialog opened
    mesh_id: u64,
    ticked: Vec<ChannelTick>,
    all_sets: bool,
}

impl ChannelPick {
    /// Apply explicit selections to one set, or the whole ticked list to every set.
    fn edits(&self, set: &TextureSet) -> (Vec<Channel>, Vec<Channel>) {
        // A single-set Apply must leave edits made outside this dialog alone
        let channels = Channel::ALL.into_iter().filter(|c| self.all_sets || self.ticked.get(c.index()).is_some_and(|tick| tick.edited));
        let (on, off): (Vec<Channel>, Vec<Channel>) = channels.partition(|c| self.ticked.get(c.index()).is_some_and(|tick| tick.on));
        let off = off.into_iter().filter(|c| *c != Channel::BaseColor);
        if self.all_sets {
            // Other sets may differ from this one: send the whole list so every set ends up the same
            return (on, off.collect());
        }

        (on.into_iter().filter(|c| !set.has_channel(*c)).collect(), off.filter(|c| set.has_channel(*c)).collect())
    }
}

impl ChannelsDialog {
    fn new(set: &TextureSet, ts: usize, mesh_id: u64) -> Self {
        let ticked = Channel::ALL.iter().map(|c| ChannelTick { on: set.has_channel(*c), edited: false }).collect();
        ChannelsDialog { ts, ticked, all_sets: false, mesh_id }
    }

    /// The answer Apply gives with the ticks as they stand
    fn pick(&self) -> ChannelPick {
        ChannelPick { ts: self.ts, mesh_id: self.mesh_id, ticked: self.ticked.clone(), all_sets: self.all_sets }
    }
}

impl StackDialog for ChannelsDialog {
    type Result = ChannelPick;

    fn id(&self) -> DialogId {
        dialog_id("texturecraft.channels")
    }

    fn show(&mut self, ui: &mut Ui, _: &DialogStack) -> Option<DialogResult<ChannelPick>> {
        let all_sets = &mut self.all_sets;
        let shown = FormDialog::new(tr("Add or remove channels"), Bind::bound(&mut self.ticked))
            .ok_label(tr("Apply"))
            .closable(true)
            .footer_extra(move |ui| footer(ui, all_sets))
            .show(ui, |ui, _, ticked| {
                columns(ui, ticked);
                true
            });
        match (shown.accepted, shown.closed) {
            (Some(ticked), _) => Some(DialogResult::Ok(ChannelPick { ts: self.ts, mesh_id: self.mesh_id, ticked, all_sets: self.all_sets })),
            (None, Some(_)) => Some(DialogResult::Cancel),
            (None, None) => None,
        }
    }

    fn confirm(&mut self, _: &egui::Context) -> Option<ChannelPick> {
        Some(self.pick())
    }

    fn json_fields(&self) -> Option<Value> {
        let mut fields = serde_json::Map::new();
        fields.insert(ALL_SETS.to_owned(), Value::Bool(self.all_sets));
        for channel in Channel::ALL {
            fields.insert(channel.id().to_owned(), Value::Bool(self.ticked.get(channel.index()).is_some_and(|tick| tick.on)));
        }
        Some(Value::Object(fields))
    }

    fn set_json_field(&mut self, ctx: &egui::Context, field: &str, value: Value) -> Result<(), String> {
        let Some(on) = value.as_bool() else { return Err(FieldRefusal::Rejects(&value).message(field)) };
        if field == ALL_SETS {
            self.all_sets = on;
        } else {
            let channel = Channel::ALL.into_iter().find(|channel| channel.id() == field).ok_or_else(|| FieldRefusal::Unknown.message(field))?;

            // Every set has Base color: its check takes no input
            if channel == Channel::BaseColor {
                return Err(FieldRefusal::Inactive.message(field));
            }
            let tick = self.ticked.get_mut(channel.index()).ok_or_else(|| FieldRefusal::Unknown.message(field))?;
            tick.set(on);
        }
        ctx.request_repaint();
        Ok(())
    }

    fn set_json_fields(&mut self, ctx: &egui::Context, fields: &[(String, Value)]) -> Result<(), String> {
        // Restore the selected values and the intent together if any field is refused
        let before = self.ticked.clone();
        let all_sets = self.all_sets;
        for (field, value) in fields {
            if let Err(refusal) = self.set_json_field(ctx, field, value.clone()) {
                self.ticked = before;
                self.all_sets = all_sets;
                return Err(refusal);
            }
        }
        Ok(())
    }
}

/// Opens the Channels dialog on texture set `ts`, ticked as the set is; a Channels dialog already open keeps the input
pub(crate) fn open(app: &mut TextureCraftApp, ctx: &egui::Context, ts: usize) {
    let Some(set) = app.session.doc.project.texture_sets.get(ts) else { return };
    let dialog = ChannelsDialog::new(set, ts, app.session.mesh_id);
    let _ = app.framework_dialogs.open_unless_open_in(ctx, dialog);
}

/// Once per frame after the dialog host: closes a dialog whose set is gone, and runs one `textureSet.channels` for an
/// Apply that changes something
pub(crate) fn poll(app: &mut TextureCraftApp, ctx: &egui::Context) {
    let stale =
        app.framework_dialogs.get::<ChannelsDialog>().is_some_and(|dialog| dialog.mesh_id != app.session.mesh_id || dialog.ts >= app.session.set_count());
    if stale {
        app.framework_dialogs.cancel::<ChannelsDialog>(ctx);
    }
    let Some(DialogResult::Ok(pick)) = app.framework_dialogs.take::<ChannelsDialog>() else { return };
    if pick.mesh_id != app.session.mesh_id {
        return;
    }

    let Some(set) = app.session.doc.project.texture_sets.get(pick.ts) else { return };
    let (add, remove) = pick.edits(set);
    if add.is_empty() && remove.is_empty() {
        return;
    }
    let ids = |list: Vec<Channel>| list.into_iter().map(Channel::id).collect::<Vec<_>>();
    app.run("textureSet.channels", json!({ "ts": pick.ts, "add": ids(add), "remove": ids(remove), "allSets": pick.all_sets }));
}

/// The groups side by side, a check per channel
fn columns(ui: &mut Ui, ticked: &mut [ChannelTick]) {
    Row::new().show(ui, |ui, _| {
        for groups in COLUMNS {
            Stack::new().show(ui, |ui, _| {
                for group in groups {
                    GroupBox::new(tr(group.label()), None).show(ui, |ui, _| {
                        let channels = group.channels();
                        Row::new().show(ui, |ui, _| {
                            for (enabled, label) in [(true, "All"), (false, "None")] {
                                if Button::new(tr(label)).show(ui).clicked() {
                                    set_group(ticked, *group, enabled);
                                }
                            }
                        });
                        if *group != ChannelGroup::User {
                            for channel in channels {
                                check(ui, ticked, *channel);
                            }
                            return;
                        }

                        // The User group's many rows run in two columns
                        let (first, rest) = channels.split_at(channels.len().div_ceil(2));
                        Row::new().show(ui, |ui, _| {
                            for half in [first, rest] {
                                Stack::new().show(ui, |ui, _| {
                                    for channel in half {
                                        check(ui, ticked, *channel);
                                    }
                                });
                            }
                        });
                    });
                }
            });
        }
    });
}

/// A channel's check, and the "Not used by the shader" mark after it on a material channel the shader ignores
fn check(ui: &mut Ui, ticked: &mut [ChannelTick], channel: Channel) {
    let Some(tick) = ticked.get_mut(channel.index()) else { return };
    let unread = unread(channel);
    let toggled = Row::new()
        .id_salt(("channel", channel.id()))
        .show(ui, |ui, _| {
            let mut checkbox = Checkbox::new(Bind::given(tick.on)).label(tr(channel.label()));

            // Every set has Base color
            if channel == Channel::BaseColor {
                let reason = tr("Base color can't be removed");
                checkbox = checkbox.enabled(false).tooltip(TooltipSpec::new(reason).disabled_text(reason));
            }
            if unread {
                checkbox = checkbox.description(tr("Not used by the shader"));
            }
            let toggled = checkbox.show(ui).events.committed().copied();
            if unread {
                Icon::new(IconSpec::svg(IconId::new("ban"))).show(ui);
            }
            toggled
        })
        .inner
        .flatten();
    if let Some(value) = toggled {
        tick.set(value);
    }
}

/// A material channel the shader doesn't read. User channels are the user's own data for export: reading them is
/// never the shader's job, so they are never marked
fn unread(channel: Channel) -> bool {
    !channel.is_shaded() && !ChannelGroup::User.channels().contains(&channel)
}

/// "Apply to all Texture Sets", then the legend of the "Not used by the shader" mark
fn footer(ui: &mut Ui, all_sets: &mut bool) {
    Row::new().show(ui, |ui, _| {
        Checkbox::new(Bind::bound(&mut *all_sets)).label(tr("Apply to all Texture Sets")).show(ui);
        Icon::new(IconSpec::svg(IconId::new("ban"))).show(ui);
        Text::new(tr("Not used by the shader")).shade(Shade::Muted).show(ui);
    });
}

fn set_group(ticked: &mut [ChannelTick], group: ChannelGroup, enabled: bool) {
    for channel in group.channels() {
        if let Some(tick) = ticked.get_mut(channel.index()) {
            tick.set(enabled || *channel == Channel::BaseColor);
        }
    }
}

#[cfg(test)]
mod tests {
    use craft::ui::dialog::StackDialog;
    use serde_json::Value;
    use texturecraft_engine::core::{Channel, ChannelGroup, TextureSet};

    use super::{ChannelTick, ChannelsDialog, set_group};

    fn set() -> TextureSet {
        texturecraft_engine::sample_session(128, 64).map(|s| s.doc.project.texture_sets[0].clone()).unwrap()
    }

    #[test]
    fn apply_sends_only_what_the_ticks_changed() {
        let set = set();
        let mut manager = ChannelsDialog::new(&set, 0, 0);
        assert_eq!(manager.pick().edits(&set), (vec![], vec![]), "an untouched dialog changes nothing");

        manager.ticked[Channel::Ior.index()].set(true);
        manager.ticked[Channel::Height.index()].set(false);
        assert!(set.has_channel(Channel::Height));
        assert_eq!(manager.pick().edits(&set), (vec![Channel::Ior], vec![Channel::Height]));

        let before = manager.pick();
        let fields = [("allSets".to_owned(), Value::Bool(true)), ("user7".to_owned(), Value::Bool(true)), ("baseColor".to_owned(), Value::Bool(false))];
        assert!(manager.set_json_fields(&egui::Context::default(), &fields).is_err());
        assert_eq!(manager.pick(), before, "a refused batch restores both the draft and which choices are explicit");
    }

    #[test]
    fn apply_to_all_sets_sends_the_whole_list_but_never_removes_base_color() {
        // Another set may lack a channel this one has: only the full list makes every set match
        let set = set();
        let mut manager = ChannelsDialog::new(&set, 0, 0);
        manager.all_sets = true;
        let (add, remove) = manager.pick().edits(&set);
        assert!(set.channels.iter().all(|(c, _)| add.contains(c)));
        assert_eq!(add.len() + remove.len(), Channel::ALL.len(), "every channel is sent one way or the other");
        assert!(!remove.contains(&Channel::BaseColor) && !remove.iter().any(|c| set.has_channel(*c)));
    }

    #[test]
    fn selecting_none_for_a_group_keeps_base_color_enabled() {
        let mut ticked = vec![ChannelTick { on: true, edited: false }; Channel::ALL.len()];
        set_group(&mut ticked, ChannelGroup::Base, false);
        assert!(ticked[Channel::BaseColor.index()].on);
        assert!(ChannelGroup::Base.channels().iter().filter(|channel| **channel != Channel::BaseColor).all(|channel| !ticked[channel.index()].on));

        // A group action is explicit even when its value matches the draft
        for tick in &mut ticked {
            tick.edited = false;
        }
        set_group(&mut ticked, ChannelGroup::Base, true);
        assert!(ChannelGroup::Base.channels().iter().all(|channel| {
            let tick = ticked[channel.index()];
            tick.on && tick.edited
        }));
        assert!(!ticked[Channel::User7.index()].edited);
    }
}
