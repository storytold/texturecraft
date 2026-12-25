use texturecraft_core::{BlendMode, Channel, Layer, Project};

use crate::Result;
use crate::materials::{Builder, Sources, rgb, u};

/// What a material is made of, read from its name. It decides the wear layers above the textures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialKind {
    Snow,
    PreciousMetal,
    Masonry,
    Plaster,
    Metal,
    Bark,
    Wood,
    Leather,
    Fabric,
    Paper,
    Plant,
    Ground,
    Stone,
    Liquid,
    Organic,
    /// No word of the name or its folders is known
    General,
}

/// Each kind's words. Where a name holds words of several kinds the first kind here wins: roof tiles with snow are listed by
/// [`MaterialKind::of`] before `with`, and a `stone brick wall` is masonry.
const WORDS: [(MaterialKind, &str); 15] = [
    (MaterialKind::Snow, "snow ice icy frost frozen"),
    (MaterialKind::PreciousMetal, "gold golden silver brass bronze copper coin coins treasure chrome"),
    (
        MaterialKind::Masonry,
        "brick bricks cobble cobblestone cobblestones paving pavement masonry tile tiles tiled mosaic porcelain ceramic ceramics terracotta shingle shingles",
    ),
    (MaterialKind::Plaster, "plaster stucco concrete cement mortar daub limewash whitewash"),
    (MaterialKind::Metal, "metal metals iron steel rust rusty rusted tin lead aluminium aluminum industrial scifi chainmail armor armour"),
    (MaterialKind::Bark, "bark trunk"),
    (MaterialKind::Wood, "wood wooden plank planks oak pine walnut birch ash timber parquet lumber barrel crate log logs thatch"),
    (MaterialKind::Leather, "leather hide suede"),
    (MaterialKind::Fabric, "fabric fabrics textile textiles cloth linen wool cotton silk velvet canvas burlap bandage rope carpet rug denim knit"),
    (MaterialKind::Paper, "paper parchment cardboard book scroll"),
    (MaterialKind::Plant, "grass moss leaf leaves foliage plant plants hay straw ivy fern"),
    (MaterialKind::Ground, "ground dirt soil mud sand gravel earth clay path forest terrain"),
    (MaterialKind::Stone, "stone stones rock rocks cliff cliffs granite marble slate boulder cave limestone sandstone"),
    (MaterialKind::Liquid, "water lava ocean sea"),
    (MaterialKind::Organic, "organic skin flesh scales bone fur meat"),
];

/// A wear layer above the textures: a uniform fill behind one of the smart masks
struct Wear {
    name: &'static str,
    /// Linear
    color: [f32; 3],
    roughness: f32,
    /// None leaves the textures' own metallic
    metallic: Option<f32>,
    mode: BlendMode,
    opacity: f32,
    /// A smart mask id
    mask: &'static str,
    /// Hidden wear changes the look of the textures, so it waits for the user to show it
    visible: bool,
}

/// Wear that follows the mesh's crevices or edges, so the textures keep their look
const fn shown(name: &'static str, color: [f32; 3], roughness: f32, mode: BlendMode, opacity: f32, mask: &'static str) -> Wear {
    Wear { name, color, roughness, metallic: None, mode, opacity, mask, visible: true }
}

/// Wear that covers part of the surface
const fn hidden(name: &'static str, color: [f32; 3], roughness: f32, mode: BlendMode, opacity: f32, mask: &'static str) -> Wear {
    Wear { visible: false, ..shown(name, color, roughness, mode, opacity, mask) }
}

const DIRT: Wear = shown("Dirt", [0.014, 0.009, 0.005], 0.92, BlendMode::Multiply, 0.55, "dirt_cavities");
const DUST: Wear = hidden("Dust", [0.39, 0.33, 0.25], 0.95, BlendMode::Normal, 0.5, "dust_top");
const SOOT: Wear = hidden("Soot", [0.004, 0.0035, 0.003], 0.95, BlendMode::Normal, 0.8, "grunge");
const MOSS: Wear = hidden("Moss", [0.047, 0.069, 0.013], 0.95, BlendMode::Normal, 0.8, "moss_top");
const DAMP: Wear = hidden("Damp", [0.023, 0.014, 0.01], 0.35, BlendMode::Multiply, 0.55, "ground_dirt");
const STAINS: Wear = hidden("Water stains", [0.042, 0.023, 0.01], 0.85, BlendMode::Multiply, 0.5, "water_stains");

/// Edges rubbed to a lighter `color`
const fn edges(name: &'static str, color: [f32; 3], roughness: f32, opacity: f32) -> Wear {
    shown(name, color, roughness, BlendMode::Normal, opacity, "edge_wear")
}

impl MaterialKind {
    /// The kind `words` (a material's own, lower case) names, else the innermost of its `folders` that names one
    pub(super) fn of(words: &[String], folders: &[Vec<String>]) -> MaterialKind {
        std::iter::once(words).chain(folders.iter().rev().map(Vec::as_slice)).find_map(Self::named_by).unwrap_or(MaterialKind::General)
    }

    fn named_by(words: &[String]) -> Option<MaterialKind> {
        let first_of = |words: &[String]| {
            // Wooden roof tiles are wood, though tiles come before it
            let kinds = || words.iter().filter_map(|word| WORDS.iter().position(|(_, known)| known.split(' ').any(|known| known == word)));
            let wood = WORDS.iter().position(|(kind, _)| *kind == MaterialKind::Wood);
            if kinds().any(|kind| Some(kind) == wood) && kinds().any(|kind| WORDS[kind].0 == MaterialKind::Masonry) {
                return Some(MaterialKind::Wood);
            }
            kinds().min().map(|kind| WORDS[kind].0)
        };

        // Roof tiles with snow are tiles
        let main = words.iter().position(|word| word == "with").unwrap_or(words.len());
        first_of(&words[..main]).or_else(|| first_of(words))
    }

    /// The kind's name in command replies
    pub fn id(self) -> &'static str {
        match self {
            MaterialKind::Snow => "snow",
            MaterialKind::PreciousMetal => "preciousMetal",
            MaterialKind::Masonry => "masonry",
            MaterialKind::Plaster => "plaster",
            MaterialKind::Metal => "metal",
            MaterialKind::Bark => "bark",
            MaterialKind::Wood => "wood",
            MaterialKind::Leather => "leather",
            MaterialKind::Fabric => "fabric",
            MaterialKind::Paper => "paper",
            MaterialKind::Plant => "plant",
            MaterialKind::Ground => "ground",
            MaterialKind::Stone => "stone",
            MaterialKind::Liquid => "liquid",
            MaterialKind::Organic => "organic",
            MaterialKind::General => "general",
        }
    }

    fn wear_table(self) -> Vec<Wear> {
        match self {
            MaterialKind::Wood => vec![DIRT, edges("Worn edges", [0.434, 0.254, 0.107], 0.75, 0.5), STAINS, SOOT, DUST],
            MaterialKind::Metal => vec![
                Wear { metallic: Some(0.0), ..hidden("Rust", [0.147, 0.032, 0.008], 0.92, BlendMode::Normal, 0.9, "rust_leaks") },
                DIRT,
                Wear { metallic: Some(1.0), ..edges("Bare metal edges", [0.485, 0.468, 0.434], 0.3, 0.7) },
                SOOT,
                DUST,
            ],
            MaterialKind::PreciousMetal => vec![
                shown("Tarnish", [0.024, 0.015, 0.009], 0.7, BlendMode::Multiply, 0.5, "dirt_cavities"),
                shown("Polished edges", [1.0, 0.905, 0.716], 0.2, BlendMode::Overlay, 0.4, "edge_wear"),
                DUST,
            ],
            MaterialKind::Stone | MaterialKind::Masonry => vec![DIRT, edges("Chipped edges", [0.462, 0.42, 0.359], 0.85, 0.4), MOSS, DAMP, SOOT],
            MaterialKind::Plaster => vec![DIRT, edges("Chipped edges", [0.552, 0.485, 0.381], 0.9, 0.4), DAMP, STAINS, SOOT],
            MaterialKind::Fabric => vec![DIRT, edges("Faded edges", [0.578, 0.509, 0.381], 0.95, 0.35), STAINS, DUST],
            MaterialKind::Leather => vec![DIRT, edges("Scuffed edges", [0.397, 0.212, 0.091], 0.7, 0.45), STAINS, DUST],
            MaterialKind::Paper => {
                vec![shown("Yellowed edges", [0.254, 0.144, 0.042], 0.9, BlendMode::Multiply, 0.45, "edge_wear"), STAINS, DUST]
            }
            MaterialKind::Bark => vec![DIRT, MOSS, DAMP],
            MaterialKind::Ground => vec![DIRT, DAMP, MOSS],
            MaterialKind::Plant => {
                vec![DIRT, hidden("Dry patches", [0.254, 0.195, 0.042], 0.9, BlendMode::Normal, 0.4, "grunge"), DAMP]
            }
            MaterialKind::Snow => vec![hidden("Dirty snow", [0.102, 0.08, 0.065], 0.8, BlendMode::Multiply, 0.4, "ground_dirt"), DAMP],
            MaterialKind::Liquid | MaterialKind::Organic => vec![Wear { visible: false, ..DIRT }, DAMP],
            MaterialKind::General => vec![DIRT, DUST, STAINS],
        }
    }

    /// The kind's wear as masked fill layers (bottom → top) on a texture set with `channels`
    pub(super) fn wear(self, project: &mut Project, channels: &[Channel]) -> Result<Vec<Layer>> {
        let mut builder = Builder { p: project, channels: channels.to_vec() };
        self.wear_table()
            .into_iter()
            .map(|wear| {
                let mut sources: Sources = vec![(Channel::BaseColor, rgb(wear.color)), (Channel::Roughness, u(wear.roughness))];
                sources.extend(wear.metallic.map(|metallic| (Channel::Metallic, u(metallic))));

                let mut layer = builder.preset(wear.name, sources, wear.mask, false)?;
                layer.visible = wear.visible;
                for (channel, blend) in &mut layer.channels {
                    blend.opacity = wear.opacity;
                    if *channel == Channel::BaseColor {
                        blend.mode = wear.mode;
                    }
                }
                Ok(layer)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_tells_the_kind_and_its_folders_help_out() {
        let words = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<_>>();
        let table = [
            ("wood 01", "misc", MaterialKind::Wood),
            ("roof tiles with snow 01", "roof tiles", MaterialKind::Masonry),
            ("wooden roof tiles 01", "roof tiles", MaterialKind::Wood),
            ("rocks with water 01", "ground", MaterialKind::Stone),
            ("panel 01", "industrial scifi", MaterialKind::Metal),
            ("coin 01", "metals", MaterialKind::PreciousMetal),
            ("xyz", "misc", MaterialKind::General),
        ];
        for (name, folder, kind) in table {
            assert_eq!(MaterialKind::of(&words(name), &[words(folder)]), kind, "{name} in {folder}");
        }
    }
}
