use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

/// How a Clouds look (or Fine noise) sums layers of tiling gradient noise and maps the sum to its tone
#[derive(Debug)]
pub struct CloudOctaves {
    /// Cycles per repeat of the first layer's unturned lattice; it doubles every `layers_per_doubling` layers
    pub base_frequency: u32,
    /// How many layers of noise are summed
    pub layers: u32,
    /// How many layers share a frequency before it doubles
    pub layers_per_doubling: u32,
    /// Each doubling's strength relative to the one before
    pub persistence: f32,
    /// The power the sum is raised to: below 1 opens dark troughs, above 1 leaves bright flecks on a dark ground
    pub gamma: f32,
    /// The raised sum's mean and standard deviation over many seeds, so the tone lands where it should
    pub raised_mean: f32,
    pub raised_spread: f32,
    /// The look's mean tone and standard deviation
    pub mean: f32,
    pub spread: f32,
}

impl CloudOctaves {
    /// How layer `n`'s lattice is turned (`TURNS[n % 4]`, see [`noise::turned_gradient`]): no layer's features line up in rows and columns, and neighbouring layers lean different ways
    pub const TURNS: [[i32; 2]; 4] = [[2, 1], [1, -2], [2, -1], [1, 2]];

    /// How far layer `n`'s lattice is shifted (`OFFSETS[n % 4]`, in its cells): without it every layer is mid-grey at the first layer's corners, a grid of one tone
    pub const OFFSETS: [[f32; 2]; 4] = [[0.375, 0.6875], [0.75, 0.375], [0.125, 0.0625], [0.5, 0.75]];

    /// The look at `point` (in repeats), meeting itself every `period` repeats when given
    pub(crate) fn value(&self, point: Vec2, seed: u32, period: Option<u32>) -> f32 {
        // Each layer gets its own seed so their lattices don't line up
        const LAYER_SEED_STRIDE: u32 = 31;

        let (mut sum, mut amplitude, mut total, mut frequency) = (0.0, 1.0, 0.0, self.base_frequency);
        for layer in 0..self.layers {
            if layer > 0 && layer % self.layers_per_doubling.max(1) == 0 {
                amplitude *= self.persistence;
                frequency = frequency.saturating_mul(2);
            }

            let lattice_period = period.map(|repeats| repeats.saturating_mul(frequency));
            let layer_seed = seed.wrapping_add(layer.wrapping_mul(LAYER_SEED_STRIDE));
            let at = point * frequency as f32 + Vec2::from_array(Self::OFFSETS[layer as usize % 4]);
            sum += amplitude * noise::turned_gradient(at.to_array(), Self::TURNS[layer as usize % 4], lattice_period, layer_seed);
            total += amplitude;
        }

        let raised = (sum / total).powf(self.gamma);
        (self.mean + (raised - self.raised_mean) / self.raised_spread * self.spread).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use texturecraft_core::ProceduralKind;
    use texturecraft_geom::glam::Vec2;

    use crate::{clouds, fine_noise};

    #[test]
    fn no_grid_across_a_repeat_holds_one_tone() {
        // Unturned, unshifted layers are all mid-grey at the first layer's corners: the look took one tone on a grid of them, its blobs in rows and columns
        let stacks =
            [ProceduralKind::Clouds, ProceduralKind::SoftClouds, ProceduralKind::DarkClouds].map(clouds::octaves).into_iter().chain([&fine_noise::FINE_NOISE]);
        for stack in stacks {
            for across in 2..=16_u32 {
                let tones =
                    (0..across * across).map(|index| stack.value(Vec2::new((index % across) as f32, (index / across) as f32) / across as f32, 7, Some(1)));
                let (low, high) = tones.fold((f32::MAX, f32::MIN), |(low, high), tone| (low.min(tone), high.max(tone)));
                assert!(high - low > 0.01, "{stack:?}: one tone {low} on the {across} x {across} grid");
            }
        }
    }
}
