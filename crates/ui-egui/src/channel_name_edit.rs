//! In-progress inline rename of a user channel in Texture Set Settings

use texturecraft_engine::core::Channel;

/// The user channel name being edited in place, scoped to its project, mesh and texture set
#[derive(Clone, Debug)]
pub(crate) struct ChannelNameEdit {
    owner: (u64, u64),
    ts: usize,
    pub(crate) channel: Channel,
    pub(crate) text: String,
    pub(crate) needs_focus: bool,
}

impl ChannelNameEdit {
    fn id() -> egui::Id {
        egui::Id::unique("tss_channel_name_edit")
    }

    pub(crate) fn start(owner: (u64, u64), ts: usize, channel: Channel, text: String) -> Self {
        ChannelNameEdit { owner, ts, channel, text, needs_focus: true }
    }

    /// Active edit for `owner` and `ts`; drops any edit belonging to another project, mesh or set
    pub(crate) fn load(ctx: &egui::Context, owner: (u64, u64), ts: usize) -> Option<Self> {
        let edit = ctx.data(|data| data.get_temp::<Option<Self>>(Self::id())).flatten()?;
        if edit.owner == owner && edit.ts == ts {
            return Some(edit);
        }

        ctx.data_mut(|data| data.remove::<Option<Self>>(Self::id()));
        None
    }

    pub(crate) fn save(ctx: &egui::Context, edit: Option<Self>) {
        ctx.data_mut(|data| match edit {
            Some(edit) => {
                data.insert_temp(Self::id(), Some(edit));
            }
            None => {
                data.remove::<Option<Self>>(Self::id());
            }
        });
    }
}
