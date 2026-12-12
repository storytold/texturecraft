//! A primary drag across toggle rows applies the state chosen at the first control

use std::sync::Arc;

use egui::{Event, Id, LayerId, PointerButton, Pos2, Rect, Response, Ui, WidgetText};

use crate::drag_toggle_kind::DragToggleKind;

#[derive(Clone)]
struct DragToggle {
    kind: DragToggleKind,
    layer: LayerId,
    source: Id,
    value: bool,
    origin: Pos2,
    last: Option<Pos2>,
    segments: Arc<[[Pos2; 2]]>,
    press_frame: u64,
    frame: u64,
    dragging: bool,
}

/// Keep egui's checkbox layout, focus, and click behavior, and let a drag change the same value.
pub(crate) fn checkbox(ui: &mut Ui, on: &mut bool, label: impl Into<WidgetText>) -> Response {
    checkbox_enabled(ui, true, on, label)
}

pub(crate) fn checkbox_enabled(ui: &mut Ui, enabled: bool, on: &mut bool, label: impl Into<WidgetText>) -> Response {
    let response = ui.add_enabled(enabled, egui::Checkbox::new(on, label.into()));
    checkbox_response(ui, response, on)
}

pub(crate) fn checkbox_response(ui: &Ui, mut response: Response, on: &mut bool) -> Response {
    if let Some(value) = dragged(ui, &response, DragToggleKind::Checkbox, *on, response.interact_rect) {
        *on = value;
        response.mark_changed();
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_toggled(if value { egui::accesskit::Toggled::True } else { egui::accesskit::Toggled::False });
        });
    }
    response
}

/// The new value for a hand-drawn checkbox or eye, including an ordinary mouse or keyboard click.
pub(crate) fn value(ui: &Ui, response: &Response, kind: DragToggleKind, on: bool) -> Option<bool> {
    value_in(ui, response, kind, on, response.interact_rect)
}

/// Let a list's checkbox column take drag hits for the whole row without enlarging its click target.
pub(crate) fn value_in(ui: &Ui, response: &Response, kind: DragToggleKind, on: bool, hit: Rect) -> Option<bool> {
    dragged(ui, response, kind, on, hit).or_else(|| (response.enabled() && response.clicked()).then_some(!on))
}

fn dragged(ui: &Ui, response: &Response, kind: DragToggleKind, on: bool, hit: Rect) -> Option<bool> {
    if !response.enabled() || !response.visible() {
        return None;
    }

    // Reserve the drag from scroll areas and draggable rows, while the caller keeps its original click response
    let response = response.interact(egui::Sense::drag());
    let (pressed, held, released) = ui.input(|input| {
        let pointer = &input.pointer;
        input.focused.then(|| (pointer.button_pressed(PointerButton::Primary), pointer.primary_down(), pointer.button_released(PointerButton::Primary)))
    })?;

    let frame = ui.ctx().cumulative_frame_nr();
    let gesture_id = Id::unique(("drag_toggle", ui.ctx().viewport_id()));
    let finished_id = gesture_id.with("finished");
    let (mut current, mut finished) = ui.data(|data| (data.get_temp::<DragToggle>(gesture_id), data.get_temp::<DragToggle>(finished_id)));
    if current.as_ref().is_some_and(|drag| drag.frame != frame)
        && let Some(mut drag) = current.take()
    {
        if frame == drag.frame + 1 && (held || released || drag.press_frame == drag.frame) {
            drag.advance(ui, frame, held || released);
            if pressed || !held {
                ui.data_mut(|data| data.insert_temp(finished_id, drag.clone()));
                finished = Some(drag);
            } else {
                current = Some(drag);
            }
        }
        ui.data_mut(|data| {
            if let Some(drag) = &current {
                data.insert_temp(gesture_id, drag.clone());
            } else {
                data.remove::<DragToggle>(gesture_id);
            }
        });
    }

    // The old release can share a frame with the next press. Apply the old sweep first,
    // including to the new source, so the next gesture starts from its resulting state
    let swept = finished.as_ref().filter(|drag| drag.frame == frame).or(current.as_ref()).and_then(|drag| drag.value_at(ui, &response, kind, on, hit));
    if pressed
        && current.is_none()
        && (response.is_pointer_button_down_on() || released)
        && let Some(drag) = DragToggle::start(ui, &response, frame, kind, swept.unwrap_or(on))
    {
        ui.data_mut(|data| data.insert_temp(gesture_id, drag));
    }
    // Stock checkboxes and some eyes have already painted this pass
    swept.inspect(|_| ui.ctx().request_repaint())
}

impl DragToggle {
    fn start(ui: &Ui, response: &Response, frame: u64, kind: DragToggleKind, on: bool) -> Option<Self> {
        let (origin, last, segments) = ui.input(|input| {
            let events = &input.raw.events;
            let (index, origin) = events.iter().enumerate().rev().find_map(|(index, event)| match event {
                Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, .. } => Some((index, *pos)),
                _ => None,
            })?;
            let mut last = Some(origin);
            let mut segments = Vec::new();
            trace(&events[index + 1..], &mut last, &mut segments);
            Some((origin, last, segments))
        })?;
        if !global_rect(ui, response.layer_id, response.interact_rect).contains(origin) || ui.ctx().layer_id_at(origin) != Some(response.layer_id) {
            return None;
        }

        let dragging = moved_beyond_click(ui, origin, &segments);
        if !response.is_pointer_button_down_on() && !dragging {
            return None;
        }

        // Earlier rows have already drawn on the press frame, so replay its movement on the next one
        if dragging {
            ui.ctx().request_repaint();
        }
        Some(Self {
            kind,
            layer: response.layer_id,
            source: response.id,
            value: !on,
            origin,
            last,
            segments: segments.into(),
            press_frame: frame,
            frame,
            dragging,
        })
    }

    fn advance(&mut self, ui: &Ui, frame: u64, has_motion: bool) {
        let mut segments = if self.press_frame == self.frame { self.segments.to_vec() } else { Vec::new() };
        if has_motion {
            ui.input(|input| trace(&input.raw.events, &mut self.last, &mut segments));
        }
        self.dragging |= moved_beyond_click(ui, self.origin, &segments);
        self.segments = segments.into();
        self.frame = frame;
    }

    fn value_at(&self, ui: &Ui, response: &Response, kind: DragToggleKind, on: bool, hit: Rect) -> Option<bool> {
        if !self.dragging || self.frame == self.press_frame || self.kind != kind || self.layer != response.layer_id || self.value == on {
            return None;
        }

        let hit = global_rect(ui, self.layer, hit.intersect(ui.clip_rect()));
        let crossed = hit.is_positive() && self.segments.iter().any(|&[start, end]| crosses(hit, start, end));
        (response.id == self.source || (crossed && ui.ctx().layer_id_at(hit.center()) == Some(self.layer))).then_some(self.value)
    }
}

fn moved_beyond_click(ui: &Ui, origin: Pos2, segments: &[[Pos2; 2]]) -> bool {
    let distance = ui.ctx().options(|options| options.input_options.max_click_dist);
    segments.iter().any(|&[_, end]| origin.distance(end) > distance)
}

fn global_rect(ui: &Ui, layer: LayerId, rect: Rect) -> Rect {
    ui.ctx().layer_transform_to_global(layer).map_or(rect, |transform| transform * rect)
}

/// Keep every movement this frame, including the release position. Hover events after it are a new path.
fn trace(events: &[Event], last: &mut Option<Pos2>, segments: &mut Vec<[Pos2; 2]>) {
    for event in events {
        match *event {
            Event::PointerMoved(pos) => {
                segments.push([last.unwrap_or(pos), pos]);
                *last = Some(pos);
            }
            Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, .. } => {
                segments.push([last.unwrap_or(pos), pos]);
                *last = None;
                break;
            }
            Event::PointerButton { button: PointerButton::Primary, pressed: true, .. } => break,
            Event::PointerGone => *last = None,
            _ => {}
        }
    }
}

/// A pointer can cross several controls between two frames.
fn crosses(rect: Rect, from: Pos2, to: Pos2) -> bool {
    if !rect.intersects(Rect::from_two_pos(from, to)) {
        return false;
    }

    // Test the separating axis perpendicular to the drag
    let normal = (to - from).rot90();
    (rect.center() - from).dot(normal).abs() <= (rect.size() * 0.5).dot(normal.abs())
}
