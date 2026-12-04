//! The tone of a tile of pattern values and how fine its detail is, as the look tests measure it

/// The tone of a tile of pattern values and how fine its detail is
#[derive(Debug, Clone, Copy)]
pub(super) struct ToneAndGrain {
    /// The values' mean
    pub(super) mean: f32,
    /// Their standard deviation
    pub(super) spread: f32,
    /// The mean step between horizontal neighbours
    pub(super) grain: f32,
}

impl ToneAndGrain {
    /// The tone and grain of `values`, rows of `size`
    pub(super) fn of(values: &[f32], size: usize) -> ToneAndGrain {
        let count = values.len() as f32;
        let mean = values.iter().sum::<f32>() / count;
        let spread = (values.iter().map(|value| (value - mean).powi(2)).sum::<f32>() / count).sqrt();
        let steps: Vec<f32> = values.chunks(size).flat_map(|row| row.windows(2).map(|pair| (pair[1] - pair[0]).abs())).collect();
        ToneAndGrain { mean, spread, grain: steps.iter().sum::<f32>() / steps.len() as f32 }
    }
}
