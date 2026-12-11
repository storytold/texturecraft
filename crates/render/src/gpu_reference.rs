//! The bake crate's analytic reference scenes on the GPU tracer: the same scenes and tolerances
//! as `crates/bake/tests/reference.rs` on the CPU.
#![cfg(not(target_arch = "wasm32"))]

#[path = "../../bake/tests/reference_scenes/mod.rs"]
mod reference_scenes;

use crate::gpu_bake::GpuBaker;

/// The GPU baker, or None (test skipped) when this machine has no hardware adapter. The adapter
/// is chosen by `headless::adapter()`, as `GpuBaker` chooses its own, so `WGPU_ADAPTER_NAME` and
/// `WGPU_POWER_PREF` apply to the probe and the bake alike (software renderers are refused). Only
/// the absence of a hardware adapter skips: with one, any GPU bake error, a WGSL compile error in
/// `bake.wgsl` included, makes the bake fall back to the CPU, which `bake_with` reports as a failure.
fn gpu() -> Option<GpuBaker> {
    let info = match crate::headless::adapter() {
        Ok(adapter) => adapter.get_info(),
        Err(error) => {
            eprintln!("skipping: {error}");
            return None;
        }
    };
    if info.device_type == wgpu::DeviceType::Cpu {
        eprintln!("skipping: {} is a software renderer", info.name);
        return None;
    }
    Some(GpuBaker::new())
}

/// Every reference scene on the GPU tracer (skipped without an adapter)
#[test]
fn gpu_bakes_the_reference_scenes() {
    let Some(gpu) = gpu() else { return };
    for (name, check) in reference_scenes::CHECKS {
        eprintln!("{name}");
        check(&gpu);
    }
}

/// The mixed-sign reference scene on the GPU tracer
#[test]
#[ignore = "fails until the per-corner tangent sign fix: compute_tangents keeps one tangent per vertex, so mirrored UVs meeting at a vertex mix bitangent signs in a triangle"]
fn gpu_mixed_tangent_signs_decode_like_the_viewport() {
    let Some(gpu) = gpu() else { return };
    reference_scenes::mixed_tangent_signs_decode_like_the_viewport(&gpu);
}
