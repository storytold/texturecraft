use texturecraft_render::trace::TraceEffects;

pub(super) enum FrameError {
    Resolve(TraceEffects, String),
}

impl FrameError {
    pub(super) fn resolving(effects: TraceEffects, error: String) -> Self {
        Self::Resolve(effects, error)
    }
}
