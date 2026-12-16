//! Deterministic uniform numbers for the diffuser wrinkles (SplitMix64), the same on every platform

/// A SplitMix64 stream seeded per light, so a rig's wrinkles never change between runs or machines
pub struct SeededRandom {
    state: u64,
}

impl SeededRandom {
    pub fn new(seed: u64) -> SeededRandom {
        SeededRandom { state: seed }
    }

    /// Uniform in `0..1` from the top 53 bits
    pub fn next_unit(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn uniform(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next_unit()
    }

    /// -1 or 1, evenly
    pub fn sign(&mut self) -> f64 {
        if self.next_unit() < 0.5 { -1.0 } else { 1.0 }
    }
}
