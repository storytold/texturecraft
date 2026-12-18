//! Active GPU render time from one asynchronous timestamp readback per view.

use std::sync::{Arc, Mutex, PoisonError};

use super::Budget;
use texturecraft_render::wgpu;

const QUERY_COUNT: u32 = 4;
const BUFFER_SIZE: u64 = QUERY_COUNT as u64 * wgpu::QUERY_SIZE as u64;

#[derive(Default)]
pub(super) struct GpuTime {
    clock: Clock,
    query: Option<Query>,
    pending: Option<Pending>,
}

struct Query {
    period_ns: f64,
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
}

struct Pending {
    generation: u64,
    count: u32,
    mapped: Arc<Mutex<Option<bool>>>,
}

impl GpuTime {
    pub(super) fn supported(device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        let period = queue.get_timestamp_period();
        device.features().contains(wgpu::Features::TIMESTAMP_QUERY) && period.is_finite() && period > 0.0
    }

    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let query = Self::supported(device, queue).then(|| Query {
            period_ns: f64::from(queue.get_timestamp_period()),
            set: device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("tc_render_time"), ty: wgpu::QueryType::Timestamp, count: QUERY_COUNT }),
            resolve: timestamp_buffer(device, "tc_render_time_resolve", wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            read: timestamp_buffer(device, "tc_render_time_read", wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
        });
        Self { query, ..Self::default() }
    }

    pub(super) fn available(&self) -> bool {
        self.query.is_some()
    }

    pub(super) fn can_measure(&self) -> bool {
        self.available() && !self.clock.invalid
    }

    pub(super) fn blocked(&self, budget: Budget) -> bool {
        budget.seconds > 0.0 && !self.can_measure()
    }

    pub(super) fn elapsed(&self) -> f64 {
        self.clock.elapsed
    }

    pub(super) fn reset(&mut self) {
        // A map in flight still owns the query buffers even after its samples are replaced
        self.clock.reset();
    }

    /// Discard timing work encoded in a callback frame that never reached a paint pass.
    pub(super) fn abandon_unsubmitted(&mut self, device: &wgpu::Device) {
        self.pending = None;
        self.clock.reset();
        if let Some(query) = &mut self.query {
            query.read.unmap();
            query.read = timestamp_buffer(device, "tc_render_time_read", wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
        }
    }

    pub(super) fn pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn remaining(&self, budget: Budget, samples: u32) -> u32 {
        if self.pending() || self.blocked(budget) {
            return 0;
        }

        budget.remaining(samples, self.elapsed())
    }

    pub(super) fn writes(&self, start: u32) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        self.query.as_ref().filter(|_| !self.clock.invalid).map(|query| wgpu::ComputePassTimestampWrites {
            query_set: &query.set,
            beginning_of_pass_write_index: Some(start),
            end_of_pass_write_index: Some(start + 1),
        })
    }

    pub(super) fn submit(&mut self, encoder: &mut wgpu::CommandEncoder, traced_and_resolved: bool) {
        let Some(query) = self.query.as_ref().filter(|_| !self.clock.invalid) else { return };
        let count = if traced_and_resolved { QUERY_COUNT } else { 2 };
        let bytes = u64::from(count) * u64::from(wgpu::QUERY_SIZE);
        encoder.resolve_query_set(&query.set, 0..count, &query.resolve, 0);
        encoder.copy_buffer_to_buffer(&query.resolve, 0, &query.read, 0, Some(bytes));

        let mapped = Arc::new(Mutex::new(None));
        let done = mapped.clone();
        encoder.map_buffer_on_submit(&query.read, wgpu::MapMode::Read, ..bytes, move |result| {
            *done.lock().unwrap_or_else(PoisonError::into_inner) = Some(result.is_ok());
        });
        self.pending = Some(Pending { generation: self.clock.generation, count, mapped });
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(super) fn record_test_ticks(&mut self, ticks: &[u64]) {
        self.clock.record(self.clock.generation, Some(ticks), 1e9);
    }

    /// Poll without waiting. The caller keeps repainting only while a result is outstanding.
    pub(super) fn poll(&mut self, device: &wgpu::Device) -> bool {
        let Some(pending) = &self.pending else { return false };
        let _ = device.poll(wgpu::PollType::Poll);
        let Some(mapped) = *pending.mapped.lock().unwrap_or_else(PoisonError::into_inner) else { return true };

        if let Some(query) = &mut self.query {
            let ticks = if mapped {
                let bytes = u64::from(pending.count) * u64::from(wgpu::QUERY_SIZE);
                let ticks = query.read.get_mapped_range(..bytes).ok().and_then(|data| read_ticks(&data, pending.count));
                query.read.unmap();
                ticks
            } else {
                None
            };
            let measured = ticks.as_ref().and_then(|ticks| ticks.get(..pending.count as usize));
            self.clock.record(pending.generation, measured, query.period_ns);
            if !mapped {
                // wgpu still tracks a failed mapping, so replace its buffer before another generation uses it
                query.read = timestamp_buffer(device, "tc_render_time_read", wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
            }
        }
        self.pending = None;
        false
    }
}

fn timestamp_buffer(device: &wgpu::Device, label: &str, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: BUFFER_SIZE, usage, mapped_at_creation: false })
}

fn read_ticks(data: &[u8], count: u32) -> Option<[u64; QUERY_COUNT as usize]> {
    if !matches!(count, 2 | QUERY_COUNT) || data.len() != count as usize * size_of::<u64>() {
        return None;
    }

    let (words, _) = data.as_chunks::<{ size_of::<u64>() }>();
    let mut ticks = [0; QUERY_COUNT as usize];
    for (tick, &bytes) in ticks.iter_mut().zip(words) {
        *tick = u64::from_le_bytes(bytes);
    }
    Some(ticks)
}

#[derive(Default)]
struct Clock {
    generation: u64,
    elapsed: f64,
    invalid: bool,
}

impl Clock {
    fn reset(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.elapsed = 0.0;
        self.invalid = false;
    }

    /// An unreadable or reversed timestamp in the current accumulation makes its limit unknown.
    fn record(&mut self, generation: u64, ticks: Option<&[u64]>, period_ns: f64) -> bool {
        if generation != self.generation {
            return true;
        }

        let elapsed = ticks.and_then(|ticks| {
            let (passes, remainder) = ticks.as_chunks::<2>();
            if !remainder.is_empty() {
                return None;
            }

            // wgpu exposes the tick period, but not the counter width needed to interpret a backwards pair
            passes.iter().try_fold(0.0, |sum, &[start, end]| end.checked_sub(start).map(|delta| sum + delta as f64 * period_ns / 1e9))
        });
        let Some(elapsed) = elapsed else {
            self.invalid = true;
            return false;
        };

        self.elapsed += elapsed;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_measured_gpu_passes_can_use_the_time_budget() {
        let mut clock = Clock::default();
        let budget = Budget { samples: 32, seconds: 10.0 };
        let generation = clock.generation;
        // Two passes each took 2 s, separated by more than 10 s of queue time
        assert!(clock.record(generation, Some(&[0, 2, 20, 22]), 1e9));
        assert_eq!(budget.remaining(4, clock.elapsed), 28, "the idle gap cannot exhaust the budget");
        assert!(clock.record(generation, Some(&[30, 36]), 1e9));
        assert_eq!(budget.remaining(4, clock.elapsed), 0, "ten seconds of measured passes stop sampling");
    }

    #[test]
    fn a_restarted_render_does_not_credit_the_previous_generations_readback() {
        let mut clock = Clock::default();
        let old = clock.generation;
        assert!(clock.record(old, Some(&[0, 10]), 1e9));
        clock.reset();
        assert!(clock.record(old, Some(&[10, 20]), 1e9));
        assert!(clock.record(old, None, 1e9), "a stale mapping failure cannot disable timing for the new render");
        assert_eq!(clock.elapsed, 0.0);
        assert!(clock.record(clock.generation, Some(&[0, 1]), 1e9));
        assert_eq!(clock.elapsed, 1.0);
        assert!(!clock.record(clock.generation, Some(&[(1 << 36) - 1, 1]), 1e9), "an unknown wrap width cannot be counted");
        assert_eq!(clock.elapsed, 1.0);
        assert!(clock.invalid);
        assert!(!clock.record(clock.generation, None, 1e9), "the current limit cannot rely on a failed readback");
        clock.reset();
        assert!(!clock.invalid, "a fresh accumulation can use the same GPU queries");
        assert!(clock.record(clock.generation, Some(&[0, 3]), 1e9));
        assert_eq!(clock.elapsed, 3.0);
    }

    #[test]
    fn a_timestamp_readback_must_contain_exactly_the_submitted_query_words() {
        let mut bytes = [0; BUFFER_SIZE as usize];
        bytes[..8].copy_from_slice(&258_u64.to_le_bytes());
        bytes[24..].copy_from_slice(&521_u64.to_le_bytes());
        assert_eq!(read_ticks(&bytes[..16], 2), Some([258, 0, 0, 0]));
        assert_eq!(read_ticks(&bytes, 4), Some([258, 0, 0, 521]));
        assert!(read_ticks(&bytes[..15], 2).is_none());
        assert!(read_ticks(&bytes, 2).is_none());
        assert!(read_ticks(&bytes[..24], 3).is_none());
    }

    #[test]
    fn an_untimed_gpu_samples_only_when_the_limit_is_cleared() {
        let time = GpuTime::default();
        assert_eq!(time.remaining(Budget { samples: 32, seconds: 10.0 }, 2), 0);
        assert_eq!(time.remaining(Budget { samples: 32, seconds: 0.0 }, 2), 30);
    }
}
