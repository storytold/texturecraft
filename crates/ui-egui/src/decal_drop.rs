//! A shelf image dropped on the 3D view waits for a menu pick at the drop point: a mask, or a channel of the texture set under it

use craft::ui::contract::overlay::Anchor;
use craft::ui::contract::{Bind, Entry, Trigger};
use craft::ui::menu::Menu;
use egui::{Pos2, Response, Ui, Vec2};
use serde_json::json;
use texturecraft_engine::geom::OrbitCamera;

use crate::TextureCraftApp;
use crate::i18n::tr;
use crate::shelf::Asset;

/// What the menu offers besides the texture set's channels: a new fill layer masked by the image
const MASK_CHOICE: &str = "mask";

/// An image or procedural pattern dropped on the 3D view, placed as a decal once the menu at the drop point is picked
#[derive(Clone, Debug, PartialEq)]
pub struct DecalDrop {
    /// The image or procedural pattern being placed
    pub asset: Asset,
    /// The texture set under the drop point
    pub texture_set: usize,
    /// The drop point in view pixels
    pub view_position: Vec2,
    /// The 3D view's size in pixels
    pub view_size: Vec2,
    /// The mesh under the drop point
    pub mesh_id: u64,
    /// The camera used to pick the drop point
    pub camera: OrbitCamera,
    /// The drop point on screen, where the menu opens
    pub screen_position: Pos2,
}

/// Paint the default decal frame under a shelf drag, clipped to the 3D view.
pub(crate) fn show_decal_footprint(app: &TextureCraftApp, ui: &Ui, response: &Response, asset: &Asset) -> bool {
    let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) else { return false };
    let rect = response.rect;
    let point = pointer - rect.min;
    let size = rect.size();
    let point = texturecraft_engine::geom::glam::Vec2::new(point.x, point.y);
    let size = texturecraft_engine::geom::glam::Vec2::new(size.x, size.y);
    let frame = match asset {
        Asset::Texture(image) => texturecraft_engine::decal_cmds::preview_decal(&app.session, image, point, size),
        Asset::Procedural(_) => texturecraft_engine::decal_cmds::preview_procedural_decal(&app.session, point, size),
        _ => None,
    };
    let Some(frame) = frame else { return false };
    let Some(corners) = texturecraft_engine::compose::pattern::decal_corners(&frame) else { return true };
    let [a, b, c, d] = corners.map(|corner| crate::viewport::project(app, rect, corner).filter(|position| position.x.is_finite() && position.y.is_finite()));
    use craft::ui::primitives::{Draw, DrawEnv, PaintRecord};
    use craft::ui::style::StyleCx;
    use std::cell::RefCell;

    let record = RefCell::new(PaintRecord::default());
    StyleCx::with_root(ui.ctx(), |style| {
        let draw =
            Draw::new(ui.painter(), &record, DrawEnv { tokens: style.tokens, direction: style.direction, ink: style.surface_ink, mark: Default::default() });
        draw.clipped(rect.intersect(ui.clip_rect()), |draw| {
            if let (Some(a), Some(b), Some(c), Some(d)) = (a, b, c, d) {
                crate::frame_gizmo::dashed_outline(draw, style, &[a, b, c, d, a]);
            } else {
                for &[from, to] in [a, b, c, d, a].array_windows() {
                    if let (Some(from), Some(to)) = (from, to) {
                        crate::frame_gizmo::dashed_outline(draw, style, &[from, to]);
                    }
                }
            }
        });
    });
    true
}

/// Shows the waiting drop's menu (`app.decal_drop`) over the 3D view `canvas`. A pick places the decal; Escape, a press
/// outside, or a change of mesh or camera drops it, so saved view pixels still describe the previewed surface.
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut Ui, canvas: &Response) {
    let Some(drop) = app.decal_drop.clone() else { return };
    if drop.mesh_id != app.session.mesh_id || drop.camera != app.session.camera {
        app.decal_drop = None;
        return;
    }

    let channels = app.session.doc.project.texture_set(drop.texture_set).map(|set| set.channel_list()).unwrap_or_default();
    let mut entries = vec![Entry::new(MASK_CHOICE, tr("Mask").to_owned()), Entry::separator()];
    entries.extend(channels.into_iter().map(|channel| Entry::new(channel.id(), tr(channel.label()).to_owned())));

    let mut open = true;
    let picked = Menu::new(tr("Decal channel").to_owned())
        .open(Bind::bound(&mut open))
        .opened_by(canvas, Trigger::Manual)
        .anchor(Anchor::Point(drop.screen_position))
        .pick(ui, &entries)
        .picked;

    // The menu writes `false` through its binding for every way it closes
    if picked.is_some() || !open {
        app.decal_drop = None;
    }
    let Some(channel) = picked else { return };

    let mut params = json!({
        "channel": channel,
        "texture_set": drop.texture_set,
        "x": drop.view_position.x,
        "y": drop.view_position.y,
        "viewport": [drop.view_size.x, drop.view_size.y],
    });
    match drop.asset {
        Asset::Texture(image) => params["image"] = json!(image),
        Asset::Procedural(kind) => params["procedural"] = json!(kind.label()),
        _ => return,
    }
    app.run("layer.add.decal", params);
}
