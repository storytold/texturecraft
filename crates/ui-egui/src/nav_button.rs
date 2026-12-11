use craft::behavior::IconId;

use crate::i18n::n_;
use crate::nav_view::NavView;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NavButton {
    Orbit,
    Pan,
    Zoom,
}

impl NavButton {
    /// The button's icon in the framework's icon catalog
    pub(crate) fn icon(self) -> IconId {
        match self {
            NavButton::Orbit => IconId::new("rotate_cw"),
            NavButton::Pan => IconId::new("hand"),
            NavButton::Zoom => IconId::new("search"),
        }
    }

    pub(crate) fn tooltip(self, view: NavView) -> &'static str {
        match (self, view) {
            (NavButton::Orbit, _) => n_("Orbit: press and drag to turn the view around the model"),
            (NavButton::Pan, _) => n_("Pan: press and drag to move the view"),
            (NavButton::Zoom, NavView::Scene) => n_("Zoom: press and drag up to move closer, down to move away"),
            (NavButton::Zoom, NavView::Uv) => n_("Zoom: press and drag up to zoom in, down to zoom out"),
        }
    }
}
