//! A brush whose alpha changes along the stroke: a list of alphas and the order a stroke or its stamps take them in

use serde::{Deserialize, Serialize};
use texturecraft_texel::noise::pcg3d;

use crate::alphas;

/// The most alphas a variation lists (each one is a tip a stroke holds while it paints)
pub const MAX_VARIATION_ALPHAS: usize = 8;

/// The largest side a varying library alpha renders at, so a stroke holding all of them stays bounded (8 × 2048² tips with mips ≈ 180 MB)
pub const MAX_VARIATION_SIDE: u32 = 2048;

mod variation_alpha;
mod variation_order;

pub use variation_alpha::VariationAlpha;
pub use variation_order::VariationOrder;

/// The alphas a brush varies between along a stroke
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlphaVariation {
    #[serde(default)]
    pub order: VariationOrder,
    #[serde(default)]
    pub alphas: Vec<VariationAlpha>,
    #[serde(default)]
    pub seed: u32,
}

impl AlphaVariation {
    /// Whether this is the default: the brush's own alpha, nothing listed (left out of saved settings, so they read as before)
    pub fn is_single(&self) -> bool {
        *self == AlphaVariation::default()
    }

    /// Whether strokes take their alphas from the list instead of the brush's own alpha
    pub fn varies(&self) -> bool {
        self.order != VariationOrder::Single && !self.alphas.is_empty()
    }

    /// At most [`MAX_VARIATION_ALPHAS`] alphas, unknown library ids dropped
    pub fn sanitized(&self) -> AlphaVariation {
        let known = |alpha: &&VariationAlpha| !matches!(alpha, VariationAlpha::Library(id) if alphas::find(id).is_none());
        AlphaVariation { alphas: self.alphas.iter().filter(known).take(MAX_VARIATION_ALPHAS).cloned().collect(), ..self.clone() }
    }

    /// The index in [`Self::alphas`] a stamp takes: `stroke` counts the strokes painted, `stamp` is the stamp's seed (its count along the stroke, shared by its symmetry copies)
    pub fn pick(&self, stroke: u32, stamp: u32) -> usize {
        let count = self.alphas.len().max(1);
        let index = match self.order {
            VariationOrder::Single => 0,
            VariationOrder::RandomPerStroke => pcg3d(self.seed, stroke, 0)[0] as usize,
            VariationOrder::RandomPerStamp => pcg3d(self.seed, stroke, stamp)[0] as usize,
            VariationOrder::InOrderPerStroke => stroke as usize,
            VariationOrder::InOrderPerStamp => stamp as usize,
        };
        index % count
    }

    /// Drops the listed images `keep` refuses (project images a saved setting can't carry or that are gone)
    pub fn retain_images(&mut self, keep: impl Fn(&str) -> bool) {
        self.alphas.retain(|alpha| !matches!(alpha, VariationAlpha::Image(name) if !keep(name)));
    }

    /// The image names listed
    pub fn image_names(&self) -> impl Iterator<Item = &str> {
        self.alphas.iter().filter_map(|alpha| match alpha {
            VariationAlpha::Image(name) => Some(name.as_str()),
            _ => None,
        })
    }

    /// The image names listed, for renames
    pub fn image_names_mut(&mut self) -> impl Iterator<Item = &mut String> {
        self.alphas.iter_mut().filter_map(|alpha| match alpha {
            VariationAlpha::Image(name) => Some(name),
            _ => None,
        })
    }

    /// Whether every stamp of a stroke takes the same alpha
    pub fn per_stroke(&self) -> bool {
        matches!(self.order, VariationOrder::RandomPerStroke | VariationOrder::InOrderPerStroke)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::BrushAlpha;

    fn variation(order: VariationOrder) -> AlphaVariation {
        let alphas = vec![VariationAlpha::Shape(BrushAlpha::Round), VariationAlpha::Shape(BrushAlpha::Star), VariationAlpha::Shape(BrushAlpha::Square)];
        AlphaVariation { order, alphas, seed: 7 }
    }

    #[test]
    fn per_stroke_orders_keep_one_alpha_along_a_stroke_and_per_stamp_orders_change_it() {
        for order in [VariationOrder::RandomPerStroke, VariationOrder::InOrderPerStroke] {
            let variation = variation(order);
            assert!((0..50).all(|stamp| variation.pick(3, stamp) == variation.pick(3, 0)), "{order:?}");
            assert!((0..50).any(|stroke| variation.pick(stroke, 0) != variation.pick(0, 0)), "{order:?}");
        }
        for order in [VariationOrder::RandomPerStamp, VariationOrder::InOrderPerStamp] {
            let variation = variation(order);
            let picked: std::collections::BTreeSet<usize> = (0..50).map(|stamp| variation.pick(3, stamp)).collect();
            assert_eq!(picked.len(), variation.alphas.len(), "{order:?} reaches every alpha");
        }
    }

    #[test]
    fn the_seed_changes_a_random_order_only() {
        let reseeded = |order| AlphaVariation { seed: 8, ..variation(order) };
        let picks = |variation: &AlphaVariation| (0..64).map(|stamp| variation.pick(1, stamp)).collect::<Vec<_>>();
        assert_ne!(picks(&variation(VariationOrder::RandomPerStamp)), picks(&reseeded(VariationOrder::RandomPerStamp)));
        assert_eq!(picks(&variation(VariationOrder::InOrderPerStamp)), picks(&reseeded(VariationOrder::InOrderPerStamp)));
    }

    #[test]
    fn sanitizing_drops_unknown_library_alphas_and_bounds_the_list() {
        let mut alphas = vec![VariationAlpha::Library("no such alpha".into())];
        alphas.extend(std::iter::repeat_n(VariationAlpha::Shape(BrushAlpha::Star), MAX_VARIATION_ALPHAS + 3));
        let sanitized = AlphaVariation { order: VariationOrder::InOrderPerStamp, alphas, seed: 0 }.sanitized();
        assert!(sanitized.alphas.len() <= MAX_VARIATION_ALPHAS);
        assert!(!sanitized.alphas.iter().any(|alpha| matches!(alpha, VariationAlpha::Library(_))));
        assert_eq!(sanitized.sanitized(), sanitized, "sanitizing twice changes nothing");
    }

    #[test]
    fn settings_without_a_variation_load_as_single() {
        let varied = crate::BrushSettings { alpha_variation: variation(VariationOrder::InOrderPerStamp), ..crate::BrushSettings::default() };
        let mut saved = serde_json::to_value(varied).unwrap();
        saved.as_object_mut().unwrap().remove("alpha_variation");
        let loaded: crate::BrushSettings = serde_json::from_value(saved).unwrap();
        assert!(!loaded.alpha_variation.varies());
    }
}
