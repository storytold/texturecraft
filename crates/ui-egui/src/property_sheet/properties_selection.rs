use texturecraft_engine::StackTarget;
use texturecraft_engine::core::LayerId;

/// Which Properties page owns a scroll position
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PropertiesSelection {
    Empty,
    PolygonFill,
    GeometryMask,
    Layer(LayerId, StackTarget),
}
