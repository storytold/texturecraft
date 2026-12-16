use std::sync::{Arc, Weak};

use egui::{Color32, ColorImage, Id, Mesh, Painter, Pos2, Stroke, TextureHandle, TextureOptions, pos2, vec2};
use serde::{Deserialize, Serialize};
use texturecraft_engine::compose::ImageRes;
use texturecraft_engine::paint::{BrushSettings, Shape, Stamp};

use crate::TextureCraftApp;
use crate::i18n::n_;
use crate::theme::Tokens;

/// The painting cursor drawn in the UV and 3D views.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BrushCursor {
    FullStamp,
    Crosshair,
    #[default]
    #[serde(other)]
    Outline,
}

impl BrushCursor {
    pub(crate) const ALL: [Self; 3] = [Self::FullStamp, Self::Outline, Self::Crosshair];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::FullStamp => n_("Full Stamp"),
            Self::Outline => n_("Outline"),
            Self::Crosshair => n_("Crosshair"),
        }
    }
}

const STAMP_TEXTURE_SIDE: usize = 96;
const STAMP_OPACITY: f32 = 0.75;
const CROSSHAIR_REACH: f32 = 7.0;
const CROSSHAIR_OUTER_WIDTH: f32 = 3.0;
const CROSSHAIR_INNER_WIDTH: f32 = 1.0;

struct StampTexture {
    brush: BrushSettings,
    image: Option<Weak<ImageRes>>,
    texture: TextureHandle,
}

impl StampTexture {
    fn matches(&self, brush: &BrushSettings, image: Option<&Arc<ImageRes>>) -> bool {
        self.brush.alpha == brush.alpha
            && self.brush.alpha_library == brush.alpha_library
            && self.brush.alpha_library_params == brush.alpha_library_params
            && self.brush.alpha_params == brush.alpha_params
            && self.brush.hardness == brush.hardness
            && self.image.as_ref().map(Weak::as_ptr) == image.map(Arc::as_ptr)
    }

    fn get(app: &TextureCraftApp, painter: &Painter) -> TextureHandle {
        let ctx = painter.ctx();
        let id = Id::unique("brush_cursor_stamp");
        let brush = &app.session.tool.brush;
        let image = brush.alpha_image.as_ref().and_then(|name| app.session.images.get(name));
        if let Some(cached) = ctx.data(|data| data.get_temp::<Arc<Self>>(id)).filter(|cached| cached.matches(brush, image)) {
            return cached.texture.clone();
        }

        let texture = ctx.load_texture("brush_cursor_stamp", stamp_image(brush, image.map(Arc::as_ref)), TextureOptions::LINEAR);
        let cached = Self { brush: brush.clone(), image: image.map(Arc::downgrade), texture: texture.clone() };
        ctx.data_mut(|data| data.insert_temp(id, Arc::new(cached)));
        texture
    }
}

fn stamp_image(brush: &BrushSettings, image: Option<&ImageRes>) -> ColorImage {
    let library = if image.is_none() { brush.library_alpha_image() } else { None };
    let radius = STAMP_TEXTURE_SIDE as f32 * 0.5 / Stamp::PLANAR_RADIUS_SCALE;
    let shape = Shape::new(brush.alpha, image, library.as_deref(), brush.alpha_params).at_radius(radius);
    let local = |pixel| (2.0 * (pixel as f32 + 0.5) / STAMP_TEXTURE_SIDE as f32 - 1.0) * Stamp::PLANAR_RADIUS_SCALE;
    let pixels = (0..STAMP_TEXTURE_SIDE * STAMP_TEXTURE_SIDE)
        .map(|index| {
            let alpha = shape.sample(local(index % STAMP_TEXTURE_SIDE), -local(index / STAMP_TEXTURE_SIDE), brush.hardness, 0);
            Color32::from_white_alpha((alpha * f32::from(u8::MAX)).round() as u8)
        })
        .collect();
    ColorImage::new([STAMP_TEXTURE_SIDE; 2], pixels)
}

pub(crate) fn crosshair(painter: &Painter, center: Pos2) {
    let axes = [vec2(CROSSHAIR_REACH, 0.0), vec2(0.0, CROSSHAIR_REACH)];
    for stroke in [Stroke::new(CROSSHAIR_OUTER_WIDTH, Color32::BLACK), Stroke::new(CROSSHAIR_INNER_WIDTH, Color32::WHITE)] {
        for axis in axes {
            painter.line_segment([center - axis, center + axis], stroke);
        }
    }
}

/// Map the real brush coverage onto a cursor plane. Split the plane at its centre so perspective
/// does not pull the middle of the stamp off the point under the pointer.
pub(crate) fn full_stamp(app: &TextureCraftApp, painter: &Painter, project: impl Fn(f32, f32) -> Option<Pos2>) {
    const GRID_SIDE: usize = 3;
    let texture = StampTexture::get(app, painter);
    let tint = Tokens::get(painter.ctx()).accent.gamma_multiply(STAMP_OPACITY);
    let mut mesh = Mesh::with_texture(texture.id());
    let vertices: [Option<egui::epaint::Vertex>; GRID_SIDE * GRID_SIDE] = std::array::from_fn(|index| {
        let u = (index % GRID_SIDE) as f32 * 0.5;
        let v = (index / GRID_SIDE) as f32 * 0.5;
        let pos = project((2.0 * u - 1.0) * Stamp::PLANAR_RADIUS_SCALE, (1.0 - 2.0 * v) * Stamp::PLANAR_RADIUS_SCALE)?;
        Some(egui::epaint::Vertex { pos, uv: pos2(u, v), color: tint })
    });
    for y in 0..GRID_SIDE - 1 {
        for x in 0..GRID_SIDE - 1 {
            let top = y * GRID_SIDE + x;
            let [Some(top_left), Some(top_right), Some(bottom_left), Some(bottom_right)] =
                [vertices[top], vertices[top + 1], vertices[top + GRID_SIDE], vertices[top + GRID_SIDE + 1]]
            else {
                continue;
            };
            let start = mesh.vertices.len() as u32;
            mesh.vertices.extend([top_left, top_right, bottom_right, bottom_left]);
            mesh.indices.extend([start, start + 1, start + 2, start, start + 2, start + 3]);
        }
    }
    if !mesh.indices.is_empty() {
        painter.add(egui::Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_full_stamp_samples_the_imported_alpha_and_its_rotation() {
        let image = ImageRes::new(8, 8, (0..64).map(|index| [1.0, 1.0, 1.0, if index % 8 < 4 { 1.0 } else { 0.0 }]).collect(), false);
        let mut brush = BrushSettings::default();
        let alpha_at = |picture: &ColorImage, x: usize| picture.pixels[STAMP_TEXTURE_SIDE * (STAMP_TEXTURE_SIDE / 2) + x].a();

        let upright = stamp_image(&brush, Some(&image));
        let left = STAMP_TEXTURE_SIDE / 4;
        let right = 3 * left;
        assert!(alpha_at(&upright, left) > 200 && alpha_at(&upright, right) == 0);

        brush.alpha_params.rotation = 180.0;
        let turned = stamp_image(&brush, Some(&image));
        assert!(alpha_at(&turned, left) == 0 && alpha_at(&turned, right) > 200);
    }

    #[test]
    fn the_full_stamp_keeps_the_corners_of_a_rotated_square() {
        let brush = BrushSettings {
            alpha: texturecraft_engine::paint::BrushAlpha::Square,
            alpha_params: texturecraft_engine::paint::AlphaParams { rotation: 45.0, ..Default::default() },
            hardness: 1.0,
            ..BrushSettings::default()
        };
        let image = stamp_image(&brush, None);
        let outside_unturned = STAMP_TEXTURE_SIDE * (STAMP_TEXTURE_SIDE / 2) + 9 * STAMP_TEXTURE_SIDE / 10;
        assert!(image.pixels[outside_unturned].a() > 200);
    }
}
