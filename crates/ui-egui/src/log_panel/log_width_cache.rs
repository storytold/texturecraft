use texturecraft_engine::log::{LogEntry, SessionLog};

use super::LogChannel;

/// The widest line shown in each Log tab, measuring only new lines under the current font.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct LogWidthCache {
    log_id: u64,
    pixels_per_point: f32,
    font_key: u64,
    last_occurrence: u64,
    measured_entries: usize,
    widest: [f32; LogChannel::ALL.len()],
}

impl LogWidthCache {
    pub(super) fn widest(
        &mut self,
        log: &SessionLog,
        log_id: u64,
        pixels_per_point: f32,
        font_key: u64,
        channel: LogChannel,
        measure: impl Fn(&LogEntry) -> f32,
    ) -> f32 {
        let appended = log.entries_after(self.last_occurrence).count();
        if self.log_id != log_id || self.pixels_per_point != pixels_per_point || self.font_key != font_key || self.measured_entries + appended != log.len() {
            *self = Self { log_id, pixels_per_point, font_key, ..Self::default() };
        }

        for (occurrence, entry) in log.entries_after(self.last_occurrence) {
            let widest = &mut self.widest[channel_of(entry) as usize];
            *widest = widest.max(measure(entry));
            self.last_occurrence = occurrence;
            self.measured_entries += 1;
        }

        self.widest[channel as usize]
    }
}

fn channel_of(entry: &LogEntry) -> LogChannel {
    if entry.is_asset() { LogChannel::Assets } else { LogChannel::General }
}
