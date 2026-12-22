//! Takes a clone destination's blending out of its composited source when the stroke starts. The
//! value to paint depends only on the source texel and on the stack below the destination, both
//! frozen, so the maps are rewritten once and the stroke, its preview and its readback use them
//! as any other clone source.

use texturecraft_core::{BlendMode, Channel, ChannelKind};
use texturecraft_paint::CloneOver;
use texturecraft_paint::pickup::PickupSnapshot;

use super::smudge::{SourceMaps, array_view};
use super::{BrushInput, buffer, extent, texture};
use crate::buffer_init::BufferInit as _;
use crate::cached_pipelines::CachedPipelines as _;
use crate::gpu_composite::{CompositeProgram, CompositeRegion, FlattenCapture, GpuCompositor, channel_slot};

mod map_layer;
use map_layer::MapLayer;

mod parameters;
use parameters::Parameters;

/// Texels per workgroup side of clone_over.wgsl
const WORKGROUP: u32 = 8;

/// Bytes of one RGBA16 map texel
const TEXEL_BYTES: u32 = 8;

/// Rows of the stack below the destination held at once (tests split their small sets as well)
const BAND_ROWS: u32 = if cfg!(test) { texturecraft_texel::TILE } else { crate::gpu_flatten::BAND_ROWS };

/// The `BLEND_*` code of clone_over.wgsl
fn blend_code(mode: BlendMode) -> Result<u32, String> {
    match mode {
        BlendMode::LinearDodge => Ok(1),
        BlendMode::Multiply => Ok(2),
        BlendMode::NormalMapDetail => Ok(3),
        _ => Err("The GPU cannot take this blend mode out of a clone's source.".into()),
    }
}

/// The map layers holding a channel of `over`: scalar channels four per layer, colors one each
fn map_layers<'a>(layout: &[(Channel, bool, u32)], maps: &'a SourceMaps, over: &CloneOver) -> Vec<MapLayer<'a>> {
    let mut layers: Vec<MapLayer<'a>> = Vec::new();
    for &(channel, color, index) in layout.iter().filter(|(channel, ..)| over.modes.contains_key(channel)) {
        let (map, layer, component) = if color { (&maps.1, index, 0) } else { (&maps.0, index / 4, index as usize % 4) };
        let at = layers.iter().position(|entry| entry.color == color && entry.layer == layer).unwrap_or_else(|| {
            layers.push(MapLayer { map, layer, color, channels: [None; 4] });
            layers.len() - 1
        });
        layers[at].channels[component] = Some(channel);
    }
    layers
}

fn pipeline(device: &wgpu::Device) -> wgpu::ComputePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tc_clone_over"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/clone_over.wgsl").into()),
    });
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None };
    let map = |sample_type, view_dimension| wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false };
    let data = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
    let under = map(wgpu::TextureSampleType::Float { filterable: false }, wgpu::TextureViewDimension::D2);
    let inputs = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tc_clone_over"),
        entries: &[
            entry(0, data(wgpu::BufferBindingType::Uniform)),
            entry(1, map(wgpu::TextureSampleType::Uint, wgpu::TextureViewDimension::D2Array)),
            entry(2, under),
            entry(3, under),
            entry(4, under),
            entry(5, under),
            entry(6, data(wgpu::BufferBindingType::Storage { read_only: false })),
        ],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("tc_clone_over"),
        bind_group_layouts: &[Some(&inputs)],
        immediate_size: 0,
    });
    device.cached_compute_pipeline(wgpu::ComputePipelineDescriptor {
        label: Some("tc_clone_over"),
        layout: Some(&layout),
        module: &module,
        entry_point: Some("take_out"),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// Rewrite `maps` (the composite of `snapshot`, laid out as `layout`) so that each texel holds the
/// paint which, blended by `over` onto the stack below at the texel minus `offset`, shows the
/// source. Texels no destination in the set reads keep the composite. The stack below stays at
/// f32, because its sum can leave the range of the stored channels.
pub(super) fn take_out(
    compositor: &mut GpuCompositor,
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    input: &BrushInput,
    (snapshot, over, offset): (&PickupSnapshot, &CloneOver, [i64; 2]),
    (layout, maps): (&[(Channel, bool, u32)], &SourceMaps),
    kept: &mut Option<wgpu::ComputePipeline>,
) -> Result<(), String> {
    let size = [input.uv.width, input.uv.height];
    let offset = super::brush_pipeline::clone_offset(offset, size);

    // The destination texels whose source lies in the set
    let low = offset.map(|shift| shift.min(0).unsigned_abs());
    let high: [u32; 2] = std::array::from_fn(|axis| size[axis] - offset[axis].max(0).unsigned_abs());
    let layers = map_layers(layout, maps, over);
    if low[0] >= high[0] || low[1] >= high[1] || layers.is_empty() {
        return Ok(());
    }

    let mut program = CompositeProgram::try_compile_region(&snapshot.project, &snapshot.pixels, snapshot.ts, None)?;
    program.end_below(over.row)?;
    program.set_surface_inputs(&input.mesh, &input.uv, Some(&snapshot.baked))?;
    program.set_tile_images(&snapshot.images);

    let pipeline = kept.get_or_insert_with(|| pipeline(device));
    let band_rows = BAND_ROWS.min(high[1] - low[1]);
    let most = layers.iter().map(|layer| layer.channels.iter().flatten().count()).max().unwrap_or(0);
    let unders: Vec<_> = (0..most).map(|_| texture(device, [size[0], band_rows], wgpu::TextureFormat::Rgba32Float)).collect();
    let blank = texture(device, [1, 1], wgpu::TextureFormat::Rgba32Float).create_view(&Default::default());
    let columns = high[0] - low[0];
    let pitch = columns.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT / TEXEL_BYTES);
    let output_bytes = u64::from(pitch) * u64::from(band_rows) * u64::from(TEXEL_BYTES);
    let output = buffer(device, "tc_clone_over", output_bytes, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
    let bindings_layout = pipeline.get_bind_group_layout(0);

    for top in (low[1]..high[1]).step_by(band_rows as usize) {
        let rows = band_rows.min(high[1] - top);
        let region = CompositeRegion::from_pixels([0, top], [size[0], top + rows]);
        let source = [low[0].wrapping_add_signed(offset[0]), top.wrapping_add_signed(offset[1])];
        for layer in &layers {
            let mut views = [&blank; 4].map(Clone::clone);
            let (mut blends, mut signs) = ([0; 4], [0; 4]);
            let blended = layer.channels.iter().enumerate().filter_map(|(component, channel)| Some((component, (*channel)?)));
            for ((component, channel), under) in blended.zip(&unders) {
                let code = blend_code(*over.modes.get(&channel).ok_or("A clone's blend mode is missing.")?)?;
                let has_sign = u32::from(channel.kind() == ChannelKind::Signed);
                if layer.color {
                    blends = [code, code, code, 0];
                    signs = [has_sign, has_sign, has_sign, 0];
                } else {
                    (blends[component], signs[component]) = (code, has_sign);
                }

                // A capture starts at row zero of its texture even when its band starts lower
                program.set_capture(FlattenCapture { slot: channel_slot(channel), ..FlattenCapture::default() });
                compositor.make_room(snapshot.ts);
                compositor.compose_now((device, queue), &program, (snapshot.ts, (size[0], size[1]), Some(region)), &[under])?;
                views[component] = under.create_view(&Default::default());
            }

            let parameters = Parameters {
                source,
                under: [low[0], 0],
                size: [columns, rows],
                pitch,
                layer: layer.layer,
                blends,
                signs,
                color: u32::from(layer.color),
                padding: [0; 3],
            };
            let uniform = device.buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("tc_clone_over"),
                contents: bytemuck::bytes_of(&parameters),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let map = array_view(layer.map);
            let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
            let view = wgpu::BindingResource::TextureView;
            let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tc_clone_over"),
                layout: &bindings_layout,
                entries: &[
                    entry(0, uniform.as_entire_binding()),
                    entry(1, view(&map)),
                    entry(2, view(&views[0])),
                    entry(3, view(&views[1])),
                    entry(4, view(&views[2])),
                    entry(5, view(&views[3])),
                    entry(6, output.as_entire_binding()),
                ],
            });
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("tc_clone_over") });
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &bindings, &[]);
                pass.dispatch_workgroups(columns.div_ceil(WORKGROUP), rows.div_ceil(WORKGROUP), 1);
            }
            encoder.copy_buffer_to_texture(
                super::smudge::rows(&output, 0, pitch * TEXEL_BYTES),
                wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: source[0], y: source[1], z: layer.layer }, ..layer.map.as_image_copy() },
                extent(columns, rows),
            );
            queue.submit([encoder.finish()]);
        }
    }
    compositor.make_room(snapshot.ts);
    Ok(())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
