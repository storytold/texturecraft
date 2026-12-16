//! Built-in environments shipped as image files in the install's starter folder, not drawn in code

use crate::starter_key_light::StarterKeyLight;

/// A built-in environment read from an image file in the starter folder
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StarterEnvironment {
    /// The name shown and saved in `display.environment` (the source's own title, a proper name)
    pub name: &'static str,
    /// The file in the starter folder's `environments` directory
    pub file_name: &'static str,
    /// Exposure the loader applies to the texels once, in stops, so every map sits near the same brightness
    pub exposure_ev: f32,
    /// The drawn environment shown while the file is missing or unreadable
    pub fallback: &'static str,
    /// Where its shadow-casting light comes from
    pub key_light: StarterKeyLight,
}

/// Studio Small 03 is about 1.4 stops brighter on average than the other maps
const STUDIO_SMALL_03_EXPOSURE_EV: f32 = -1.3;

/// The display's fixed light (environment space `[0.5, 0.8, 0.4]`) as elevation and azimuth, for a rig that keeps it
const DISPLAY_LIGHT_ELEVATION_DEG: f32 = 51.3;
const DISPLAY_LIGHT_AZIMUTH_DEG: f32 = 38.7;
/// The light tent's fabric already lights the model all round, so its shadows stay faint
const TENT_KEY_LIGHT_SCALE: f32 = 0.5;

/// Shadows toward a set direction: our own studio rigs give their main light's place (`cargo xtask studio-rigs`), the image keeps all its light
const fn toward(elevation_deg: f32, azimuth_deg: f32, scale: f32) -> StarterKeyLight {
    StarterKeyLight::Toward { elevation_deg, azimuth_deg, scale }
}

/// The environment a new project starts with when its file is installed (else the drawn default stays)
pub const NEW_PROJECT_ENVIRONMENT: &str = "Three-Point Studio";

/// Starter environments, in menu order (after the drawn ones): photographed maps, then our own studio rigs at one brightness
pub const STARTER_ENVIRONMENTS: [StarterEnvironment; 20] = [
    StarterEnvironment {
        name: "Studio Small 08",
        file_name: "studio_small_08_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Studio Soft",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Studio Small 03",
        file_name: "studio_small_03_4k.hdr",
        exposure_ev: STUDIO_SMALL_03_EXPOSURE_EV,
        fallback: "Studio Contrast",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Hangar Interior",
        file_name: "hangar_interior_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Warehouse",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Industrial Pipe & Valve 01",
        file_name: "industrial_pipe_and_valve_01_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Warehouse",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Skylit Garage",
        file_name: "skylit_garage_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Warehouse",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Qwantani Patio",
        file_name: "qwantani_patio_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Overcast",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Kloofendal 48d Partly Cloudy (Pure Sky)",
        file_name: "kloofendal_48d_partly_cloudy_puresky_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Overcast",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Overcast Soil (Pure Sky)",
        file_name: "overcast_soil_puresky_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Overcast",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Venice Sunset",
        file_name: "venice_sunset_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Sunset",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment { name: "Satara Night", file_name: "satara_night_4k.hdr", exposure_ev: 0.0, fallback: "Night", key_light: StarterKeyLight::FromImage },
    StarterEnvironment {
        name: "Three-Point Studio",
        file_name: "three_point_studio_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Studio Contrast",
        key_light: toward(30.0, 100.0, 1.0),
    },
    StarterEnvironment {
        name: "Light Tent",
        file_name: "light_tent_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Studio Soft",
        key_light: toward(90.0, 0.0, TENT_KEY_LIGHT_SCALE),
    },
    StarterEnvironment {
        name: "Twin Strips",
        file_name: "twin_strips_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Studio Contrast",
        key_light: toward(DISPLAY_LIGHT_ELEVATION_DEG, DISPLAY_LIGHT_AZIMUTH_DEG, 1.0),
    },
    StarterEnvironment {
        name: "Overhead Panel",
        file_name: "overhead_panel_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Studio Soft",
        key_light: toward(74.0, 275.0, 1.0),
    },
    StarterEnvironment {
        name: "Raking Spot",
        file_name: "raking_spot_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Studio Contrast",
        key_light: StarterKeyLight::FromImage,
    },
    StarterEnvironment {
        name: "Rim Backlight",
        file_name: "rim_backlight_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Studio Contrast",
        key_light: toward(2.0, 271.0, 1.0),
    },
    StarterEnvironment {
        name: "Gradient Sweep",
        file_name: "gradient_sweep_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Studio Soft",
        key_light: toward(68.0, 8.0, 1.0),
    },
    StarterEnvironment { name: "Ring Light", file_name: "ring_light_4k.hdr", exposure_ev: 0.0, fallback: "Studio Soft", key_light: toward(17.5, 50.0, 1.0) },
    StarterEnvironment { name: "Window Grid", file_name: "window_grid_4k.hdr", exposure_ev: 0.0, fallback: "Studio Soft", key_light: toward(15.0, 12.0, 1.0) },
    StarterEnvironment {
        name: "Beauty Dish",
        file_name: "beauty_dish_4k.hdr",
        exposure_ev: 0.0,
        fallback: "Studio Contrast",
        key_light: toward(40.0, 75.0, 1.0),
    },
];

impl StarterEnvironment {
    /// The starter environment called `name`, if it is one
    pub fn find(name: &str) -> Option<&'static StarterEnvironment> {
        STARTER_ENVIRONMENTS.iter().find(|entry| entry.name == name)
    }

    /// The drawn environment that stands for `name`: a starter environment's fallback, any other name as it is
    pub fn drawn_name(name: &str) -> &str {
        Self::find(name).map_or(name, |entry| entry.fallback)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::ENVIRONMENTS;

    /// A starter environment without its file is drawn as a built-in one, never as an unknown name
    #[test]
    fn every_starter_environment_falls_back_to_a_drawn_one() {
        for entry in STARTER_ENVIRONMENTS {
            assert!(ENVIRONMENTS.contains(&StarterEnvironment::drawn_name(entry.name)), "{}", entry.name);
            assert!(!ENVIRONMENTS.contains(&entry.name), "{} shadows a drawn environment", entry.name);
        }
        assert_eq!(StarterEnvironment::drawn_name("Night"), "Night");
    }
}
