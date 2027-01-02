//! TextureCraft's HSV wording for Craft's stock HSB model

use std::sync::LazyLock;

use craft::color_ui::ui::ColorPicker;
use craft::theme::{Channel, ChannelPrecision, ColorModel, DefaultOn, HsbModel, MAX_CHANNELS, ModelValues, Srgba, builtin_models};

struct HsvDisplay(Vec<Channel>);

static HSV: LazyLock<HsvDisplay> = LazyLock::new(|| {
    let mut channels = HsbModel.channels().to_vec();
    for (channel, qualified) in channels.iter_mut().zip(["HSV hue", "HSV saturation", "HSV value"]) {
        channel.qualified = qualified;
    }
    if let Some(value) = channels.get_mut(2) {
        value.name = "Value";
        value.label = "V";
    }
    HsvDisplay(channels)
});

impl ColorModel for HsvDisplay {
    fn id(&self) -> &'static str {
        HsbModel.id()
    }

    fn name(&self) -> &'static str {
        "HSV"
    }

    fn channels(&self) -> &[Channel] {
        &self.0
    }

    fn channel_precision(&self) -> ChannelPrecision {
        HsbModel.channel_precision()
    }

    fn channel_track_range(&self) -> Option<(f32, f32)> {
        HsbModel.channel_track_range()
    }

    fn from_srgb(&self, color: Srgba) -> ModelValues {
        HsbModel.from_srgb(color)
    }

    fn to_srgb(&self, values: &[f32; MAX_CHANNELS]) -> Srgba {
        HsbModel.to_srgb(values)
    }

    fn default_on(&self) -> DefaultOn {
        HsbModel.default_on()
    }

    fn track(&self, channel: usize, values: &ModelValues) -> Vec<Srgba> {
        HsbModel.track(channel, values)
    }
}

fn compact_models<'a>() -> impl Iterator<Item = &'a dyn ColorModel> {
    builtin_models().into_iter().filter(|model| model.default_on().compact).map(|model| -> &'a dyn ColorModel {
        if model.id() == HsbModel.id() { &*HSV } else { model }
    })
}

pub(super) fn label_models(picker: ColorPicker<'_>) -> ColorPicker<'_> {
    picker.models(compact_models())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_picker_relabels_hsb_without_changing_the_stock_models() {
        let stock = builtin_models().into_iter().filter(|model| model.default_on().compact).collect::<Vec<_>>();
        let models = compact_models().collect::<Vec<_>>();
        assert_eq!(models.iter().map(|model| model.id()).collect::<Vec<_>>(), stock.iter().map(|model| model.id()).collect::<Vec<_>>());

        let hsv = models.iter().find(|model| model.id() == HsbModel.id()).unwrap();
        assert_eq!(hsv.name(), "HSV");
        assert_eq!(hsv.channels().iter().map(|channel| channel.label).collect::<Vec<_>>(), ["H", "S", "V"]);
        for (model, stock) in models.iter().zip(stock) {
            if stock.id() != HsbModel.id() {
                assert_eq!(model.name(), stock.name());
            }
        }
        let color = Srgba::rgb(0.3, 0.5, 0.8);
        assert_eq!(hsv.from_srgb(color), HsbModel.from_srgb(color));
    }
}
