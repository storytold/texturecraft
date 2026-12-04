//! A pattern's properties under its fill source slot, laid out like the reference app's: attributes, resolution, parameters, image inputs

use egui::{RichText, Ui};
use egui_phosphor::regular as ic;
use serde_json::{Value, json};
use texturecraft_engine::core::{
    FurFlow, HalftoneTone, OutputResolution, PatternLook, Procedural, ProceduralKind, RampDirection, ResolutionMode, Source, TileBlending, TileGenerator,
    TileInputDistribution, TileShape, TileSizeMode, TileSymmetry,
};

use crate::TextureCraftApp;
use crate::dock::{image_drop, image_menu};
use crate::i18n::{tr, trf};
use crate::look_row::LookRow;
use crate::pattern_target::PatternTarget;
use crate::resource_panel::{ATTRIBUTE_KEY_WIDTH, NOTE_FONT_SIZE, factor_label, output_size_label, random_seed};
use crate::theme::Tokens;
use crate::tile_edits::TileEdits;
use crate::widgets::{combo, section, slider_edit};

/// The pattern scale slider's range (repeats per projection unit)
const SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.1..=100.0;
const CONTRAST_RANGE: std::ops::RangeInclusive<f32> = 0.0..=8.0;

/// The range of a look's 0..1 controls
const UNIT_RANGE: std::ops::RangeInclusive<f32> = 0.0..=1.0;

/// The whole-number scales `pattern` takes when it has a look, as a slider range; None for a pattern without one
pub(crate) fn look_scale_range(pattern: &Procedural) -> Option<std::ops::RangeInclusive<f32>> {
    let scales = PatternLook::scales(pattern.kind).filter(|_| pattern.active_look().is_some())?;
    Some(*scales.start() as f32..=*scales.end() as f32)
}

/// Whether picking `kind` again for `source` switches a pattern saved before its kind had a look to that look
pub(crate) fn repick_upgrades(source: &Source, kind: ProceduralKind) -> bool {
    matches!(source, Source::Procedural { pattern, .. } if pattern.kind == kind && pattern.active_look().is_none() && PatternLook::default_for(kind).is_some())
}

/// `edited`'s look rows through `row`, which draws one and returns whether it changed (and whether the change continues a drag); returns the look edit as `look` takes it, and whether it continues a drag
pub(crate) fn look_rows(edited: &mut Procedural, mut row: impl FnMut(LookRow<'_>) -> Option<bool>) -> Option<(Value, bool)> {
    let mut look = edited.active_look()?;
    let edit = match &mut look {
        PatternLook::Clouds { disorder } | PatternLook::Noise { disorder } => slider_row(&mut row, tr("Disorder"), "disorder", disorder, UNIT_RANGE, 2),
        PatternLook::Hammered { depth, roundness, variation } => {
            let depth_edit = slider_row(&mut row, tr("Depth"), "depth", depth, UNIT_RANGE, 2);
            let roundness_edit = slider_row(&mut row, tr("Roundness"), "roundness", roundness, UNIT_RANGE, 2);
            let variation_edit = slider_row(&mut row, tr("Variation"), "variation", variation, UNIT_RANGE, 2);
            depth_edit.or(roundness_edit).or(variation_edit)
        }
        PatternLook::CrumpledFoil | PatternLook::Cells | PatternLook::CellPatches => None,
        PatternLook::CellOutlines { width } => slider_row(&mut row, tr("Width"), "width", width, PatternLook::OUTLINE_WIDTHS, 2),
        PatternLook::Weave { diagonal } | PatternLook::StripWeave { diagonal } | PatternLook::BasketWeave { diagonal } => {
            row(LookRow::Toggle { label: tr("Diagonal"), on: diagonal }).map(|merge| (json!({"diagonal": *diagonal}), merge))
        }
        PatternLook::Twill { diagonal, disorder } => {
            let diagonal_edit = row(LookRow::Toggle { label: tr("Diagonal"), on: diagonal }).map(|merge| (json!({"diagonal": *diagonal}), merge));
            let disorder_edit = slider_row(&mut row, tr("Disorder"), "disorder", disorder, UNIT_RANGE, 2);
            diagonal_edit.or(disorder_edit)
        }
        PatternLook::FaintCells { darkness } => slider_row(&mut row, tr("Darkness"), "darkness", darkness, UNIT_RANGE, 2),
        PatternLook::Brushed { length, rows, vertical } => {
            let length_edit = slider_row(&mut row, tr("Streak length"), "length", length, PatternLook::SHORTEST_STREAK..=1.0, 3);
            let rows_edit = whole_row(&mut row, tr("Rows"), rows, PatternLook::BRUSHED_ROWS).map(|merge| (json!({"rows": *rows}), merge));
            let vertical_edit = row(LookRow::Toggle { label: tr("Vertical"), on: vertical }).map(|merge| (json!({"vertical": *vertical}), merge));
            length_edit.or(rows_edit).or(vertical_edit)
        }
        PatternLook::RidgedNoise { detail, sharpness } => {
            let detail_edit = whole_row(&mut row, tr("Detail"), detail, PatternLook::SMOOTH_NOISE_COUNTS).map(|merge| (json!({"detail": *detail}), merge));
            let sharpness_edit = slider_row(&mut row, tr("Sharpness"), "sharpness", sharpness, UNIT_RANGE, 2);
            detail_edit.or(sharpness_edit)
        }
        PatternLook::SmoothNoise { detail, stretch } => {
            let detail_edit = whole_row(&mut row, tr("Detail"), detail, PatternLook::SMOOTH_NOISE_COUNTS).map(|merge| (json!({"detail": *detail}), merge));
            let stretch_edit = whole_row(&mut row, tr("Stretch"), stretch, PatternLook::SMOOTH_NOISE_COUNTS).map(|merge| (json!({"stretch": *stretch}), merge));
            detail_edit.or(stretch_edit)
        }
        PatternLook::DomedCells { detail, roundness, variation } => {
            let detail_edit = whole_row(&mut row, tr("Detail"), detail, PatternLook::DOMED_CELLS_DETAIL).map(|merge| (json!({"detail": *detail}), merge));
            let roundness_edit = slider_row(&mut row, tr("Roundness"), "roundness", roundness, UNIT_RANGE, 2);
            let variation_edit = slider_row(&mut row, tr("Variation"), "variation", variation, UNIT_RANGE, 2);
            detail_edit.or(roundness_edit).or(variation_edit)
        }
        PatternLook::Fur { flow, waviness } => {
            let names = FurFlow::ALL.map(|option| tr(option.label()));
            let mut chosen = FurFlow::ALL.iter().position(|option| option == flow).unwrap_or(0);
            let flow_edit = row(LookRow::Choice { label: tr("Flow"), chosen: &mut chosen, options: &names }).map(|merge| {
                *flow = FurFlow::ALL.get(chosen).copied().unwrap_or_default();
                (json!({"flow": *flow}), merge)
            });
            let waviness_edit = slider_row(&mut row, tr("Waviness"), "waviness", waviness, UNIT_RANGE, 2);
            flow_edit.or(waviness_edit)
        }
        PatternLook::SkinPores { pores, pore_size, creases } => {
            let pores_edit = slider_row(&mut row, tr("Pores"), "pores", pores, UNIT_RANGE, 2);
            let size_edit = slider_row(&mut row, tr("Pore size"), "pore_size", pore_size, PatternLook::PORE_SIZES, 2);
            let creases_edit = slider_row(&mut row, tr("Creases"), "creases", creases, UNIT_RANGE, 2);
            pores_edit.or(size_edit).or(creases_edit)
        }
        PatternLook::Moss { coverage, clump_size, grain } => {
            let coverage_edit = slider_row(&mut row, tr("Coverage"), "coverage", coverage, UNIT_RANGE, 2);
            let size_edit = slider_row(&mut row, tr("Clump size"), "clump_size", clump_size, PatternLook::CLUMP_SIZES, 2);
            let grain_edit = slider_row(&mut row, tr("Grain"), "grain", grain, UNIT_RANGE, 2);
            coverage_edit.or(size_edit).or(grain_edit)
        }
        PatternLook::DigitalCamo { blocks, shape, dark, light, layers } => {
            let blocks_edit = whole_row(&mut row, tr("Blocks"), blocks, PatternLook::CAMO_BLOCKS).map(|merge| (json!({"blocks": *blocks}), merge));
            let shape_edit = whole_row(&mut row, tr("Shape size"), shape, PatternLook::CAMO_SHAPES).map(|merge| (json!({"shape": *shape}), merge));
            let dark_edit = slider_row(&mut row, tr("Dark"), "dark", dark, PatternLook::CAMO_SHARES, 2);
            let light_edit = slider_row(&mut row, tr("Light"), "light", light, PatternLook::CAMO_SHARES, 2);
            let layers_edit = whole_row(&mut row, tr("Layers"), layers, PatternLook::CAMO_LAYERS).map(|merge| (json!({"layers": *layers}), merge));
            blocks_edit.or(shape_edit).or(dark_edit).or(light_edit).or(layers_edit)
        }
        PatternLook::Camouflage { coverage, wobble } => {
            let coverage_edit = slider_row(&mut row, tr("Coverage"), "coverage", coverage, UNIT_RANGE, 2);
            let wobble_edit = slider_row(&mut row, tr("Wobble"), "wobble", wobble, UNIT_RANGE, 2);
            coverage_edit.or(wobble_edit)
        }
        PatternLook::Tiles { size, softness, variation } => {
            let size_edit = slider_row(&mut row, tr("Size"), "size", size, PatternLook::TILE_SIZES, 2);
            let softness_edit = slider_row(&mut row, tr("Softness"), "softness", softness, PatternLook::TILE_SOFTNESS, 2);
            let variation_edit = slider_row(&mut row, tr("Variation"), "variation", variation, UNIT_RANGE, 2);
            size_edit.or(softness_edit).or(variation_edit)
        }
        PatternLook::Bricks { mortar, offset, bevel, variation } => {
            let mortar_edit = slider_row(&mut row, tr("Mortar"), "mortar", mortar, PatternLook::MORTAR_WIDTHS, 3);
            let offset_edit = slider_row(&mut row, tr("Offset"), "offset", offset, PatternLook::ROW_OFFSETS, 2);
            let bevel_edit = slider_row(&mut row, tr("Bevel"), "bevel", bevel, PatternLook::TILE_BEVELS, 2);
            let variation_edit = slider_row(&mut row, tr("Variation"), "variation", variation, UNIT_RANGE, 2);
            mortar_edit.or(offset_edit).or(bevel_edit).or(variation_edit)
        }
        PatternLook::RandomTiles { splits, gap, bevel, variation } => {
            let splits_edit = whole_row(&mut row, tr("Splits"), splits, PatternLook::TILE_SPLITS).map(|merge| (json!({"splits": *splits}), merge));
            let gap_edit = slider_row(&mut row, tr("Gap"), "gap", gap, PatternLook::TILE_GAPS, 3);
            let bevel_edit = slider_row(&mut row, tr("Bevel"), "bevel", bevel, PatternLook::TILE_BEVELS, 2);
            let variation_edit = slider_row(&mut row, tr("Variation"), "variation", variation, UNIT_RANGE, 2);
            splits_edit.or(gap_edit).or(bevel_edit).or(variation_edit)
        }
        PatternLook::Hexagons { outline, gap, fill, variation } => {
            let outline_edit = slider_row(&mut row, tr("Outline"), "outline", outline, PatternLook::HEXAGON_OUTLINES, 3);
            let gap_edit = slider_row(&mut row, tr("Corner gap"), "gap", gap, PatternLook::HEXAGON_GAPS, 3);
            let fill_edit = slider_row(&mut row, tr("Fill"), "fill", fill, UNIT_RANGE, 2);
            let variation_edit = slider_row(&mut row, tr("Variation"), "variation", variation, UNIT_RANGE, 2);
            outline_edit.or(gap_edit).or(fill_edit).or(variation_edit)
        }
        PatternLook::TreadPlate { bars, length, width, base, grain } => {
            let bars_edit = whole_row(&mut row, tr("Bars"), bars, PatternLook::TREAD_BARS).map(|merge| (json!({"bars": *bars}), merge));
            let length_edit = slider_row(&mut row, tr("Bar length"), "length", length, PatternLook::BAR_LENGTHS, 2);
            let width_edit = slider_row(&mut row, tr("Bar width"), "width", width, PatternLook::BAR_WIDTHS, 3);
            let base_edit = slider_row(&mut row, tr("Plate height"), "base", base, PatternLook::PLATE_BASES, 2);
            let grain_edit = slider_row(&mut row, tr("Mottling"), "grain", grain, PatternLook::PLATE_GRAINS, 2);
            bars_edit.or(length_edit).or(width_edit).or(base_edit).or(grain_edit)
        }
        PatternLook::StripFlooring { rows, boards, gap, variation } => {
            let rows_edit = whole_row(&mut row, tr("Rows"), rows, PatternLook::BOARD_ROWS).map(|merge| (json!({"rows": *rows}), merge));
            let boards_edit = whole_row(&mut row, tr("Boards"), boards, PatternLook::BOARDS).map(|merge| (json!({"boards": *boards}), merge));
            let gap_edit = slider_row(&mut row, tr("Gap"), "gap", gap, PatternLook::BOARD_GAPS, 3);
            let variation_edit = slider_row(&mut row, tr("Variation"), "variation", variation, UNIT_RANGE, 2);
            rows_edit.or(boards_edit).or(gap_edit).or(variation_edit)
        }
        PatternLook::Herringbone { zigzags, length, gap, variation } => {
            let zigzags_edit = whole_row(&mut row, tr("Zig-zags"), zigzags, PatternLook::ZIGZAGS).map(|merge| (json!({"zigzags": *zigzags}), merge));
            let length_edit = whole_row(&mut row, tr("Plank length"), length, PatternLook::PLANK_LENGTHS).map(|merge| (json!({"length": *length}), merge));
            let gap_edit = slider_row(&mut row, tr("Gap"), "gap", gap, PatternLook::BOARD_GAPS, 3);
            let variation_edit = slider_row(&mut row, tr("Variation"), "variation", variation, UNIT_RANGE, 2);
            zigzags_edit.or(length_edit).or(gap_edit).or(variation_edit)
        }
        PatternLook::GooseEye { bands, width, threads } => {
            let bands_edit = whole_row(&mut row, tr("Bands"), bands, PatternLook::BANDS).map(|merge| (json!({"bands": *bands}), merge));
            let width_edit = slider_row(&mut row, tr("Band width"), "width", width, PatternLook::BAND_WIDTHS, 2);
            bands_edit.or(width_edit).or(threads_row(&mut row, threads))
        }
        PatternLook::DiamondBrocade { width, length, split, threads } => {
            let width_edit = slider_row(&mut row, tr("Arm width"), "width", width, PatternLook::ARM_WIDTHS, 3);
            let length_edit = slider_row(&mut row, tr("Arm length"), "length", length, PatternLook::ARM_LENGTHS, 3);
            let split_edit = slider_row(&mut row, tr("Split"), "split", split, PatternLook::SPLITS, 3);
            width_edit.or(length_edit).or(split_edit).or(threads_row(&mut row, threads))
        }
        PatternLook::Houndstooth { teeth, threads } => {
            let teeth_edit = whole_row(&mut row, tr("Teeth"), teeth, PatternLook::TEETH).map(|merge| (json!({"teeth": *teeth}), merge));
            teeth_edit.or(threads_row(&mut row, threads))
        }
        PatternLook::Chevron { columns, dash, threads } => {
            let columns_edit = whole_row(&mut row, tr("Columns"), columns, PatternLook::CHEVRON_COLUMNS).map(|merge| (json!({"columns": *columns}), merge));
            let dash_edit = whole_row(&mut row, tr("Dash length"), dash, PatternLook::DASHES).map(|merge| (json!({"dash": *dash}), merge));
            columns_edit.or(dash_edit).or(threads_row(&mut row, threads))
        }
        PatternLook::Knit { fuzz, slant, wander } => {
            let fuzz_edit = slider_row(&mut row, tr("Fuzz"), "fuzz", fuzz, UNIT_RANGE, 2);
            let slant_edit = slider_row(&mut row, tr("Slant"), "slant", slant, PatternLook::KNIT_SLANTS, 2);
            let wander_edit = slider_row(&mut row, tr("Wander"), "wander", wander, UNIT_RANGE, 2);
            fuzz_edit.or(slant_edit).or(wander_edit)
        }
        PatternLook::Checker { variation, dark } => {
            let variation_edit = slider_row(&mut row, tr("Variation"), "variation", variation, UNIT_RANGE, 2);
            let dark_edit = slider_row(&mut row, tr("Dark squares"), "dark", dark, UNIT_RANGE, 2);
            variation_edit.or(dark_edit)
        }
        PatternLook::Stripes { width, softness, slant } => {
            let width_edit = slider_row(&mut row, tr("Width"), "width", width, UNIT_RANGE, 2);
            let softness_edit = slider_row(&mut row, tr("Softness"), "softness", softness, PatternLook::STRIPE_SOFTNESS, 2);
            let range = PatternLook::STRIPE_SLANTS;
            let mut value = *slant as f32;
            let slant_edit = row(LookRow::Slider { label: tr("Slant"), value: &mut value, range: *range.start() as f32..=*range.end() as f32, decimals: 0 })
                .map(|merge| {
                    *slant = (value.round() as i32).clamp(*range.start(), *range.end());
                    (json!({"slant": *slant}), merge)
                });
            width_edit.or(softness_edit).or(slant_edit)
        }
        PatternLook::HalftoneDots { dots, size, tone } => {
            let dots_edit = whole_row(&mut row, tr("Dots"), dots, PatternLook::HALFTONE_DOTS).map(|merge| (json!({"dots": *dots}), merge));
            let size_edit = slider_row(&mut row, tr("Dot size"), "size", size, PatternLook::DOT_SIZES, 3);
            let names = HalftoneTone::ALL.map(|option| tr(option.label()));
            let mut chosen = HalftoneTone::ALL.iter().position(|option| option == tone).unwrap_or(0);
            let tone_edit = row(LookRow::Choice { label: tr("Tone"), chosen: &mut chosen, options: &names }).map(|merge| {
                *tone = HalftoneTone::ALL.get(chosen).copied().unwrap_or_default();
                (json!({"tone": *tone}), merge)
            });
            dots_edit.or(size_edit).or(tone_edit)
        }
        PatternLook::WaveScales { rings, line, outline, shade } => {
            let rings_edit = whole_row(&mut row, tr("Rings"), rings, PatternLook::SCALE_RINGS).map(|merge| (json!({"rings": *rings}), merge));
            let line_edit = slider_row(&mut row, tr("Line width"), "line", line, PatternLook::RING_LINES, 2);
            let outline_edit = slider_row(&mut row, tr("Outline"), "outline", outline, PatternLook::SCALE_OUTLINES, 2);
            let shade_edit = slider_row(&mut row, tr("Shade"), "shade", shade, UNIT_RANGE, 2);
            rings_edit.or(line_edit).or(outline_edit).or(shade_edit)
        }
        PatternLook::Gradient { direction, mirror, curve } => {
            let names = RampDirection::ALL.map(|option| tr(option.label()));
            let mut chosen = RampDirection::ALL.iter().position(|option| option == direction).unwrap_or(0);
            let direction_edit = row(LookRow::Choice { label: tr("Direction"), chosen: &mut chosen, options: &names }).map(|merge| {
                *direction = RampDirection::ALL.get(chosen).copied().unwrap_or_default();
                (json!({"direction": *direction}), merge)
            });
            let mirror_edit = row(LookRow::Toggle { label: tr("Mirror"), on: mirror }).map(|merge| (json!({"mirror": *mirror}), merge));
            let curve_edit = slider_row(&mut row, tr("Curve"), "curve", curve, PatternLook::RAMP_CURVES, 2);
            direction_edit.or(mirror_edit).or(curve_edit)
        }
        PatternLook::RoundGradient { around, centre_x, centre_y, angle, radius } => {
            let around_edit = row(LookRow::Toggle { label: tr("Around the centre"), on: around }).map(|merge| (json!({"around": *around}), merge));
            let x_edit = slider_row(&mut row, tr("Centre across"), "centre_x", centre_x, UNIT_RANGE, 2);
            let y_edit = slider_row(&mut row, tr("Centre down"), "centre_y", centre_y, UNIT_RANGE, 2);
            let angle_edit = slider_row(&mut row, tr("Angle"), "angle", angle, PatternLook::ROUND_ANGLES, 0);
            let radius_edit = slider_row(&mut row, tr("Radius"), "radius", radius, PatternLook::ROUND_RADII, 2);
            around_edit.or(x_edit).or(y_edit).or(angle_edit).or(radius_edit)
        }
    };
    edited.look = Some(look);
    edit
}

/// A whole-number slider over `range` through `row`
fn whole_row(row: &mut impl FnMut(LookRow<'_>) -> Option<bool>, label: &str, count: &mut u32, range: std::ops::RangeInclusive<u32>) -> Option<bool> {
    let mut value = *count as f32;
    let merge = row(LookRow::Slider { label, value: &mut value, range: *range.start() as f32..=*range.end() as f32, decimals: 0 })?;
    *count = (value.round() as u32).clamp(*range.start(), *range.end());
    Some(merge)
}

/// A slider over `range` with `decimals` decimals through `row`, its edit keyed `key` as `look` takes it
fn slider_row(
    row: &mut impl FnMut(LookRow<'_>) -> Option<bool>,
    label: &str,
    key: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    decimals: usize,
) -> Option<(Value, bool)> {
    row(LookRow::Slider { label, value, range, decimals }).map(|merge| (json!({ key: *value }), merge))
}

/// The woven-thread shading row the print looks share
fn threads_row(row: &mut impl FnMut(LookRow<'_>) -> Option<bool>, threads: &mut f32) -> Option<(Value, bool)> {
    slider_row(row, tr("Thread shading"), "threads", threads, UNIT_RANGE, 2)
}

/// The settings of `pattern`: its attributes, resolution, parameters and, for the Tile Generator, its image inputs
pub(crate) fn pattern_properties(app: &mut TextureCraftApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural) {
    let id = |name: &str| format!("pattern_{name}_{}", target.salt);
    section(ui, &id("attributes"), tr("Attributes"), false, |ui| attributes(ui, pattern.kind));
    section(ui, &id("resolution"), tr("Resolution"), false, |ui| resolution(app, ui, target, pattern));
    section(ui, &id("parameters"), tr("Parameters"), true, |ui| {
        seed_row(app, ui, target, pattern);
        match pattern.tile.as_deref() {
            Some(tile) => tile_parameters(app, ui, target, pattern, tile),
            None => pattern_parameters(app, ui, target, pattern),
        }
        restore_row(app, ui, target, pattern);
    });
    if let Some(tile) = pattern.tile.as_deref() {
        section(ui, &id("inputs"), tr("Image inputs"), false, |ui| image_inputs(app, ui, target, pattern, tile));
    }
}

/// A Tile Generator under a slot whose rows already show its scale, contrast, seed and resolution: its own parameters and image inputs
pub(crate) fn tile_generator_sections(app: &mut TextureCraftApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural, tile: &TileGenerator) {
    let id = |name: &str| format!("pattern_{name}_{}", target.salt);
    section(ui, &id("parameters"), tr("Parameters"), true, |ui| {
        tile_parameters(app, ui, target, pattern, tile);
        restore_row(app, ui, target, pattern);
    });
    section(ui, &id("inputs"), tr("Image inputs"), false, |ui| image_inputs(app, ui, target, pattern, tile));
}

/// Restore defaults, on the right
fn restore_row(app: &mut TextureCraftApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(tr("Restore defaults")).clicked() {
                restore_defaults(app, target, pattern);
            }
        });
    });
}

/// Sends `pattern` again (its kind, scale, seed, contrast, balance and invert) with `extra` to its fill
pub(crate) fn send(app: &mut TextureCraftApp, target: &PatternTarget, pattern: &Procedural, extra: Value) {
    let mut params = target.base.clone();
    let fields = json!({
        "procedural": pattern.kind.label(),
        "scale": pattern.scale,
        "seed": pattern.seed,
        "contrast": pattern.contrast,
        "balance": pattern.balance,
        "invert": pattern.invert,
    });
    if let (Some(params), Value::Object(fields), Value::Object(extra)) = (params.as_object_mut(), fields, extra) {
        params.extend(fields);
        params.extend(extra);
    }
    app.run(target.command, params);
}

/// What a pattern makes, its category and its tags (read only)
fn attributes(ui: &mut Ui, kind: ProceduralKind) {
    let tokens = Tokens::get(ui.ctx());
    let description = match kind {
        ProceduralKind::TileGenerator => tr("Shapes laid out in a grid of tiles: rows, offsets, random size, rotation and brightness."),
        _ => tr("A procedural pattern mixing two values."),
    };
    let tags = [tr("pattern"), tr(kind.label()), tr("grayscale")].join(", ");
    for (key, value) in [(tr("Description"), description), (tr("Category"), tr("Patterns")), (tr("Tags"), tags.as_str())] {
        ui.horizontal_top(|ui| {
            ui.add_sized([ATTRIBUTE_KEY_WIDTH, 0.0], egui::Label::new(RichText::new(key).color(tokens.text_dim)));
            ui.add(egui::Label::new(value).wrap());
        });
    }
}

/// What the pattern's resolution is based on, the factor applied to it, and the size it comes to
fn resolution(app: &mut TextureCraftApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural) {
    let tokens = Tokens::get(ui.ctx());
    let current = pattern.resolution;
    combo(ui, tr("Resolution"), tr(current.mode.label()), |ui| {
        for mode in ResolutionMode::ALL {
            if ui.selectable_label(mode == current.mode, tr(mode.label())).clicked() {
                send(app, target, pattern, json!({"resolution": format!("{mode:?}")}));
            }
        }
    })
    .on_hover_text(tr("Auto and UV tile use the UV tile's resolution, Texture set the texture set's, Custom a size of its own."));
    if current.mode == ResolutionMode::Custom {
        combo(ui, tr("Size"), format!("{0} × {0}", current.custom), |ui| {
            for size in OutputResolution::CUSTOM_SIZES {
                if ui.selectable_label(size == current.custom, format!("{size} × {size}")).clicked() {
                    send(app, target, pattern, json!({"customResolution": size}));
                }
            }
        });
    }
    combo(ui, tr("Factor"), factor_label(current.factor), |ui| {
        for factor in OutputResolution::FACTORS {
            if ui.selectable_label(factor == current.factor, factor_label(factor)).clicked() {
                send(app, target, pattern, json!({"resolutionFactor": factor}));
            }
        }
    })
    .on_hover_text(tr("Scales the base resolution: below 1 the pattern is drawn coarser and smoothed back up."));

    let Ok(texture_set) = app.session.doc.project.texture_set(app.session.ts()) else { return };
    let size_label = output_size_label(&current, texture_set);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Output size")).color(tokens.text_dim));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(size_label));
    });
}

/// The seed with a button that picks a new one and a pencil that opens a field to type it
fn seed_row(app: &mut TextureCraftApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural) {
    let typing_id = ui.make_persistent_id(("pattern_seed_typing", &target.salt));
    let mut typing = ui.data(|data| data.get_temp::<bool>(typing_id)).unwrap_or(false);
    ui.horizontal(|ui| {
        ui.label(tr("Seed"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.selectable_label(typing, ic::PENCIL_SIMPLE).on_hover_text(tr("Type the seed")).clicked() {
                typing = !typing;
            }
            if typing {
                let mut typed = pattern.seed;
                let field = ui.add(egui::DragValue::new(&mut typed).speed(1.0));
                if field.changed() {
                    let merge = field.dragged() && !field.drag_started();
                    send(app, target, &Procedural { seed: typed, ..pattern.clone() }, json!({"merge": merge}));
                }
            } else if ui.button(tr("Random")).on_hover_text(trf("Seed {seed}", &[("seed", &pattern.seed)])).clicked() {
                send(app, target, &Procedural { seed: random_seed(pattern.seed), ..pattern.clone() }, json!({}));
            }
        });
    });
    ui.data_mut(|data| data.insert_temp(typing_id, typing));
}

/// Scale, contrast, invert and the look's rows of a pattern other than the Tile Generator (a look takes whole-number scales)
fn pattern_parameters(app: &mut TextureCraftApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural) {
    let mut edited = pattern.clone();
    let invert_edit = ui.checkbox(&mut edited.invert, tr("Invert")).changed().then_some(false);
    let scale_edit = match look_scale_range(pattern) {
        Some(scales) => slider_edit(ui, tr("Pattern scale"), &mut edited.scale, scales, 0).inspect(|_| edited.scale = edited.scale.round()),
        None => slider_edit(ui, tr("Pattern scale"), &mut edited.scale, SCALE_RANGE, 1),
    };
    let contrast_edit = slider_edit(ui, tr("Contrast"), &mut edited.contrast, CONTRAST_RANGE, 2);
    if let Some(merge) = invert_edit.or(scale_edit).or(contrast_edit) {
        send(app, target, &edited, json!({"merge": merge}));
    }

    let look_edit = look_rows(&mut edited, |row| match row {
        LookRow::Slider { label, value, range, decimals } => slider_edit(ui, label, value, range, decimals),
        LookRow::Toggle { label, on } => ui.checkbox(on, label).changed().then_some(false),
        LookRow::Choice { label, chosen, options } => {
            let before = *chosen;
            combo(ui, label, options[before], |ui| {
                for (index, option) in options.iter().enumerate() {
                    ui.selectable_value(chosen, index, *option);
                }
            });
            (*chosen != before).then_some(false)
        }
    });
    if let Some((look, merge)) = look_edit {
        send(app, target, pattern, json!({"look": look, "merge": merge}));
    }
}

/// Puts the pattern's parameters and resolution back to the defaults of its kind; its image inputs stay
fn restore_defaults(app: &mut TextureCraftApp, target: &PatternTarget, pattern: &Procedural) {
    let defaults = if pattern.active_look().is_some() { Procedural::with_look(pattern.kind) } else { Procedural::new(pattern.kind) };
    let mut extra = json!({
        "resolution": format!("{:?}", defaults.resolution.mode),
        "customResolution": defaults.resolution.custom,
        "resolutionFactor": defaults.resolution.factor,
    });

    // A pattern with a look goes back to its look's defaults; one saved before its kind had a look keeps its drawing
    if defaults.look.is_some() {
        extra["lookDefaults"] = json!(true);
    }

    // The images stay: Restore defaults puts back the parameters, not the inputs
    if let Some(tile) = pattern.tile.as_deref() {
        extra["tileDefaults"] = json!(true);
        extra["tile"] = json!({"inputs": tile.inputs, "backgroundImage": tile.background_image});
    }
    send(app, target, &defaults, extra);
}

/// The Tile Generator's settings, in the reference app's sections
fn tile_parameters(app: &mut TextureCraftApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural, tile: &TileGenerator) {
    let mut edits = TileEdits::default();
    let mut invert = pattern.invert;
    if ui.checkbox(&mut invert, tr("Invert")).changed() {
        edits.merge = Some(false);
    }
    edits.slider(ui, tr("Position"), "position", tile.position, 0.0..=1.0);
    edits.slider(ui, tr("Contrast"), "contrast", tile.contrast, 0.0..=1.0);
    let mut amount = tile.amount;
    let mut amount_edit = None;
    for (label, count) in [tr("X amount"), tr("Y amount")].into_iter().zip(amount.iter_mut()) {
        let mut shown = *count as f32;
        if let Some(merge) = slider_edit(ui, label, &mut shown, *TileGenerator::AMOUNT.start() as f32..=*TileGenerator::AMOUNT.end() as f32, 0) {
            *count = shown.round() as u32;
            amount_edit = Some(merge);
        }
    }
    if let Some(merge) = amount_edit {
        edits.set("amount", json!(amount), merge);
    }
    edits.check(ui, tr("Non-square expansion"), "nonSquareExpansion", tile.non_square_expansion);

    let id = |name: &str| format!("tile_{name}_{}", target.salt);
    ui.indent(id("sections"), |ui| {
        section(ui, &id("pattern"), tr("Pattern"), false, |ui| shape_section(ui, &mut edits, tile));
        section(ui, &id("size"), tr("Size"), false, |ui| size_section(ui, &mut edits, tile));
        section(ui, &id("position"), tr("Position"), false, |ui| position_section(ui, &mut edits, tile));
        section(ui, &id("rotation"), tr("Rotation"), false, |ui| {
            edits.angle(ui, tr("Rotation"), "rotation", tile.rotation);
            edits.slider(ui, tr("Rotation random"), "rotationRandom", tile.rotation_random, 0.0..=1.0);
        });
        section(ui, &id("color"), tr("Color"), false, |ui| color_section(ui, &mut edits, tile));
    });

    if let Some(merge) = edits.merge {
        let edited = (invert != pattern.invert).then(|| Procedural { invert, ..pattern.clone() });
        send(app, target, edited.as_ref().unwrap_or(pattern), json!({"tile": Value::Object(edits.settings), "merge": merge}));
    }
}

/// The shape each tile draws and how it is turned and mirrored
fn shape_section(ui: &mut Ui, edits: &mut TileEdits, tile: &TileGenerator) {
    edits.choice(ui, tr("Type"), "shape", tile.shape, &TileShape::ALL, TileShape::label);
    for (index, (label, size)) in [tr("Resolution X"), tr("Resolution Y")].into_iter().zip(tile.shape_resolution).enumerate() {
        combo(ui, label, size.to_string(), |ui| {
            for option in TileGenerator::SHAPE_RESOLUTIONS {
                if ui.selectable_label(option == size, option.to_string()).clicked() {
                    let mut resolution = tile.shape_resolution;
                    if let Some(side) = resolution.get_mut(index) {
                        *side = option;
                    }
                    edits.set("shapeResolution", json!(resolution), false);
                }
            }
        });
    }
    edits.slider(ui, tr("Specific"), "specific", tile.specific, 0.0..=1.0);
    edits.angle(ui, tr("Angle"), "shapeAngle", tile.shape_angle);
    edits.slider(ui, tr("Scale"), "shapeScale", tile.shape_scale, 0.0..=1.0);
    edits.pair(ui, [tr("Size X"), tr("Size Y")], "shapeSize", tile.shape_size, 0.0..=1.0);
    edits.count(ui, tr("Tiling"), "shapeTiling", tile.shape_tiling, TileGenerator::SHAPE_TILING);
    edits.check(ui, tr("Rotation 45°"), "shapeDiagonal", tile.shape_diagonal);
    edits.check(ui, tr("Non-square expansion"), "shapeNonSquareExpansion", tile.shape_non_square_expansion);
    edits.choice(ui, tr("Input distribution"), "inputDistribution", tile.input_distribution, &TileInputDistribution::ALL, TileInputDistribution::label);
    combo(ui, tr("Rotation"), format!("{}°", u32::from(tile.quarter_turns) * 90), |ui| {
        for turns in 0..4u8 {
            if ui.selectable_label(turns == tile.quarter_turns, format!("{}°", u32::from(turns) * 90)).clicked() {
                edits.set("quarterTurns", json!(turns), false);
            }
        }
    });
    edits.slider(ui, tr("Rotation random"), "quarterTurnRandom", tile.quarter_turn_random, 0.0..=1.0);
    edits.check(ui, tr("Quincunx flip"), "quincunxFlip", tile.quincunx_flip);
    edits.slider(ui, tr("Symmetry random"), "symmetryRandom", tile.symmetry_random, 0.0..=1.0);
    edits.choice(ui, tr("Symmetry mode"), "symmetry", tile.symmetry, &TileSymmetry::ALL, TileSymmetry::label);
}

/// How big each shape is: the controls of its size mode, then scale and its randomness
fn size_section(ui: &mut Ui, edits: &mut TileEdits, tile: &TileGenerator) {
    edits.choice(ui, tr("Size mode"), "sizeMode", tile.size_mode, &TileSizeMode::ALL, TileSizeMode::label);
    edits.pair(ui, [tr("Middle size horizontal"), tr("Middle size vertical")], "middleSize", tile.middle_size, 0.0..=1.0);
    match tile.size_mode {
        TileSizeMode::NormalInterstice => {
            // Each axis's gap, then its randomness, as the reference lists them
            let (mut gap, mut random) = (tile.interstice, tile.interstice_random);
            let mut gap_edit = None;
            let mut random_edit = None;
            let labels = [(tr("Interstice X"), tr("Interstice X random")), (tr("Interstice Y"), tr("Interstice Y random"))];
            for ((gap_label, random_label), (gap, random)) in labels.into_iter().zip(gap.iter_mut().zip(random.iter_mut())) {
                gap_edit = gap_edit.or(slider_edit(ui, gap_label, gap, 0.0..=1.0, 2));
                random_edit = random_edit.or(slider_edit(ui, random_label, random, 0.0..=1.0, 2));
            }
            if let Some(merge) = gap_edit {
                edits.set("interstice", json!(gap), merge);
            }
            if let Some(merge) = random_edit {
                edits.set("intersticeRandom", json!(random), merge);
            }
        }
        TileSizeMode::NormalSize => edits.pair(ui, [tr("Size X"), tr("Size Y")], "size", tile.size, 0.0..=1.0),

        // The shape is the largest square its cell holds: no size of its own
        TileSizeMode::KeepRatio => {}
        TileSizeMode::Absolute => edits.pair(ui, [tr("Size X"), tr("Size Y")], "sizeAbsolute", tile.size_absolute, 0.0..=1.0),
        TileSizeMode::Pixel => edits.pair(ui, [tr("Size X"), tr("Size Y")], "sizePixel", tile.size_pixel, 0.0..=TileGenerator::MAX_SIZE_PIXELS),
    }
    if matches!(tile.size_mode, TileSizeMode::Absolute | TileSizeMode::Pixel) {
        edits.pair(ui, [tr("Size random X"), tr("Size random Y")], "sizeRandom", tile.size_random, 0.0..=1.0);
    }
    edits.slider(ui, tr("Scale"), "scale", tile.scale, 0.0..=TileGenerator::MAX_SCALE);
    edits.slider(ui, tr("Scale random"), "scaleRandom", tile.scale_random, 0.0..=1.0);
    edits.count(ui, tr("Scale random seed"), "scaleRandomSeed", tile.scale_random_seed, 0..=TileGenerator::MAX_RANDOM_SEED);
}

/// Where each shape sits: the row offset, its randomness and the shift of the whole grid
fn position_section(ui: &mut Ui, edits: &mut TileEdits, tile: &TileGenerator) {
    edits.slider(ui, tr("Offset"), "offset", tile.offset, 0.0..=1.0);
    edits.slider(ui, tr("Offset random"), "offsetRandom", tile.offset_random, 0.0..=1.0);
    edits.count(ui, tr("Offset random seed"), "offsetRandomSeed", tile.offset_random_seed, 0..=TileGenerator::MAX_RANDOM_SEED);
    edits.check(ui, tr("Vertical offset"), "verticalOffset", tile.vertical_offset);
    edits.pair(ui, [tr("Position random X"), tr("Position random Y")], "positionRandom", tile.position_random, 0.0..=1.0);
    edits.pair(ui, [tr("Global offset X"), tr("Global offset Y")], "globalOffset", tile.global_offset, 0.0..=1.0);
}

/// Each shape's brightness, the tiles hidden and how overlapping shapes combine
fn color_section(ui: &mut Ui, edits: &mut TileEdits, tile: &TileGenerator) {
    edits.gray(ui, tr("Color"), "color", tile.color);
    edits.slider(ui, tr("Luminance random"), "luminanceRandom", tile.luminance_random, 0.0..=1.0);
    edits.check(ui, tr("Luminance by number"), "luminanceByNumber", tile.luminance_by_number);
    edits.check(ui, tr("Luminance by scale"), "luminanceByScale", tile.luminance_by_scale);
    edits.check(ui, tr("Checker mask"), "checkerMask", tile.checker_mask);
    edits.check(ui, tr("Horizontal mask"), "horizontalMask", tile.horizontal_mask);
    edits.check(ui, tr("Vertical mask"), "verticalMask", tile.vertical_mask);
    edits.slider(ui, tr("Random mask"), "randomMask", tile.random_mask, 0.0..=1.0);
    edits.check(ui, tr("Invert mask"), "invertMask", tile.invert_mask);
    edits.choice(ui, tr("Blending"), "blending", tile.blending, &TileBlending::ALL, TileBlending::label);
    edits.gray(ui, tr("Background"), "background", tile.background);
    edits.slider(ui, tr("Global opacity"), "opacity", tile.opacity, 0.0..=1.0);
    edits.check(ui, tr("Reverse rendering order"), "reverseOrder", tile.reverse_order);
}

/// The images the Tile Generator can draw in its tiles, and the one under them
fn image_inputs(app: &mut TextureCraftApp, ui: &mut Ui, target: &PatternTarget, pattern: &Procedural, tile: &TileGenerator) {
    let tokens = Tokens::get(ui.ctx());
    let mut inputs = tile.inputs.clone();
    let mut changed = false;
    for index in 0..TileGenerator::MAX_INPUTS {
        let current = inputs.get(index).cloned();
        let label = trf("Pattern input {number}", &[("number", &(index + 1))]);
        if let Some(picked) = input_slot(app, ui, &label, current.as_deref()) {
            match (picked, inputs.get_mut(index)) {
                (Some(name), Some(slot)) => *slot = name,
                (Some(name), None) => inputs.push(name),
                (None, Some(_)) => {
                    inputs.remove(index);
                }
                (None, None) => {}
            }
            changed = true;
        }

        // Inputs fill in order: one empty slot after the last image
        if current.is_none() {
            break;
        }
    }
    if changed {
        send(app, target, pattern, json!({"tile": {"inputs": inputs}}));
    }
    if let Some(picked) = input_slot(app, ui, tr("Background"), tile.background_image.as_deref()) {
        send(app, target, pattern, json!({"tile": {"backgroundImage": picked}}));
    }
    if tile.shape != TileShape::Image {
        ui.label(RichText::new(tr("The pattern inputs are drawn when the shape type is Custom image input.")).size(NOTE_FONT_SIZE).color(tokens.text_dim));
    }
}

/// One image input: its name and image, a menu to pick another and a button that empties it. `Some(pick)` when changed (`None`: emptied)
fn input_slot(app: &mut TextureCraftApp, ui: &mut Ui, label: &str, current: Option<&str>) -> Option<Option<String>> {
    let tokens = Tokens::get(ui.ctx());
    let mut picked = None;
    let group = ui.group(|ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(label).strong());
                ui.label(RichText::new(current.unwrap_or(tr("Empty"))).size(NOTE_FONT_SIZE).color(tokens.text_dim));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if current.is_some() && ui.button(ic::X).on_hover_text(tr("Empty this input")).clicked() {
                    picked = Some(None);
                }
                ui.menu_button(ic::IMAGE, |ui| {
                    if let Some(name) = image_menu(app, ui) {
                        picked = Some(Some(name));
                    }
                })
                .response
                .on_hover_text(tr("Pick an image"));
            });
        });
    });
    if let Some(name) = image_drop(ui, &group.response) {
        picked = Some(Some(name));
    }
    picked
}
