//! A button on a toast that acts on what the toast says

use texturecraft_engine::StackTarget;
use texturecraft_engine::core::{LayerId, LayerKind};

use crate::TextureCraftApp;

/// What a toast's button does
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastAction {
    /// "Update": read every outdated resource file of `project` again (the desktop's "changed on disk" notice)
    UpdateResources {
        /// The project the notice is about; the button does nothing once another one is open
        project: u64,
    },
    AddPaintLayer {
        project: u64,
        fill: LayerId,
    },
}

impl ToastAction {
    pub(crate) fn for_fill_paint(app: &TextureCraftApp) -> Option<Self> {
        let session = &app.session;
        if app.ui.mode != crate::state::Mode::Painting
            || !session.project_open
            || session.quick_mask.editing
            || session.target != StackTarget::Content
            || session.painting_blocked().is_some()
        {
            return None;
        }
        let fill = session.selected_layer()?;
        let layer = session.doc.project.layer(fill).ok()?;
        matches!(layer.kind, LayerKind::Fill(_)).then_some(Self::AddPaintLayer { project: session.project_id, fill })
    }

    /// The button's text (English; translated where it is drawn)
    pub fn label(self) -> &'static str {
        match self {
            ToastAction::UpdateResources { .. } => "Update",
            ToastAction::AddPaintLayer { .. } => crate::i18n::n_("Add paint layer"),
        }
    }

    /// The button's accessible name, which says what it acts on (English; translated where it is drawn)
    pub fn accessible_name(self) -> &'static str {
        match self {
            ToastAction::UpdateResources { .. } => "Update resources",
            ToastAction::AddPaintLayer { .. } => crate::i18n::n_("Add paint layer above the selected fill"),
        }
    }

    pub(crate) fn run(self, app: &mut TextureCraftApp) {
        match self {
            ToastAction::AddPaintLayer { .. } => {
                if Self::for_fill_paint(app) == Some(self) {
                    app.run("layer.add.paint", serde_json::Value::Null);
                }
            }
            // Another project's notice is stale
            ToastAction::UpdateResources { project } if project != app.session.project_id => {}
            #[cfg(not(target_arch = "wasm32"))]
            ToastAction::UpdateResources { .. } => crate::resources_updater::update(app, None),
            // The browser has no files to read again
            #[cfg(target_arch = "wasm32")]
            ToastAction::UpdateResources { .. } => {}
        }
    }
}
