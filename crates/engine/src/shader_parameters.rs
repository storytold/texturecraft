//! Import and export shader parameters: the project's shader, its settings and the texture sets using it, as JSON

use serde_json::{Value, json};
use texturecraft_core::Project;
use texturecraft_formats::ExportedFile;
use texturecraft_formats::export::{file_name_key, sanitize_file_stem};

use crate::Result;
use crate::commands::bad;

/// One exported shader and its list of texture set names
pub const SETTINGS_BYTE_LIMIT: u64 = 1 << 20;

const LOAD: &str = "shader.loadSettings";

/// Read a shader sidecar from a file picker without interpreting any paths in the document
pub fn from_bytes(bytes: &[u8]) -> Result<Value> {
    if bytes.is_empty() || bytes.len() as u64 > SETTINGS_BYTE_LIMIT {
        return Err(bad(LOAD, "the shader settings file must contain 1 byte to 1 MiB"));
    }

    serde_json::from_slice(bytes).map_err(|error| bad(LOAD, format!("invalid shader settings JSON: {error}")))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn from_path(path: &std::path::Path) -> Result<Value> {
    let bytes = crate::regular_file::read_regular(path, SETTINGS_BYTE_LIMIT).map_err(|error| bad(LOAD, error))?;
    from_bytes(&bytes)
}

pub(crate) fn load(session: &mut crate::Session, params: &Value) -> Result<Value> {
    match (params.get("settings"), params.get("path")) {
        (Some(settings), None) => apply(session, settings),
        #[cfg(not(target_arch = "wasm32"))]
        (None, Some(Value::String(path))) => apply(session, &from_path(std::path::Path::new(path))?),
        _ => Err(bad(LOAD, "provide the exported settings object or a native file path")),
    }
}

/// Validate all fields before changing the display. The source project's set names are informational
fn apply(session: &mut crate::Session, settings: &Value) -> Result<Value> {
    use texturecraft_core::project::{MAX_INDEX_OF_REFRACTION, MIN_INDEX_OF_REFRACTION};

    let Some([shader]) = settings["shaders"].as_array().map(Vec::as_slice) else {
        return Err(bad(LOAD, "expected exactly one shader"));
    };
    let spec_gloss = match shader["model"].as_str() {
        Some("specularGlossiness") => true,
        Some("metallicRoughness") => false,
        _ => return Err(bad(LOAD, "expected a built-in shader model")),
    };
    let fields = &shader["parameters"];
    let mut display = json!({"specGloss": spec_gloss});
    for (name, min, max) in [("aoIntensity", 0.0, 1.0), ("ior", MIN_INDEX_OF_REFRACTION, MAX_INDEX_OF_REFRACTION), ("scatterRadius", 0.0, 1.0)] {
        if !fields[name].as_f64().is_some_and(|v| (f64::from(min)..=f64::from(max)).contains(&v)) {
            return Err(bad(LOAD, format!("expected {name} between {min} and {max}")));
        }
        display[name] = fields[name].clone();
    }
    let color = serde_json::from_value::<[f64; 3]>(fields["scatterColor"].clone()).map_err(|_| bad(LOAD, "expected three scatterColor components"))?;
    if !color.iter().all(|v| (0.0..=1.0).contains(v)) {
        return Err(bad(LOAD, "expected scatterColor components between 0 and 1"));
    }
    display["scatterColor"] = json!(color);
    for name in ["parallax", "displacement", "iorSpecular"] {
        // Older files did not include this switch. Leave the current choice alone
        if name == "iorSpecular" && fields.get(name).is_none() {
            continue;
        }
        let value = fields[name].as_bool().ok_or_else(|| bad(LOAD, format!("expected a boolean for {name}")))?;
        display[name] = json!(value);
    }
    // The display command marks only changes to the saved IOR path. A shader import saves every parameter
    let before = session.doc.project.display.clone();
    let save_revision = session.save_revision;
    let output = crate::execute(session, "display.set", &display)?;
    if session.save_revision == save_revision && session.doc.project.display != before {
        session.mark_modified();
    }

    Ok(output)
}

/// The project's one shader, its parameters and the names of `sets` (they all use it)
pub fn shader_parameters(project: &Project, sets: &[usize]) -> Value {
    let display = &project.display;
    let model = if display.spec_gloss { "specularGlossiness" } else { "metallicRoughness" };
    let names: Vec<&str> = sets.iter().filter_map(|ts| project.texture_sets.get(*ts)).map(|set| set.name.as_str()).collect();

    json!({
        "shaders": [{
            "model": model,
            "parameters": {
                "aoIntensity": display.ao_intensity,
                "ior": display.ior,
                "iorSpecular": display.ior_specular,
                "scatterColor": display.scatter_color,
                "scatterRadius": display.scatter_radius,
                "displacement": display.displacement,
                "parallax": display.parallax,
            },
            "textureSets": names,
        }]
    })
}

/// The JSON file's name for project `name`
pub fn shader_parameters_file(name: &str) -> String {
    format!("{}_shaders.json", sanitize_file_stem(name))
}

/// Refuse `name` when it matches one of the export's relative file names or top-level folders.
pub fn check_shader_parameters_name<'a>(name: &str, texture_paths: impl IntoIterator<Item = &'a str>) -> std::result::Result<(), String> {
    let key = file_name_key(name);
    if texture_paths.into_iter().any(|path| file_name_key(path.split_once('/').map_or(path, |(root, _)| root)) == key) {
        return Err(format!("\"{name}\" is already used by a texture file or folder"));
    }

    Ok(())
}

/// Build the download or headless sidecar after checking its name against every texture path.
pub fn shader_parameters_sidecar(project: &Project, sets: &[usize], textures: &[ExportedFile]) -> std::result::Result<ExportedFile, String> {
    let name = shader_parameters_file(&project.name);
    check_shader_parameters_name(&name, textures.iter().map(|texture| texture.name.as_str()))?;

    let bytes = serde_json::to_vec_pretty(&shader_parameters(project, sets)).map_err(|error| error.to_string())?;
    Ok(ExportedFile { name, bytes, width: 0, height: 0, warnings: Vec::new() })
}

/// The texture sets `shaderParameters` asks to list: `true` takes the command's own `sets`, a list gives them all; None when it asks for no file
pub fn shader_parameters_param(project: &Project, params: &Value, sets: &[usize], cmd: &str) -> Result<Option<Vec<usize>>> {
    match params.get("shaderParameters") {
        None | Some(Value::Null | Value::Bool(false)) => Ok(None),
        Some(Value::Bool(true)) => Ok(Some(sets.to_vec())),
        Some(Value::Array(indexes)) => indexes
            .iter()
            .map(|index| {
                index
                    .as_u64()
                    .and_then(|index| usize::try_from(index).ok())
                    .filter(|index| *index < project.texture_sets.len())
                    .ok_or_else(|| bad(cmd, "`shaderParameters` lists texture set indexes"))
            })
            .collect::<Result<Vec<_>>>()
            .map(Some),
        Some(_) => Err(bad(cmd, "`shaderParameters` must be true, false or a list of texture set indexes")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_json_names_the_shader_its_settings_and_its_texture_sets() {
        let mut session = crate::sample_session(128, 32).unwrap();
        session.doc.project.display.ior = 1.33;

        let value = shader_parameters(&session.doc.project, &[1]);

        let shader = &value["shaders"][0];

        assert_eq!(shader["model"], "metallicRoughness");
        assert!((shader["parameters"]["ior"].as_f64().unwrap() - 1.33).abs() < 1e-6);
        assert_eq!(shader["textureSets"], json!([session.doc.project.texture_sets[1].name]));
        assert!(shader_parameters_file("Material Ball").ends_with("_shaders.json"));
    }
}
