//! The alphas a stroke varies between (Alpha › Variation), ready to stamp, and which one each stamp takes

use std::sync::Arc;

use texturecraft_compose::ImageStore;
use texturecraft_paint::alpha_variation::{AlphaVariation, MAX_VARIATION_SIDE, VariationAlpha};
use texturecraft_paint::alphas::{self, AlphaImage, LibraryAlpha, LibraryAlphaParams};
use texturecraft_paint::{AlphaParams, BrushAlpha, BrushSettings, Shape, StrokeTip};

/// The library tips the last varying stroke stamped, by alpha id and side: the next stroke reuses them instead of rendering them again
pub(crate) type KeptTips = Vec<(String, usize, Arc<AlphaImage>)>;

/// A stroke's listed alphas and the order its stamps take them in
pub(crate) struct VariedAlphas {
    variation: AlphaVariation,
    /// The strokes painted before this one, which a per-stroke order picks by
    stroke: u32,
    tips: Vec<StrokeTip>,
}

impl VariedAlphas {
    /// The alphas `settings` varies between on a `set`, `stroke` being the stroke's number; None when the brush keeps one alpha. A listed image that is gone is skipped. `kept` ends up holding this stroke's library tips (none when it doesn't vary)
    pub(crate) fn new(settings: &BrushSettings, images: &ImageStore, set: (u32, u32), stroke: u32, kept: &mut KeptTips) -> Option<VariedAlphas> {
        let mut variation = settings.alpha_variation.sanitized();
        variation.retain_images(|name| images.contains_key(name));
        if !variation.varies() {
            kept.clear();
            return None;
        }

        // Every library alpha renders at one side, so a stroke never mixes sharpness; the shared alpha cache keeps fewer tips than a list holds
        let side = settings.alpha_resolution.cpu_side(settings.size, set).min(MAX_VARIATION_SIDE) as usize;
        let mut stamped = KeptTips::new();
        let mut library_tip = |alpha: &LibraryAlpha| {
            let reused = kept.iter().find(|(id, kept_side, _)| *id == alpha.id && *kept_side == side).map(|(_, _, image)| Arc::clone(image));
            let image = reused.unwrap_or_else(|| alpha.configured_image(&LibraryAlphaParams::new(), side));
            stamped.push((alpha.id.clone(), side, Arc::clone(&image)));
            StrokeTip::Library(image)
        };
        let tips = variation
            .alphas
            .iter()
            .map(|alpha| match alpha {
                VariationAlpha::Shape(shape) => StrokeTip::Shape(*shape),
                VariationAlpha::Library(id) => alphas::find(id).map_or(StrokeTip::Shape(BrushAlpha::Round), &mut library_tip),
                VariationAlpha::Image(name) => images.get(name).cloned().map_or(StrokeTip::Shape(BrushAlpha::Round), StrokeTip::Image),
            })
            .collect();

        *kept = stamped;
        Some(VariedAlphas { variation, stroke, tips })
    }

    /// The listed alphas in the list's order, for a device stroke to hold
    pub(crate) fn tips(&self) -> &[StrokeTip] {
        &self.tips
    }

    /// The shape the stamp with `seed` takes, under the brush's alpha `params`
    pub(crate) fn shape(&self, seed: u32, params: AlphaParams) -> Shape<'_> {
        match self.tips.get(self.variation.pick(self.stroke, seed)) {
            Some(StrokeTip::Shape(shape)) => Shape::new(*shape, None, None, params),
            Some(StrokeTip::Library(library)) => Shape::new(BrushAlpha::Round, None, Some(library), params),
            Some(StrokeTip::Image(image)) => Shape::new(BrushAlpha::Round, Some(image), None, params),
            None => Shape::new(BrushAlpha::Round, None, None, params),
        }
    }

    /// `stamps` in runs of consecutive stamps that take the same alpha (`seed` reads a stamp's seed), each with that alpha's index in [`Self::tips`]: painting run by run keeps the stamps' order
    pub(crate) fn indexed_runs<'s, T>(&'s self, stamps: &'s [T], seed: impl Fn(&T) -> u32 + Copy + 's) -> impl Iterator<Item = (usize, &'s [T])> {
        let index = move |stamp: &T| self.variation.pick(self.stroke, seed(stamp));
        stamps.chunk_by(move |a, b| index(a) == index(b)).filter_map(move |run| Some((index(run.first()?), run)))
    }

    /// [`Self::indexed_runs`] with each run's shape, under the brush's alpha `params`
    pub(crate) fn runs<'s, T>(
        &'s self,
        stamps: &'s [T],
        seed: impl Fn(&T) -> u32 + Copy + 's,
        params: AlphaParams,
    ) -> impl Iterator<Item = (Shape<'s>, &'s [T])> {
        self.indexed_runs(stamps, seed).filter_map(move |(_, run)| Some((self.shape(seed(run.first()?), params), run)))
    }
}

#[cfg(test)]
mod tests {
    use texturecraft_paint::alpha_resolution::AlphaResolution;
    use texturecraft_paint::alpha_variation::{MAX_VARIATION_ALPHAS, VariationOrder};

    use super::*;

    fn listing(count: usize) -> BrushSettings {
        let alphas = alphas::library().iter().take(count).map(|alpha| VariationAlpha::Library(alpha.id.clone())).collect();
        let alpha_variation = AlphaVariation { order: VariationOrder::InOrderPerStamp, alphas, seed: 0 };
        BrushSettings { alpha_variation, alpha_resolution: AlphaResolution::TextureSet, ..BrushSettings::default() }
    }

    fn library_tips(varied: Option<VariedAlphas>) -> Vec<Arc<AlphaImage>> {
        let tips = varied.map(|varied| varied.tips).unwrap_or_default();
        tips.into_iter()
            .filter_map(|tip| match tip {
                StrokeTip::Library(image) => Some(image),
                _ => None,
            })
            .collect()
    }

    /// The shared alpha cache keeps fewer tips than a full list: the next stroke takes the last one's tips instead of rendering them again, and a brush that stops varying lets them go
    #[test]
    fn a_varying_stroke_reuses_the_last_strokes_library_tips() {
        let (settings, images, set) = (listing(MAX_VARIATION_ALPHAS), ImageStore::new(), (256, 256));
        let mut kept = KeptTips::new();

        let first = library_tips(VariedAlphas::new(&settings, &images, set, 0, &mut kept));
        let second = library_tips(VariedAlphas::new(&settings, &images, set, 1, &mut kept));

        assert_eq!(first.len(), MAX_VARIATION_ALPHAS);
        assert!(first.iter().zip(&second).all(|(first, second)| Arc::ptr_eq(first, second)), "the second stroke stamps the first one's tips");
        assert_eq!(kept.len(), MAX_VARIATION_ALPHAS, "only the listed tips stay");

        assert!(VariedAlphas::new(&BrushSettings::default(), &images, set, 2, &mut kept).is_none());
        assert!(kept.is_empty(), "a brush that stops varying keeps no tips");
    }
}
