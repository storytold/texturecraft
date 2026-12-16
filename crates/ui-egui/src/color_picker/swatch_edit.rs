/// A change to one of the picker's palettes
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SwatchEdit {
    /// The + chip: keep the picker's colour (linear) as a swatch
    Add([f32; 3]),
    /// A swatch's Remove (its right-click menu), by index
    Remove(usize),
    AddShared([f32; 3]),
    RemoveShared(usize),
}
