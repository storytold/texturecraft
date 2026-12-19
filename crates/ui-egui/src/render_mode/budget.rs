/// Stop at either limit after the minimum time-limited sample count.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Budget {
    pub samples: u32,
    pub seconds: f64,
}

impl Budget {
    pub fn remaining(self, samples: u32, elapsed: f64) -> u32 {
        // Even a very short limit gets a few samples, capped by the selected sample target
        const MIN_TIMED_SAMPLES: u32 = 4;
        let target = if self.seconds > 0.0 && elapsed >= self.seconds { self.samples.min(MIN_TIMED_SAMPLES) } else { self.samples };
        target.saturating_sub(samples)
    }
}
