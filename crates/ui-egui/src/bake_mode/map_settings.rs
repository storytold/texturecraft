use super::Edits;
use crate::i18n::tr;
use craft::ui::contract::Show as _;
use craft::ui::display::Text;
use egui::Ui;
use serde::Serialize;
use serde_json::{Value, json};
use texturecraft_engine::core::{
    AmbientOcclusionAttenuation, AmbientOcclusionSettings, BackfaceMode, BakedMap, BentNormalSettings, CurvatureMethod, CurvatureSettings, HeightNormalization,
    HeightSettings, IdColorGenerator, IdColorSource, IdSettings, MeshMapSettings, PositionAxis, PositionMode, PositionNormalizationScale, PositionSettings,
    RayDistribution, RaySettings, SelfOcclusion, ThicknessNormalization, ThicknessSettings,
};

/// Most secondary rays a slider offers, as the reference's does (the bake settings command accepts the same)
const MAX_SECONDARY_RAYS: u32 = 256;

/// Smallest distance, radius or divisor a slider offers: the bake settings command's lower limit
const SHORTEST_DISTANCE: f32 = 0.00001;

/// Whether `map` has parameters (and so a Restore Defaults)
pub(super) fn has_parameters(map: BakedMap) -> bool {
    !matches!(map, BakedMap::Normal | BakedMap::WorldNormal | BakedMap::Opacity)
}

/// Draw `map`'s parameters; `restore` sets them back to the defaults. Maps without parameters say so
pub(super) fn show(ui: &mut Ui, edits: &mut Edits, map: BakedMap, settings: &mut MeshMapSettings, restore: bool) -> Option<Value> {
    match map {
        BakedMap::Normal | BakedMap::WorldNormal | BakedMap::Opacity => {
            Text::new(tr("No Parameters")).show(ui);
            None
        }
        BakedMap::Id => parameters(ui, edits, "id", &mut settings.id.parameters, restore, id),
        BakedMap::AmbientOcclusion => parameters(ui, edits, "ao", &mut settings.ao.parameters, restore, ambient_occlusion),
        BakedMap::Curvature => parameters(ui, edits, "curvature", &mut settings.curvature.parameters, restore, curvature),
        BakedMap::Position => parameters(ui, edits, "position", &mut settings.position.parameters, restore, position),
        BakedMap::Thickness => parameters(ui, edits, "thickness", &mut settings.thickness.parameters, restore, thickness),
        BakedMap::Height => parameters(ui, edits, "height", &mut settings.height.parameters, restore, height),
        BakedMap::BentNormal => parameters(ui, edits, "bent_normal", &mut settings.bent_normal.parameters, restore, bent_normal),
    }
}

/// A map's controls; on `restore` only its parameters go back to the defaults
fn parameters<T: Default + Serialize>(
    ui: &mut Ui,
    edits: &mut Edits,
    map_key: &str,
    parameters: &mut T,
    restore: bool,
    controls: impl FnOnce(&mut Ui, &mut Edits, &mut T),
) -> Option<Value> {
    controls(ui, edits, parameters);
    if restore {
        *parameters = T::default();
        return Some(json!({"maps": {map_key: {"parameters": parameters}}}));
    }

    None
}

fn id(ui: &mut Ui, edits: &mut Edits, settings: &mut IdSettings) {
    edits.choice(
        ui,
        tr("Color Source"),
        &mut settings.source,
        &[
            (IdColorSource::VertexColor, tr("Vertex Color")),
            (IdColorSource::MaterialColor, tr("Material Color")),
            (IdColorSource::FileId, tr("File ID")),
            (IdColorSource::MeshId, tr("Mesh ID / Polygroup")),
            (IdColorSource::Submesh, tr("Submesh")),
        ],
    );

    // Keep dependent controls visible when disabled
    let generates_colors = matches!(settings.source, IdColorSource::FileId | IdColorSource::MeshId | IdColorSource::Submesh);
    edits.dependent(ui, generates_colors, tr("Generated colors"), |edits, ui| {
        edits.choice(
            ui,
            tr("Color Generator"),
            &mut settings.generator,
            &[(IdColorGenerator::Random, tr("Random")), (IdColorGenerator::HueShift, tr("Hue Shift")), (IdColorGenerator::Grayscale, tr("Grayscale"))],
        );
    });
}

fn rays(ui: &mut Ui, edits: &mut Edits, settings: &mut RaySettings) {
    edits.integer(ui, tr("Secondary Rays"), &mut settings.rays, 1..=MAX_SECONDARY_RAYS);
    edits.number(ui, tr("Min Occluder Distance"), &mut settings.min_distance, SHORTEST_DISTANCE..=1.0, 5);
    edits.number(
        ui,
        tr("Max Occluder Distance"),
        &mut settings.max_distance,
        SHORTEST_DISTANCE..=if settings.relative_to_bounding_box { 1.0 } else { 10.0 },
        5,
    );
    if edits.check(ui, tr("Relative to Bounding Box"), &mut settings.relative_to_bounding_box) && settings.relative_to_bounding_box {
        settings.max_distance = settings.max_distance.min(1.0);
    }
    edits.number(ui, tr("Spread Angle"), &mut settings.spread, 0.0..=180.0, 0);
    edits.choice(ui, tr("Distribution"), &mut settings.distribution, &[(RayDistribution::Uniform, tr("Uniform")), (RayDistribution::Cosine, tr("Cosine"))]);
}

fn backface(ui: &mut Ui, edits: &mut Edits, settings: &mut BackfaceMode) {
    edits.choice(
        ui,
        tr("Ignore Backface"),
        settings,
        &[(BackfaceMode::Never, tr("Never")), (BackfaceMode::Always, tr("Always")), (BackfaceMode::ByMeshName, tr("By Mesh Name"))],
    );
}

fn occlusion(ui: &mut Ui, edits: &mut Edits, label: &'static str, settings: &mut SelfOcclusion) {
    edits.choice(ui, label, settings, &[(SelfOcclusion::Always, tr("Always")), (SelfOcclusion::SameMeshName, tr("Only Same Mesh Name"))]);
}

fn ambient_occlusion(ui: &mut Ui, edits: &mut Edits, settings: &mut AmbientOcclusionSettings) {
    rays(ui, edits, &mut settings.rays);
    backface(ui, edits, &mut settings.ignore_backface);
    occlusion(ui, edits, tr("Self Occlusion"), &mut settings.self_occlusion);
    edits.choice(
        ui,
        tr("Attenuation"),
        &mut settings.attenuation,
        &[
            (AmbientOcclusionAttenuation::None, tr("None")),
            (AmbientOcclusionAttenuation::Smooth, tr("Smooth")),
            (AmbientOcclusionAttenuation::Linear, tr("Linear")),
        ],
    );
    edits.check(ui, tr("Ground Plane"), &mut settings.ground_plane.enabled);
    let ground_plane = settings.ground_plane.enabled;
    edits.dependent(ui, ground_plane, tr("Ground plane settings"), |edits, ui| {
        edits.number(ui, tr("Ground Plane Offset"), &mut settings.ground_plane.offset, 0.0..=100.0, 2);
    });
}

fn curvature(ui: &mut Ui, edits: &mut Edits, settings: &mut CurvatureSettings) {
    edits.choice(
        ui,
        tr("Method"),
        &mut settings.method,
        &[(CurvatureMethod::Mesh, tr("Generate from Mesh")), (CurvatureMethod::NormalMap, tr("Generate from Normal Map"))],
    );
    match settings.method {
        CurvatureMethod::NormalMap => {
            edits.number(ui, tr("Details"), &mut settings.normal_map.details, 0.0..=1.0, 2);
            edits.check(ui, tr("Enable Seams"), &mut settings.normal_map.enable_seams);
            let seams = settings.normal_map.enable_seams;
            edits.dependent(ui, seams, tr("Seam settings"), |edits, ui| {
                edits.number(ui, tr("Seams Intensity"), &mut settings.normal_map.seams_intensity, 0.0..=1.0, 2);
            });
        }
        CurvatureMethod::Mesh => {
            let mesh = &mut settings.mesh;
            edits.integer(ui, tr("Secondary Rays"), &mut mesh.rays, 1..=MAX_SECONDARY_RAYS);
            edits.number(ui, tr("Sampling Radius"), &mut mesh.sampling_radius, SHORTEST_DISTANCE..=if mesh.relative_to_bounding_box { 10.0 } else { 1.0 }, 5);
            if edits.check(ui, tr("Relative to Bounding Box"), &mut mesh.relative_to_bounding_box) && !mesh.relative_to_bounding_box {
                mesh.sampling_radius = mesh.sampling_radius.min(1.0);
            }
            occlusion(ui, edits, tr("Self Intersection"), &mut mesh.self_intersection);
            edits.check(ui, tr("Auto Tonemapping (per UV Tile)"), &mut mesh.auto_tonemapping);
            let manual_bounds = !mesh.auto_tonemapping;
            edits.dependent(ui, manual_bounds, tr("Value bounds"), |edits, ui| {
                edits.number(ui, tr("Value Bounds Min"), &mut mesh.value_min, -10.0..=10.0, 2);
                edits.number(ui, tr("Value Bounds Max"), &mut mesh.value_max, -10.0..=10.0, 2);
            });
        }
    }
}

fn position(ui: &mut Ui, edits: &mut Edits, settings: &mut PositionSettings) {
    // Axis selection applies only in One Axis mode
    let mut one_axis = settings.axis != PositionAxis::All;
    edits.choice(ui, tr("Mode"), &mut one_axis, &[(false, tr("All Axis")), (true, tr("One Axis"))]);
    if one_axis && settings.axis == PositionAxis::All {
        settings.axis = PositionAxis::X;
    } else if !one_axis {
        settings.axis = PositionAxis::All;
    }
    edits.dependent(ui, one_axis, tr("Axis settings"), |edits, ui| {
        let mut axis = if one_axis { settings.axis } else { PositionAxis::X };
        edits.choice(ui, tr("Axis"), &mut axis, &[(PositionAxis::X, "X"), (PositionAxis::Y, "Y"), (PositionAxis::Z, "Z")]);
        if one_axis {
            settings.axis = axis;
        }
    });
    edits.choice(
        ui,
        tr("Normalization Type"),
        &mut settings.normalization,
        &[(PositionMode::BoundingBox, tr("BBox")), (PositionMode::BoundingSphere, tr("BSphere")), (PositionMode::None, tr("None"))],
    );
    edits.choice(
        ui,
        tr("Normalization Scale"),
        &mut settings.scale,
        &[(PositionNormalizationScale::PerMaterial, tr("Per Material")), (PositionNormalizationScale::FullScene, tr("Full Scene"))],
    );
}

fn thickness(ui: &mut Ui, edits: &mut Edits, settings: &mut ThicknessSettings) {
    rays(ui, edits, &mut settings.rays);
    occlusion(ui, edits, tr("Self Occlusion"), &mut settings.self_occlusion);
    edits.choice(
        ui,
        tr("Normalization"),
        &mut settings.normalization,
        &[
            (ThicknessNormalization::RelativeToRayDistances, tr("Relative to Ray Distances")),
            (ThicknessNormalization::RelativeToMinMax, tr("Relative to Min/Max (per UV Tile)")),
            (ThicknessNormalization::None, tr("None")),
        ],
    );
}

fn height(ui: &mut Ui, edits: &mut Edits, settings: &mut HeightSettings) {
    edits.choice(
        ui,
        tr("Normalization"),
        &mut settings.normalization,
        &[
            (HeightNormalization::RelativeToRayDistances, tr("Relative to Ray Distances")),
            (HeightNormalization::RelativeToLowMesh, tr("Relative to Low Mesh (per UV Tile)")),
            (HeightNormalization::RelativeToMinMax, tr("Relative to Min/Max (per UV Tile)")),
            (HeightNormalization::Manual, tr("Manual")),
        ],
    );
    let manual = settings.normalization == HeightNormalization::Manual;
    edits.dependent(ui, manual, tr("Manual scaling"), |edits, ui| {
        edits.number(ui, tr("Scaling Divisor"), &mut settings.scaling_divisor, SHORTEST_DISTANCE..=100.0, 5);
    });
}

fn bent_normal(ui: &mut Ui, edits: &mut Edits, settings: &mut BentNormalSettings) {
    rays(ui, edits, &mut settings.rays);
    backface(ui, edits, &mut settings.ignore_backface);
    occlusion(ui, edits, tr("Self Occlusion"), &mut settings.self_occlusion);
}
