use std::sync::Arc;

use egui::{ColorImage, Event, PointerButton, Pos2, Response, Ui, pos2};
use texturecraft_engine::compose::ImageRes;
use texturecraft_engine::paint::BrushSettings;

use super::{PreviewPointer, preview_width};
use crate::preview_image::stroke_strip_with_length;

/// A temporary stroke. Coordinates are fractions of the preview rectangle.
#[derive(Clone, Default)]
pub(crate) struct TestStroke {
    points: Arc<Vec<(Pos2, f32)>>,
    revision: u64,
    sampled_frame: Option<u64>,
}

/// Keep the whole gesture while bounding storage and resampling work for long drags.
const MAX_POINTS: usize = 256;
const POINT_SPACING: f32 = 1.0;

impl TestStroke {
    pub(crate) fn update(ui: &Ui, response: &Response) -> Self {
        let gesture = PreviewPointer::read(ui, response);
        let clicked = response.clicked_by(PointerButton::Primary);
        let pressure = (gesture.held || clicked).then(|| preview_pressure(ui)).flatten();
        let to_layer = ui.ctx().layer_transform_from_global(response.layer_id);
        let local = |point| to_layer.map_or(point, |transform| transform * point);
        let capture = gesture.started || gesture.held || gesture.finished;
        let frame = ui.ctx().cumulative_frame_nr();
        let mut points = Vec::new();
        if capture {
            ui.input(|input| {
                let events = &input.raw.events;
                // Ignore hover from before a new press and stop before any post-release hover.
                let mut start = 0;
                if gesture.started {
                    let press = events.iter().enumerate().rev().find_map(|(index, event)| match *event {
                        Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, .. } => Some((index, pos)),
                        _ => None,
                    });
                    if let Some((index, point)) = press {
                        points.push(local(point));
                        start = index + 1;
                    } else if let Some(point) = input.pointer.press_origin() {
                        points.push(local(point));
                    }
                }
                for event in &events[start..] {
                    match *event {
                        Event::PointerMoved(point) => points.push(local(point)),
                        Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, .. } => {
                            points.push(local(pos));
                            break;
                        }
                        Event::PointerGone | Event::WindowFocused(false) => break,
                        _ => {}
                    }
                }
            });
            if points.is_empty() {
                points.extend(response.interact_pointer_pos());
            }
        }

        ui.data_mut(|data| {
            let stroke = data.get_temp_mut_or_default::<Self>(response.id);
            if !capture || stroke.sampled_frame == Some(frame) {
                return stroke.clone();
            }
            stroke.sampled_frame = Some(frame);
            if gesture.started {
                stroke.clear();
            }
            let pressure = pressure.or_else(|| stroke.points.last().map(|(_, pressure)| *pressure)).unwrap_or(1.0);
            for point in points {
                stroke.sample(response.rect, point, pressure);
            }
            stroke.clone()
        })
    }

    pub(crate) fn clear(&mut self) {
        if !self.points.is_empty() {
            self.points = Arc::default();
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    fn sample(&mut self, rect: egui::Rect, point: Pos2, pressure: f32) {
        if !rect.is_positive() || !point.is_finite() {
            return;
        }

        let point = rect.clamp(point) - rect.min;
        let point = pos2(point.x / rect.width(), point.y / rect.height());
        if self.points.last().is_some_and(|(last, _)| ((*last - point) * rect.size()).length_sq() < POINT_SPACING * POINT_SPACING) {
            return;
        }

        let points = Arc::make_mut(&mut self.points);
        if points.len() == MAX_POINTS {
            // Retain the start and spread samples across the earlier part of the stroke
            let mut index = 0usize;
            points.retain(|_| {
                let keep = index.is_multiple_of(2);
                index += 1;
                keep
            });
        }
        points.push((point, pressure));
        self.revision = self.revision.wrapping_add(1);
    }

    pub(super) fn render(&self, brush: &BrushSettings, image: Option<&ImageRes>, size: [usize; 2], scale: f32, tints: &[[u8; 3]]) -> ColorImage {
        let span = egui::vec2(size[0] as f32, size[1] as f32);
        let mut samples = Vec::with_capacity(self.points.len());
        let mut length = 0.0;
        let mut previous: Option<Pos2> = None;
        for (point, pressure) in self.points.iter().copied() {
            let point = pos2(point.x * span.x, point.y * span.y);
            if let Some(previous) = previous {
                length += previous.distance(point);
            }
            samples.push((length, point, pressure));
            previous = Some(point);
        }

        let sample = |t: f32| {
            let at = t.min(1.0) * length;
            let index = samples.partition_point(|(distance, _, _)| *distance < at).min(samples.len().saturating_sub(1));
            let (after, right, right_pressure) = samples.get(index).copied().unwrap_or_default();
            let Some((before, left, left_pressure)) = index.checked_sub(1).and_then(|i| samples.get(i).copied()) else {
                return (right, right_pressure);
            };

            let ratio = ((at - before) / (after - before).max(f32::EPSILON)).clamp(0.0, 1.0);
            (left.lerp(right, ratio), egui::lerp(left_pressure..=right_pressure, ratio))
        };
        let curve = |t| {
            let (point, _) = sample(t);
            (point.x, point.y)
        };
        let preview_radius = preview_width(brush) * 0.5 * scale;
        let full = brush.uv_stamp_radius(1.0).max(f32::MIN_POSITIVE);
        let radius = |t| preview_radius * brush.uv_stamp_radius(sample(t).1) / full;
        stroke_strip_with_length(brush, image, size, radius, curve, |x| tints.get(x).copied().unwrap_or([u8::MAX; 3]), Some(length))
    }
}

/// Read pressure only for the captured preview, without changing the viewport's pen state.
fn preview_pressure(ui: &Ui) -> Option<f32> {
    let pressure = ui.input(|input| {
        input.events.iter().rev().find_map(|event| match event {
            egui::Event::Touch { pos, force, .. } if Some(*pos) == input.pointer.interact_pos() => *force,
            _ => None,
        })
    });
    #[cfg(not(target_arch = "wasm32"))]
    let pressure = pressure.or_else(|| craft::tablet::egui::pen_force(ui.ctx()));
    pressure.filter(|value| value.is_finite()).map(|value| value.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_stroke_renders_the_captured_path_and_can_return_to_the_example() {
        let mut stroke = TestStroke::default();
        let size = [128, 80];
        let rect = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(128.0, 80.0));
        stroke.sample(rect, pos2(20.0, 14.0), 1.0);
        stroke.sample(rect, pos2(76.0, 14.0), 1.0);
        stroke.sample(rect, pos2(108.0, 14.0), 1.0);

        let picture = stroke.render(&BrushSettings::default(), None, size, 1.0, &[[255; 3]; 128]);
        assert!(picture.pixels[14 * size[0] + 64].a() > 0, "the brush paints along the supplied path");
        assert_eq!(picture.pixels[64 * size[0] + 64].a(), 0, "the picture does not paint outside the stroke");
        stroke.clear();
        assert!(stroke.is_empty(), "reset restores the example gesture");
    }

    #[test]
    fn a_long_thin_stroke_stays_connected_at_close_spacing() {
        let mut stroke = TestStroke::default();
        let size = [128, 100];
        let rect = egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(128.0, 100.0));
        for row in 0..28 {
            let y = 8.5 + 3.0 * row as f32;
            let (start, end) = if row % 2 == 0 { (8.5, 119.5) } else { (119.5, 8.5) };
            stroke.sample(rect, pos2(start, y), 1.0);
            stroke.sample(rect, pos2(end, y), 1.0);
        }

        let close = BrushSettings { size: 0.0005, hardness: 1.0, ..BrushSettings::default() };
        let wide = BrushSettings { spacing: 2.5, ..close.clone() };
        let center_rows = || (0..28).flat_map(|row| (9..119).map(move |x| (8 + row * 3) * size[0] + x));
        let continuous = stroke.render(&close, None, size, 1.0, &[[255; 3]; 128]);
        let spaced = stroke.render(&wide, None, size, 1.0, &[[255; 3]; 128]);

        assert!(center_rows().all(|index| continuous.pixels[index].a() > 0), "the tight brush reaches every sweep without gaps");
        assert!(center_rows().any(|index| spaced.pixels[index].a() == 0), "deliberately wide spacing still leaves gaps");
    }
}
