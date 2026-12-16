/// The two palettes shown in the colour window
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
