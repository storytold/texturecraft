use std::ops::RangeInclusive;

use texturecraft_engine::Session;

/// Bake Mode's range anchor. The active set is the range's other end and supplies the displayed settings
#[derive(Clone, Copy)]
pub(super) struct BakeSetSelection {
    project: u64,
    mesh: u64,
    set_count: usize,
    anchor: usize,
    active: usize,
}

impl BakeSetSelection {
    fn id() -> egui::Id {
        egui::Id::unique("bake_texture_set_selection")
    }

    fn current(ctx: &egui::Context, session: &Session) -> Option<Self> {
        let selection = ctx.data(|data| data.get_temp::<Self>(Self::id()))?;
        let valid = {
            selection.project == session.project_id
                && selection.mesh == session.mesh_id
                && selection.set_count == session.set_count()
                && selection.active == session.ts()
        };
        if !valid {
            ctx.data_mut(|data| data.remove::<Self>(Self::id()));
        }
        valid.then_some(selection)
    }

    pub(super) fn range(ctx: &egui::Context, session: &Session) -> Option<RangeInclusive<usize>> {
        Self::current(ctx, session)
            .filter(|selection| selection.anchor != selection.active)
            .map(|selection| selection.anchor.min(selection.active)..=selection.anchor.max(selection.active))
    }

    pub(super) fn select(app: &mut crate::TextureCraftApp, ctx: &egui::Context, active: usize, extend: bool) {
        let session = &app.session;
        let anchor = if extend { Self::current(ctx, session).map_or_else(|| session.ts(), |selection| selection.anchor) } else { active };
        let selection = Self { project: session.project_id, mesh: session.mesh_id, set_count: session.set_count(), anchor, active };
        if app.run("textureSet.select", serde_json::json!({ "ts": active })).is_some() {
            ctx.data_mut(|data| data.insert_temp(Self::id(), selection));
        }
    }
}
