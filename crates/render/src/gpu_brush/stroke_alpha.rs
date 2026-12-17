//! One listed alpha a varying GPU stroke holds: its kernel and its tip, swapped in between runs of stamps

use texturecraft_paint::StrokeTip;
use texturecraft_paint::alphas::AlphaImage;

use super::{gpu_stencil, texture};

pub(super) struct StrokeAlpha {
    pub(super) pipeline: wgpu::ComputePipeline,
    pub(super) tip: wgpu::TextureView,
}

impl StrokeAlpha {
    /// `tip` on the device for the kernel `pipeline`: a built-in shape reads no tip, a library alpha its levels, an image its pixels
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue, tip: &StrokeTip, pipeline: wgpu::ComputePipeline) -> Result<StrokeAlpha, String> {
        let tip = match tip {
            StrokeTip::Shape(_) => texture(device, [1, 1], wgpu::TextureFormat::R32Float).create_view(&Default::default()),
            StrokeTip::Library(alpha) => upload_levels(device, queue, alpha)?,
            StrokeTip::Image(image) => {
                gpu_stencil::upload_image(device, queue, image).map_err(|_| "The brush alpha exceeds the adapter's texture layout limits.")?
            }
        };
        Ok(StrokeAlpha { pipeline, tip })
    }
}

/// A library alpha rendered on the CPU as the single-channel tip with mips the library kernel reads, so the GPU stamps the CPU's pixels
fn upload_levels(device: &wgpu::Device, queue: &wgpu::Queue, alpha: &AlphaImage) -> Result<wgpu::TextureView, String> {
    let side = alpha.mip_pixels().next().map_or(1, |(side, _)| side);
    if side > device.limits().max_texture_dimension_2d {
        return Err("The brush alpha exceeds the adapter's texture layout limits.".into());
    }

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("tc_brush_varied_tip"),
        size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
        mip_level_count: alpha.levels() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level, (level_side, pixels)) in alpha.mip_pixels().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { mip_level: level as u32, ..texture.as_image_copy() },
            bytemuck::cast_slice(pixels),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(level_side * 4), rows_per_image: None },
            wgpu::Extent3d { width: level_side, height: level_side, depth_or_array_layers: 1 },
        );
    }
    Ok(texture.create_view(&Default::default()))
}
