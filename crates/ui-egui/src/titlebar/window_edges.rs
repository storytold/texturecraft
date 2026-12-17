use craft_ui::contract::{Common, Component, Container, ContainerProps, Cx, Role};
use craft_ui::style::StyleCx;
use egui::Response;

use super::window_edges_style::WindowEdgesStyle;

/// An empty container mounted as the root window, so craft-ui lays its resize grips on the window's edges and corners
#[derive(craft_ui::contract::Component)]
#[component(container)]
pub(super) struct WindowEdges {
    #[common]
    pub(super) common: Common,
    #[container]
    pub(super) props: ContainerProps,
}

impl Component for WindowEdges {
    const ROLE: Role = Role::GROUP;
    type Style = WindowEdgesStyle;
    type Output = Response;

    fn style(_: &StyleCx<'_>, _: WindowEdgesStyleKey) -> WindowEdgesStyle {
        WindowEdgesStyle::default()
    }

    fn finish(self, cx: Cx<'_, Self>) -> Response {
        cx.response.clone()
    }
}

impl Container for WindowEdges {}
