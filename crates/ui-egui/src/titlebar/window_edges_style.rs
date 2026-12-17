use craft_ui::style::ComponentStyle;

/// The style of the window's empty edge container: it draws nothing
#[derive(Clone, Debug, Default, PartialEq, ComponentStyle)]
pub(super) struct WindowEdgesStyle {
    #[style(metrics)]
    metrics: craft_behavior::Metrics,
}
