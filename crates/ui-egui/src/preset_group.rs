//! One kind of saved preset as the Assets panel lists it

use texturecraft_engine::brush_preset_cmds::PresetKind;

/// One kind of saved preset on the shelf: its kind, header, row icon and the row's hover texts (use, delete, rename)
pub(crate) struct PresetGroup {
    pub(crate) kind: PresetKind,
    pub(crate) header: &'static str,
    pub(crate) icon: &'static str,
    pub(crate) texts: [&'static str; 3],
}
