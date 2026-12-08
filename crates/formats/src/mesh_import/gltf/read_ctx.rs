/// The parsed scene and how much of it a read extracts.
pub(super) struct ReadCtx<'a> {
    pub(super) scene: &'a craft_mesh::Scene,
    pub(super) images: super::super::MaterialImages,
}
