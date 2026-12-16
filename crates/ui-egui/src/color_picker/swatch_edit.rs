/// The two palettes shown in the colour window.
#[derive(Clone, Copy, Default)]
pub(crate) struct Swatches<'a> {
    pub project: &'a [[f32; 3]],
    pub shared: &'a [[f32; 3]],
}

impl crate::TextureCraftApp {
    pub(crate) fn swatches(&self) -> Swatches<'_> {
        Swatches { project: &self.session.doc.project.swatches, shared: &self.ui.shared_swatches }
    }
}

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
