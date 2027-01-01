use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use super::BatchedProjectionStroke;
use crate::brush_device::{BrushDevice, BrushSurface, DeviceStroke};
use crate::gpu_failure::GpuFailure;

pub(super) struct BatchedProjectionBrush {
    pub(super) size: (u32, u32),
    pub(super) color: [f32; 4],
    pub(super) projection_batches: Arc<AtomicUsize>,
}

impl BrushDevice for BatchedProjectionBrush {
    fn start(&self, _: BrushSurface) -> Result<Box<dyn DeviceStroke>, GpuFailure> {
        Ok(Box::new(BatchedProjectionStroke { size: self.size, color: self.color, projection_batches: Arc::clone(&self.projection_batches) }))
    }
}
