//! How a text image resource is drawn: its words, font and layout; the project keeps these and a PNG of the current drawing

use serde::{Deserialize, Serialize};

/// The settings a text resource was drawn with
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextSettings {
    /// The words, lines split at `\n`
    pub text: String,
    /// The font family; none picks a common sans-serif
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(default)]
    pub size: TextSize,
    /// Linear RGB of the letters
    #[serde(default = "white")]
    pub color: [f32; 3],
    #[serde(default)]
    pub align: TextAlign,
    #[serde(default)]
    pub valign: TextVAlign,
    /// Added between letters, in ems; below 0 draws them closer
    #[serde(default)]
    pub letter_spacing: f32,
    /// Added to the font's distance between lines, in ems; below 0 draws them closer
    #[serde(default)]
    pub line_spacing: f32,
    /// Moves the text right and down, in pixels of the image
    #[serde(default)]
    pub offset: [f32; 2],
    /// Linear RGB behind the text
    #[serde(default)]
    pub background: [f32; 3],
    /// 0 draws no background
    #[serde(default)]
    pub background_opacity: f32,
    #[serde(default)]
    pub resolution: TextResolution,
}

fn white() -> [f32; 3] {
    [1.0; 3]
}

impl TextSettings {
    /// `text` in the default font, size and layout, white on nothing
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            font: None,
            style: None,
            size: TextSize::default(),
            color: white(),
            align: TextAlign::default(),
            valign: TextVAlign::default(),
            letter_spacing: 0.0,
            line_spacing: 0.0,
            offset: [0.0; 2],
            background: [0.0; 3],
            background_opacity: 0.0,
            resolution: TextResolution::default(),
        }
    }
}

/// The size of the letters, in texels per em
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextSize {
    /// As large as fits a chosen resolution; the default size when the image follows the text
    Auto,
    TexelsPerEm(f32),
}

/// The size text is drawn at when nothing else sets it, in texels per em
pub const DEFAULT_TEXELS_PER_EM: f32 = 256.0;

impl Default for TextSize {
    fn default() -> Self {
        Self::TexelsPerEm(DEFAULT_TEXELS_PER_EM)
    }
}

/// Where the lines sit across the image, and against each other
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextAlign {
    Left,
    #[default]
    Center,
    Right,
}

/// Where the text sits down the image
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextVAlign {
    Top,
    #[default]
    Middle,
    Bottom,
}

/// The image's size
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextResolution {
    /// Just around the text
    #[default]
    Auto,
    /// Width and height in pixels
    Pixels([u32; 2]),
}
