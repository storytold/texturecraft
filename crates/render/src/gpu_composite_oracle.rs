//! The CPU oracle for GPU compositor tests, shared by the GPU port packages (Package 0).
//!
//! [`assert_matches_cpu`] composites a project on the CPU (`compose::eval`, the reference the
//! export also uses) and on the GPU, and compares every display map the GPU program writes, the
//! mask preview of one layer, and optionally a partial update against the full one. Tolerances
//! follow plan section 6; never loosen them, investigate instead. [`compile_effects`] checks
//! which material and mask effects can compile on the GPU.
// Test support: failing loudly is the point, and the packages use the helpers as they port
#![allow(clippy::unwrap_used, clippy::panic, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use texturecraft_compose::eval::{Composite, Inputs, composite_tiles, mask_image_sized};
use texturecraft_compose::{BakedMaps, DisplayKind, ImageStore, PixelStore, tile_bytes};
use texturecraft_core::{Channel, ContentsOffset, Effect, EffectKind, Fill, Layer, LayerId, LayerKind, Mask, MaskBackground, Project, Source, TextureSet};
use texturecraft_geom::{Mesh, UvGBuffer};
use texturecraft_texel::TILE;

use super::{CompositeProgram, CompositeRegion};
use crate::headless::Headless;
use crate::readback::Readback;

/// A `kind` generator on the earlier model (no wear, section, light or kind controls), the one
/// the GPU composes; [`texturecraft_core::Generator::new`] gives the reference app's controls,
/// which compose on the CPU
pub(crate) fn earlier_generator(kind: texturecraft_core::GeneratorKind) -> texturecraft_core::Generator {
    texturecraft_core::Generator { wear: None, section: None, light: None, controls: None, ..texturecraft_core::Generator::new(kind) }
}

/// The GPU for an oracle test, with the same adapter requirement as the viewport tests.
pub(crate) fn headless() -> Option<Headless> {
    Headless::for_required_tests()
}

#[path = "gpu_composite_oracle/oracle_case.rs"]
mod oracle_case;
#[path = "gpu_composite_oracle/tolerance.rs"]
mod tolerance;

pub(crate) use oracle_case::OracleCase;
pub(crate) use tolerance::Tolerance;

/// Composite `case` on the CPU and the GPU and panic, naming `label`, where they differ beyond
/// `tolerance`: every display map the GPU program writes, then the mask preview and the partial
/// update when the case asks for them. The texture set's sides must be multiples of the tile.
pub(crate) fn assert_matches_cpu(gpu: &mut Headless, case: &OracleCase, tolerance: Tolerance, label: &str) {
    let set = &case.project.texture_sets[case.ts];
    let (width, height) = set.size();
    assert!(width.is_multiple_of(TILE) && height.is_multiple_of(TILE), "{label}: oracle sets are whole tiles");
    let gbuf = Arc::new(UvGBuffer::new(case.mesh, set.material, width, height));
    let channels: Vec<Channel> = set.channels.iter().map(|&(channel, _)| channel).collect();
    let inputs = Inputs {
        project: case.project,
        ts: case.ts,
        mesh: case.mesh,
        gbuf: &gbuf,
        pixels: case.pixels,
        baked: case.baked,
        block_scales: set.block_scales(),
        preview: None,
        images: case.images,
        bounds: case.mesh.bounds(),
    };
    let tiles: Vec<(u32, u32)> = (0..height / TILE).flat_map(|ty| (0..width / TILE).map(move |tx| (tx, ty))).collect();

    // A UV tile atlas's displays read the bakes and tile scales per block, as the session's do
    let mut oracle = Composite { block_scales: set.block_scales(), ..Composite::with_size(&channels, width, height) };
    composite_tiles(&inputs, &mut oracle, &tiles);

    let sets: Vec<_> = case.project.texture_sets.iter().map(|set| (set.size(), set.material)).collect();
    let materials = case.project.texture_sets.iter().map(|set| set.material + 1).max().unwrap_or(1);
    gpu.renderer.set_texture_sets(&gpu.device, &gpu.queue, &sets, materials);
    let mut program = CompositeProgram::try_compile_region(case.project, case.pixels, case.ts, None).unwrap_or_else(|reason| panic!("{label}: {reason}"));
    program.set_surface_inputs(case.mesh, &gbuf, Some(case.baked)).unwrap_or_else(|reason| panic!("{label}: {reason}"));
    program.set_tile_images(case.images);
    gpu.renderer.composite_on_gpu(&gpu.device, &gpu.queue, case.ts, &program).unwrap_or_else(|error| panic!("{label}: {error}"));
    let kinds: Vec<DisplayKind> = DisplayKind::ALL.into_iter().filter(|&kind| program.writes_display(kind)).collect();
    let read = |gpu: &Headless, kind: DisplayKind| {
        let texture = gpu.renderer.display_textures()[case.ts][kind as usize];
        let (w, h, bytes) = Readback::blocking(&gpu.device, &gpu.queue, texture).unwrap_or_else(|| panic!("{label}: {kind:?} readback"));

        // A neutral or fully covered constant program displays one texel
        if (w, h) == (1, 1) { bytes.repeat((width * height) as usize) } else { bytes }
    };
    let full: Vec<Vec<u8>> = kinds.iter().map(|&kind| read(&*gpu, kind)).collect();
    for (&kind, actual) in kinds.iter().zip(&full) {
        let bytes = kind.bytes_per_texel();
        let mut expected = vec![0; actual.len()];
        for &(tx, ty) in &tiles {
            let tile = tile_bytes(&oracle, case.baked, texturecraft_core::AoMixing::Multiply, kind, tx, ty);
            for (y, row) in tile.chunks_exact(TILE as usize * bytes).enumerate() {
                let start = ((ty * TILE + y as u32) * width + tx * TILE) as usize * bytes;
                expected[start..start + row.len()].copy_from_slice(row);
            }
        }
        compare(actual, &expected, kind, tolerance, &format!("{label} {kind:?}"));
    }

    if let Some(region) = case.region {
        program.region = Some(region);
        gpu.renderer.composite_on_gpu(&gpu.device, &gpu.queue, case.ts, &program).unwrap_or_else(|error| panic!("{label}: {error}"));
        for (&kind, full) in kinds.iter().zip(&full) {
            let partial = read(&*gpu, kind);
            compare(&partial, full, kind, Tolerance { lsb: 1, flips: 0, ..tolerance }, &format!("{label} {kind:?} partial update"));
        }
    }

    if let Some(owner) = case.mask_owner {
        let extent = crate::mask_view_extent((width, height));
        let expected = mask_image_sized(&inputs, owner, extent).unwrap_or_else(|| panic!("{label}: no CPU mask"));
        let mut mask = CompositeProgram::try_compile_mask_preview(case.project, case.pixels, case.ts, owner, None, None)
            .unwrap_or_else(|reason| panic!("{label}: {reason}"));
        mask.set_surface_inputs(case.mesh, &gbuf, Some(case.baked)).unwrap_or_else(|reason| panic!("{label}: {reason}"));
        mask.set_tile_images(case.images);
        gpu.renderer.composite_on_gpu(&gpu.device, &gpu.queue, case.ts, &mask).unwrap_or_else(|error| panic!("{label}: {error}"));
        let texture = gpu.renderer.aux_texture(case.ts).unwrap_or_else(|| panic!("{label}: no mask texture"));
        let (_, _, rgba) = Readback::blocking(&gpu.device, &gpu.queue, texture).unwrap_or_else(|| panic!("{label}: mask readback"));
        assert_eq!(rgba.len(), expected.len() * 4, "{label} mask size");
        let mut mismatches = 0;
        for (index, (&expected, &[r, g, b, a])) in expected.iter().zip(rgba.as_chunks::<4>().0).enumerate() {
            if r.abs_diff(expected) > tolerance.lsb || r != g || r != b || a != 255 {
                mismatches += 1;
                assert!(mismatches <= tolerance.flips, "{label} mask exceeded its mismatch allowance at texel {index}: GPU {r} {g} {b} {a}, CPU {expected}");
            }
        }
    }
}

fn compare(actual: &[u8], expected: &[u8], kind: DisplayKind, tolerance: Tolerance, label: &str) {
    assert_eq!(actual.len(), expected.len(), "{label}: size");
    let bytes = kind.bytes_per_texel();
    let mut mismatches = 0;
    for (index, (gpu, cpu)) in actual.chunks_exact(bytes).zip(expected.chunks_exact(bytes)).enumerate() {
        let matches = if bytes == 8 {
            let decode = |texel: &[u8]| -> [f32; 4] { std::array::from_fn(|i| half::f16::from_le_bytes([texel[2 * i], texel[2 * i + 1]]).to_f32()) };
            let (gpu, cpu) = (decode(gpu), decode(cpu));
            match tolerance.normal_dot.filter(|_| kind == DisplayKind::Normal) {
                Some(limit) => {
                    let length = |v: &[f32; 4]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
                    let dot = (gpu[0] * cpu[0] + gpu[1] * cpu[1] + gpu[2] * cpu[2]) / (length(&gpu) * length(&cpu));
                    dot > limit && (gpu[3] - cpu[3]).abs() <= tolerance.f16
                }
                None => gpu.iter().zip(&cpu).all(|(a, b)| (a - b).abs() <= tolerance.f16),
            }
        } else {
            gpu.iter().zip(cpu).all(|(a, b)| a.abs_diff(*b) <= tolerance.lsb)
        };
        if !matches {
            mismatches += 1;
            assert!(mismatches <= tolerance.flips, "{label} exceeded its mismatch allowance at texel {index}: GPU {gpu:?}, CPU {cpu:?}");
        }
    }
}

#[test]
fn procedural_seam_padding_matches_cpu_for_normals_and_the_scalars_packed_with_them() {
    use texturecraft_compose::{PaddingMaps, SeamPaddingInput, SeamPaddingTable, all_tiles, pad_tiles};
    use texturecraft_core::{AoMixing, Procedural, ProceduralKind, UvPaddingMode};
    use texturecraft_geom::{UvSeam, primitives};

    let Some(mut gpu) = headless() else { return };
    const SIZE: u32 = 256;
    let mesh = Arc::new(primitives::material_ball());
    let gbuf = Arc::new(UvGBuffer::new(&mesh, 1, SIZE, SIZE));
    let seams = UvSeam::of_material(&mesh, 1);
    let seam_input = SeamPaddingInput::with_material_seams(&mesh, 1, &gbuf.tri, &seams);
    let padding = PaddingMaps::new(UvPaddingMode::Space3d, &gbuf.coverage_mask(), (SIZE, SIZE), Some(8), (SIZE, SIZE), Some(&seam_input));
    assert!(!padding.crossed.is_empty(), "the test needs actual seam continuation");

    let mut project = Project::new("Procedural seams", "builtin:material_ball");
    let mut set = TextureSet::new("Pedestal", 1, SIZE);
    let sources = BTreeMap::from([
        (Channel::BaseColor, ([0.03, 0.2, 0.7], [0.8, 0.35, 0.05])),
        (Channel::Roughness, ([0.18; 3], [0.73; 3])),
        (Channel::Normal, ([0.3, 0.4, 0.94], [0.68, 0.64, 1.0])),
        (Channel::CoatNormal, ([0.41, 0.35, 0.94], [0.58, 0.69, 1.0])),
        (Channel::CoatRoughness, ([0.44; 3], [0.86; 3])),
        (Channel::SheenRoughness, ([0.32; 3], [0.73; 3])),
        (Channel::Transmission, ([0.15; 3], [0.94; 3])),
    ]);
    set.channels = sources.keys().map(|&channel| (channel, texturecraft_core::ChannelFormat::default_for(channel))).collect();
    let channels = set.channel_list();
    project.texture_sets.push(set);
    let procedural = sources
        .into_iter()
        .map(|(channel, (low, high))| {
            let mut pattern = Procedural::new(ProceduralKind::Clouds);
            pattern.scale = 9.0;
            (channel, Source::Procedural { pattern, low, high, ramp: Vec::new() })
        })
        .collect();
    let id = project.alloc_id();
    project.insert_layer(0, Layer::new(id, "Clouds", LayerKind::Fill(Fill { sources: procedural, ..Fill::default() }), &channels), None, false).unwrap();
    let paint = project.alloc_id();
    project.insert_layer(0, Layer::new(paint, "Local paint", LayerKind::Paint, &channels), Some(id), false).unwrap();
    let pixels = PixelStore::default();
    let baked = BakedMaps::default();
    let images = ImageStore::default();
    let inputs = Inputs {
        project: &project,
        ts: 0,
        mesh: &mesh,
        gbuf: &gbuf,
        pixels: &pixels,
        baked: &baked,
        block_scales: project.texture_sets[0].block_scales(),
        preview: None,
        images: &images,
        bounds: mesh.bounds(),
    };
    let tiles = all_tiles(SIZE, SIZE);
    let mut cpu = Composite::new(&channels, SIZE);
    composite_tiles(&inputs, &mut cpu, &tiles);
    for channel in [Channel::BaseColor, Channel::Normal, Channel::CoatNormal, Channel::CoatRoughness, Channel::SheenRoughness, Channel::Transmission] {
        let image = &cpu.channels[&channel];
        let sample = |index: u32| image.get(index % SIZE, index / SIZE);
        assert!(
            padding.crossed.iter().any(|&(target, across)| sample(padding.flat.src[target as usize]) != sample(across)),
            "{channel:?} must distinguish local padding from the other island"
        );
    }
    pad_tiles(&mut cpu, &padding, &tiles);

    let mut program = CompositeProgram::try_compile_region(&project, &pixels, 0, None).unwrap();
    program.set_coverage(Arc::clone(&gbuf), 8);
    program.set_surface_inputs(&mesh, &gbuf, None).unwrap();
    let table = Arc::new(SeamPaddingTable::from_maps(&padding).unwrap());
    program.set_seam_padding(Arc::clone(&table)).unwrap();
    gpu.renderer.set_texture_sets(&gpu.device, &gpu.queue, &[((SIZE, SIZE), 1)], mesh.materials.len());
    gpu.renderer.composite_on_gpu(&gpu.device, &gpu.queue, 0, &program).unwrap();

    let verify = |gpu: &Headless, cpu: &Composite| {
        for kind in [DisplayKind::BaseColor, DisplayKind::Orm, DisplayKind::Normal, DisplayKind::Lobes, DisplayKind::Extra] {
            let displayed = gpu.renderer.display_textures()[0][kind as usize];
            let (_, _, actual) = Readback::blocking_level(&gpu.device, &gpu.queue, displayed, 0).unwrap();
            let stride = kind.bytes_per_texel();
            for &(tx, ty) in &tiles {
                let cpu_tile = tile_bytes(cpu, &baked, AoMixing::Multiply, kind, tx, ty);
                for (row, expected) in cpu_tile.chunks_exact(TILE as usize * stride).enumerate() {
                    let offset = (((ty * TILE) as usize + row) * SIZE as usize + (tx * TILE) as usize) * stride;
                    compare(&actual[offset..offset + expected.len()], expected, kind, Tolerance::POINT, "3D seam padding");
                }
            }
        }
    };
    verify(&gpu, &cpu);

    let tile_of = |index| ((index % SIZE) / TILE, (index / SIZE) / TILE);
    let &(destination, source) = padding
        .crossed
        .iter()
        .find(|&&(destination, source)| {
            let ((dx, dy), (sx, sy)) = (tile_of(destination), tile_of(source));
            dx.abs_diff(sx).max(dy.abs_diff(sy)) > 1
        })
        .unwrap();
    let changed = std::collections::BTreeSet::from([tile_of(source)]);
    let affected = table.affected_tiles(&changed);
    assert!(affected.contains(&tile_of(destination)) && affected.len() < tiles.len());
    let mut painted = pixels.clone();
    painted.layer_mut(paint, Channel::BaseColor, (SIZE, SIZE)).set(source % SIZE, source / SIZE, &[0, 0, u16::MAX, u16::MAX]);
    let mut partial = CompositeProgram::try_compile_region(&project, &painted, 0, None).unwrap();
    partial.set_coverage(Arc::clone(&gbuf), 8);
    partial.set_surface_inputs(&mesh, &gbuf, None).unwrap();
    partial.set_seam_padding(table).unwrap();
    partial.restrict_seam_tiles(&changed);
    assert_eq!(partial.seam_regions.len(), affected.len());
    gpu.renderer.composite_on_gpu(&gpu.device, &gpu.queue, 0, &partial).unwrap();

    let before = cpu.value(Channel::BaseColor, destination % SIZE, destination / SIZE);
    composite_tiles(&Inputs { pixels: &painted, ..inputs }, &mut cpu, &tiles);
    pad_tiles(&mut cpu, &padding, &tiles);
    assert_ne!(before, cpu.value(Channel::BaseColor, destination % SIZE, destination / SIZE));
    verify(&gpu, &cpu);
}

/// A content or mask effect for the compile probes.
pub(crate) fn effect(kind: EffectKind) -> Effect {
    Effect::new(LayerId(900), kind)
}

/// Compile a fill layer inside a folder with `folder`'s Scale and Rotation, carrying `content`
/// as a content effect and `mask` in a white mask: (material, mask preview), each Ok when the
/// GPU program evaluates it.
pub(crate) fn compile_effects(content: Option<Effect>, mask: Option<Effect>, folder: ContentsOffset) -> (Result<(), &'static str>, Result<(), &'static str>) {
    let channels = [Channel::BaseColor, Channel::Height];
    let mut project = Project::new("CPU effects", "builtin:plane");
    project.texture_sets.push(TextureSet::new("Plane", 0, 64));
    let folder_id = project.alloc_id();
    let mut group = Layer::new(folder_id, "Folder", LayerKind::folder(), &channels);
    if let LayerKind::Group { contents, .. } = &mut group.kind {
        *contents = folder;
    }
    project.insert_layer(0, group, None, false).unwrap();
    let owner = project.alloc_id();
    let fill = Fill { sources: BTreeMap::from([(Channel::BaseColor, Source::Uniform([0.6, 0.3, 0.2]))]), ..Default::default() };
    let mut layer = Layer::new(owner, "Surface", LayerKind::Fill(fill), &channels);
    layer.content_effects.extend(content);
    let mut layer_mask = Mask::new(MaskBackground::White);
    layer_mask.effects.extend(mask);
    layer.mask = Some(layer_mask);
    project.insert_layer(0, layer, Some(folder_id), true).unwrap();
    let pixels = PixelStore::default();
    let material = CompositeProgram::try_compile_region(&project, &pixels, 0, None).map(|_| ());
    let mask_preview = CompositeProgram::try_compile_mask_preview(&project, &pixels, 0, owner, None, None).map(|_| ());
    (material, mask_preview)
}
