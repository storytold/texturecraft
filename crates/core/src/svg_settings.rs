//! How an SVG image resource is drawn: its resolution, the part of the drawing kept and the element drawn; the project keeps the SVG file itself and a PNG of the current drawing

use serde::{Deserialize, Serialize};

/// The settings an SVG resource was drawn with
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SvgSettings {
    #[serde(default)]
    pub resolution: SvgResolution,
    #[serde(default)]
    pub crop: SvgCrop,
    /// One top-level element drawn alone; none draws the whole drawing
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<SvgElement>,
}

/// The size of the longer side of the drawing, in pixels
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SvgResolution {
    /// The largest texture set of the project
    #[default]
    Auto,
    /// The size the file gives
    File,
    Pixels(u32),
}

/// The part of the drawing kept
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SvgCrop {
    /// The file's page
    #[default]
    Page,
    /// The box around what is drawn
    Bounds,
    /// The box around what is drawn, made square around its centre
    Square,
    /// An area of the page: x, y, width, height in the file's units
    Area([f32; 4]),
}

/// A top-level element of the drawing: its place among the top-level elements and its class, so a file whose elements moved draws the whole drawing instead of the wrong one
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SvgElement {
    pub index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
}
