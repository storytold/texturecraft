//! The Texture Sets list's view state: what the list shows and what is under way in it, for one project and mesh

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use texturecraft_engine::core::TextureSet;

use crate::bake_mode::BakeSetSelection;
use crate::texture_set_list::DescriptionMode;

/// The Texture Sets list's view state for one owner, a project id and its mesh id: a state kept for one document
/// must not name sets of another, whose indices mean other sets.
///
/// Document-specific fields reset when the owner changes; descriptions and column visibility are list preferences
/// and stay.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextureSetView {
    /// The project id and mesh id the state belongs to
    owner: (u64, u64),
    /// Which rows show their description line
    pub(crate) descriptions: DescriptionMode,
    /// Whether the set and tile resolution fields are hidden in the list
    pub(crate) hide_size: bool,
    /// Whether the shader field is hidden in the list
    pub(crate) hide_shader: bool,
    /// The sets whose UV tiles are folded away
    pub(crate) folded: BTreeSet<usize>,
    /// The picked UV tile, as its set and UDIM
    pub(crate) tile: Option<(usize, u32)>,
    /// The set whose description is being edited in place
    pub(crate) editing: Option<usize>,
    /// The description field takes the key focus in the next pass it shows: set by the menu's Edit description
    /// (L-146 #63, a request at the pick), cleared once a pass has read it.
    #[serde(skip)]
    pub(crate) focus_editor: bool,
    /// Bake Mode's Shift range of sets, read through [`BakeSetSelection::range`]
    #[serde(skip)]
    pub(crate) bake_selection: Option<BakeSetSelection>,
}

impl TextureSetView {
    /// The state for `owner`: the same state while the owner stays, a fresh one (keeping `descriptions`) once it changes
    pub(crate) fn for_owner(&mut self, owner: (u64, u64)) -> &mut Self {
        if self.owner != owner {
            *self = TextureSetView {
                owner,
                descriptions: self.descriptions,
                hide_size: self.hide_size,
                hide_shader: self.hide_shader,
                ..TextureSetView::default()
            };
        }
        self
    }

    /// The picked UV tile of set `ts` of `owner`, while `set` (set `ts`) still has that tile
    pub(crate) fn tile_of(&self, owner: (u64, u64), ts: usize, set: &TextureSet) -> Option<u32> {
        self.tile.filter(|(picked, udim)| self.owner == owner && *picked == ts && set.uv_tiles.contains(udim)).map(|(_, udim)| udim)
    }
}

#[cfg(test)]
mod tests {
    use super::TextureSetView;

    #[test]
    fn list_column_choices_survive_owner_changes_while_document_rows_reset() {
        let mut view = TextureSetView::default();
        view.for_owner((1, 2));
        view.hide_size = true;
        view.hide_shader = true;
        view.folded.insert(2);
        view.for_owner((3, 4));
        assert!(view.hide_size && view.hide_shader);
        assert!(view.folded.is_empty(), "folded set indices belong to the previous document");
    }
}
