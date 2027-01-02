use std::ops::RangeInclusive;

use texturecraft_engine::Session;

/// Bake Mode's range of texture sets: the anchor a Shift pick keeps and the active set at its other end, which
/// supplies the displayed settings. Held in the Texture Sets list's view state; it lapses when the project, the mesh,
/// the set count or the active set changes another way
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BakeSetSelection {
    project_id: u64,
    mesh_id: u64,
    set_count: usize,
    anchor: usize,
    active: usize,
}

impl BakeSetSelection {
    /// A range spans visible rows. Detached sets between its endpoints remain untouched.
    pub(crate) fn assigned<'a>(session: &'a Session, range: &RangeInclusive<usize>) -> impl Iterator<Item = usize> + 'a {
        let sets = &session.doc.project.texture_sets;
        range.clone().take_while(|&index| index < sets.len()).filter(|&index| sets.get(index).is_some_and(|set| set.unused_material.is_none()))
    }

    /// `stored` while it still describes `session`
    fn current(stored: Option<Self>, session: &Session) -> Option<Self> {
        stored.filter(|selection| {
            selection.project_id == session.project_id
                && selection.mesh_id == session.mesh_id
                && selection.set_count == session.set_count()
                && selection.active == session.ts()
        })
    }

    /// The selected sets when they are more than the active one
    pub(crate) fn range(stored: Option<Self>, session: &Session) -> Option<RangeInclusive<usize>> {
        Self::current(stored, session)
            .filter(|selection| selection.anchor != selection.active)
            .map(|selection| selection.anchor.min(selection.active)..=selection.anchor.max(selection.active))
    }

    /// The fixed end of the range, or the active set without one
    pub(crate) fn anchor(stored: Option<Self>, session: &Session) -> usize {
        Self::current(stored, session).map_or_else(|| session.ts(), |selection| selection.anchor)
    }

    /// Makes `active` the active set and the sets from `anchor` to it the selection
    pub(crate) fn select(app: &mut crate::TextureCraftApp, anchor: usize, active: usize) {
        if app.run("textureSet.select", serde_json::json!({ "ts": active })).is_none() {
            return;
        }

        let session = &app.session;
        let selection = Self { project_id: session.project_id, mesh_id: session.mesh_id, set_count: session.set_count(), anchor, active };
        app.ui.texture_sets.bake_selection = Some(selection);
    }
}

#[test]
fn assigned_ignores_range_endpoints_left_after_a_set_was_removed() {
    let session = texturecraft_engine::Session::new_project("Plane", texturecraft_engine::geom::primitives::plane(1.0, 1), "builtin:plane", None, 128).unwrap();
    let count = session.set_count();
    assert_eq!(BakeSetSelection::assigned(&session, &(count - 1..=count)).collect::<Vec<_>>(), [count - 1]);
    assert!(BakeSetSelection::assigned(&session, &(count..=count)).next().is_none());
}
