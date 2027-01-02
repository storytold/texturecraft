//! Linear slider values over the picker's encoded colour. The hex field and Copy hex
//! use that encoded colour in either mode.
use craft::theme::{Channel, ColorModel, DefaultOn, HsbModel, MAX_CHANNELS, ModelValues, OklchModel, RgbModel, Srgba};

struct Linear<M>(M);

impl<M: ColorModel> ColorModel for Linear<M> {
    fn id(&self) -> &'static str {
        self.0.id()
    }

    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn channels(&self) -> &[Channel] {
        self.0.channels()
    }

    fn from_srgb(&self, color: Srgba) -> ModelValues {
        self.0.from_srgb(Srgba::from_rgb_array(color.to_linear_rgb()))
    }

    fn to_srgb(&self, values: &[f32; MAX_CHANNELS]) -> Srgba {
        let shown = self.0.to_srgb(values);
        Srgba::from_linear_rgb([shown.r, shown.g, shown.b])
    }

    fn default_on(&self) -> DefaultOn {
        self.0.default_on()
    }
}

pub(crate) fn models() -> [&'static dyn ColorModel; 3] {
    [&Linear(HsbModel), &Linear(RgbModel), &Linear(OklchModel)]
}
