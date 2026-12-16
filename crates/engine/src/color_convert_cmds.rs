//! Native single-colour interchange through the built-in ACES CG configuration

use std::collections::BTreeMap;
use std::sync::LazyLock;

use ocio::{Config, CpuProcessor};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, always, bad, strp, vec3};
use crate::{EngineError, Result, Session, cmd};

const CMD: &str = "color.convert";
const CONFIG: &str = "cg-config-v4.0.0_aces-v2.0_ocio-v2.5";
pub const WORKING: &str = "Linear Rec.709 (sRGB)";
const SPACES: [&str; 5] = [WORKING, "sRGB Encoded Rec.709 (sRGB)", "ACEScg", "ACES2065-1", "ACEScct"];

pub(crate) fn spec() -> CommandSpec {
    cmd!(
        "color.convert",
        "Convert color",
        [],
        None,
        "{rgb: [r,g,b], from, to} → {rgb, from, to, config} — native OpenColorIO conversion between Linear Rec.709 (sRGB), sRGB Encoded Rec.709 (sRGB), ACEScg, ACES2065-1 and ACEScct",
        always,
        convert
    )
}

type Transforms = BTreeMap<(&'static str, &'static str), CpuProcessor>;

/// Only this fixed set of transforms can be requested, never a project path or an environment config
fn transforms() -> std::result::Result<Transforms, String> {
    let config = Config::create_from_builtin_config(CONFIG).map_err(|e| e.to_string())?;
    let mut transforms = BTreeMap::new();
    for from in SPACES {
        for to in SPACES {
            let processor = config.get_processor(from, to).map_err(|e| e.to_string())?;
            transforms.insert((from, to), processor.default_cpu_processor());
        }
    }
    Ok(transforms)
}

/// Convert one float triplet without clamping to the display range or editing the project
pub fn convert_rgb(mut rgb: [f32; 3], from: &str, to: &str) -> Result<[f32; 3]> {
    static PROCESSORS: LazyLock<std::result::Result<Transforms, String>> = LazyLock::new(transforms);
    if !rgb.into_iter().all(f32::is_finite) {
        return Err(bad(CMD, "expected three finite RGB values"));
    }
    let processors = PROCESSORS.as_ref().map_err(|why| EngineError::Other(format!("OpenColorIO: {why}")))?;
    let processor = processors.get(&(from, to)).ok_or_else(|| bad(CMD, "unknown color space, use a listed name for from and to"))?;
    processor.apply_rgb(&mut rgb);
    if !rgb.into_iter().all(f32::is_finite) {
        return Err(bad(CMD, "the converted color is outside the finite range"));
    }
    Ok(rgb)
}

fn convert(_: &mut Session, params: &Value) -> Result<Value> {
    let from = strp(params, "from").ok_or_else(|| bad(CMD, "from is required"))?;
    let to = strp(params, "to").ok_or_else(|| bad(CMD, "to is required"))?;
    let rgb = vec3(params, "rgb").ok_or_else(|| bad(CMD, "expected three finite RGB values"))?;
    let converted = convert_rgb(rgb.to_array(), from, to)?;
    Ok(json!({"rgb": converted, "from": from, "to": to, "config": CONFIG}))
}
