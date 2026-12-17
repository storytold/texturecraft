//! The side, in texels, a brush alpha is rendered at before it is stamped

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::alphas::BASE;

/// Custom's sides as powers of two of the texture set's: 1/8 … ×2
pub const CUSTOM_FACTORS: RangeInclusive<i8> = -3..=1;

/// The largest side Texture Set and Custom render at, and the CPU's largest tip (a 4096² tip with mips is about 89 MB)
pub const MAX_ALPHA_SIDE: u32 = 4096;

/// What a library alpha's render side follows
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AlphaResolution {
    /// The stamp's diameter in texels (new brushes)
    #[default]
    Auto,
    /// The texture set's side
    TextureSet,
    /// The texture set's side times 2^`factor`
    Custom { factor: i8 },
    /// Settings saved before the choice existed: the CPU keeps its 512 image and the GPU follows the stamp, as they did
    Legacy,
}

impl AlphaResolution {
    /// The serde value of settings saved before the field existed
    pub fn legacy() -> AlphaResolution {
        AlphaResolution::Legacy
    }

    /// The choice a live brush uses: settings saved before it existed get Auto, only recorded strokes keep [`AlphaResolution::Legacy`]
    pub fn live(self) -> AlphaResolution {
        match self {
            AlphaResolution::Legacy => AlphaResolution::Auto,
            other => other,
        }
    }

    /// Custom's factor kept inside [`CUSTOM_FACTORS`]
    pub fn sanitized(self) -> AlphaResolution {
        match self {
            AlphaResolution::Custom { factor } => AlphaResolution::Custom { factor: factor.clamp(*CUSTOM_FACTORS.start(), *CUSTOM_FACTORS.end()) },
            other => other,
        }
    }

    /// The CPU tip's side for brush radius `size` (fraction of the mesh diagonal) on a `set`
    pub fn cpu_side(self, size: f32, set: (u32, u32)) -> u32 {
        match self {
            AlphaResolution::Legacy => BASE as u32,
            other => other.side(size, set, MAX_ALPHA_SIDE),
        }
    }

    /// The GPU tip's side: Auto keeps the device's own bound, a fixed side stays within [`MAX_ALPHA_SIDE`] too
    pub fn gpu_side(self, size: f32, set: (u32, u32), device_side: u32) -> u32 {
        match self {
            AlphaResolution::Legacy | AlphaResolution::Auto => library_tip_side(size, set, device_side),
            other => other.side(size, set, MAX_ALPHA_SIDE.min(device_side)),
        }
    }

    fn side(self, size: f32, set: (u32, u32), max_side: u32) -> u32 {
        let set_side = set.0.max(set.1).max(1);
        let factor = match self.sanitized() {
            AlphaResolution::Legacy | AlphaResolution::Auto => return library_tip_side(size, set, max_side),
            AlphaResolution::TextureSet => 0,
            AlphaResolution::Custom { factor } => factor,
        };
        let scaled = if factor >= 0 { set_side.saturating_mul(1 << factor) } else { set_side >> factor.unsigned_abs() };
        scaled.clamp(1, max_side.max(1))
    }
}

/// Tip side for brush radius `size` (fraction of the mesh diagonal) on a `set`: stamp diameter as a power of two, in `BASE..=max_side`
pub fn library_tip_side(size: f32, set: (u32, u32), max_side: u32) -> u32 {
    let diameter = (2.0 * size.max(0.0) * set.0.max(set.1) as f32).ceil().min(u32::MAX as f32) as u32;
    diameter.max(BASE as u32).checked_next_power_of_two().unwrap_or(u32::MAX).min(max_side.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tip_side_keeps_the_cpu_side_and_the_device_bound() {
        assert_eq!(library_tip_side(0.05, (2048, 2048), u32::MAX), 512, "a small brush keeps the CPU image's side");
        assert_eq!(library_tip_side(0.5, (8192, 4096), 4096), 4096, "the device's texture side bounds the tip");
    }

    #[test]
    fn fixed_sides_follow_the_set_within_the_bounds() {
        let (size, set) = (0.01, (2048, 1024));
        let auto = AlphaResolution::Auto.cpu_side(size, set);
        let texture_set = AlphaResolution::TextureSet.cpu_side(size, set);
        assert!(texture_set > auto, "a small brush at the texture set's side renders finer than Auto");
        assert!(AlphaResolution::Custom { factor: -1 }.cpu_side(size, set) < texture_set);
        assert!(AlphaResolution::Custom { factor: 1 }.cpu_side(size, set) > texture_set);
        assert!(AlphaResolution::Custom { factor: 1 }.cpu_side(size, (8192, 8192)) <= MAX_ALPHA_SIDE, "never past the CPU bound");
        assert!(AlphaResolution::Custom { factor: 1 }.gpu_side(size, set, 2048) <= 2048, "never past the device's side");
        assert_eq!(AlphaResolution::Custom { factor: i8::MAX }.sanitized(), AlphaResolution::Custom { factor: *CUSTOM_FACTORS.end() });
    }

    #[test]
    fn cpu_and_gpu_pick_the_same_side_below_the_cpu_bound() {
        let modes = [AlphaResolution::Auto, AlphaResolution::TextureSet].into_iter().chain(CUSTOM_FACTORS.map(|factor| AlphaResolution::Custom { factor }));
        for mode in modes {
            for set in [(512, 512), (2048, 1024), (4096, 4096)] {
                // Stamp diameters up to the CPU's largest tip
                for size in [0.001, 0.05, 0.2, 0.5] {
                    let diameter = 2.0 * size * set.0.max(set.1) as f32;
                    if diameter > MAX_ALPHA_SIDE as f32 {
                        continue;
                    }
                    assert_eq!(mode.cpu_side(size, set), mode.gpu_side(size, set, 16384), "{mode:?} size {size} on {set:?}");
                }
            }
        }
    }

    #[test]
    fn legacy_keeps_each_paths_old_side() {
        let (size, set) = (0.4, (4096, 4096));
        assert_eq!(AlphaResolution::Legacy.cpu_side(size, set), BASE as u32, "the CPU kept one 512 image");
        assert_eq!(AlphaResolution::Legacy.gpu_side(size, set, 16384), library_tip_side(size, set, 16384));
        assert!(AlphaResolution::Auto.cpu_side(size, set) > BASE as u32, "Auto sharpens a large CPU stamp");
    }

    #[test]
    fn old_settings_load_as_legacy() -> Result<(), serde_json::Error> {
        let mut old = serde_json::to_value(crate::BrushSettings::default())?;
        if let Some(fields) = old.as_object_mut() {
            fields.remove("alpha_resolution");
        }
        let loaded: crate::BrushSettings = serde_json::from_value(old)?;
        assert_eq!(loaded.alpha_resolution, AlphaResolution::Legacy, "settings saved before the choice keep their old sides");
        assert_eq!(crate::BrushSettings::default().alpha_resolution, AlphaResolution::Auto, "new brushes follow the stamp");
        Ok(())
    }
}
