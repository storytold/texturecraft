/// How this start picks its graphics API
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Start {
    /// The default API, watched: a crash before the first frame starts TextureCraft again on OpenGL
    Watched,
    /// OpenGL, because a start of this build crashed on the default API; watched to report a crash
    OpenGl,
    /// As chosen, unwatched: `--gpu`, `--power-pref` or a `WGPU_*` choice, `--control`, no settings folder, or no OpenGL (macOS)
    AsChosen,
}
