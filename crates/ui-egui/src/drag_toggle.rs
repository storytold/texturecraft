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

    let (pressed, held, released, can_click) = ui.input(|input| {
        let pointer = &input.pointer;
        input.focused.then(|| {
            (
                pointer.button_pressed(PointerButton::Primary),
                pointer.primary_down(),
                pointer.button_released(PointerButton::Primary),
                pointer.could_any_button_be_click(),
            )
        })
    })?;

    let frame = ui.ctx().cumulative_frame_nr();
    let gesture_id = Id::new(("drag_toggle", ui.ctx().viewport_id()));
    let current = ui.data(|data| data.get_temp::<DragToggle>(gesture_id));
    let drag = match current {
        Some(drag) if drag.frame == frame => drag,
        Some(mut drag) if !pressed && frame == drag.frame + 1 && (held || released || drag.press_frame == drag.frame) => {
            let mut segments = if drag.press_frame == drag.frame { drag.segments.to_vec() } else { Vec::new() };
            if held || released {
                ui.input(|input| trace(&input.raw.events, &mut drag.last, &mut segments));
            }
            drag.dragging |= !can_click && segments.iter().any(|[start, end]| start != end);
            drag.segments = segments.into();
            drag.frame = frame;
            ui.data_mut(|data| data.insert_temp(gesture_id, drag.clone()));
            drag
        }
        _ if pressed && ((held && response.is_pointer_button_down_on()) || (released && !can_click)) => {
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
            if !response.is_pointer_button_down_on()
                && !(global_rect(ui, response.layer_id, response.interact_rect).contains(origin) && ui.ctx().layer_id_at(origin) == Some(response.layer_id))
            {
                return None;
            }

            // Earlier rows have already drawn on the press frame, so replay its movement on the next one
            let drag = DragToggle {
                kind,
                layer: response.layer_id,
                source: response.id,
                value: !on,
                last,
                segments: segments.into(),
                press_frame: frame,
                frame,
                dragging: false,
            };
            if !drag.segments.is_empty() {
                ui.ctx().request_repaint();
            }
            ui.data_mut(|data| data.insert_temp(gesture_id, drag));
            return None;
        }
        _ => return None,
    };

    if !drag.dragging || drag.kind != kind || drag.layer != response.layer_id || drag.value == on {
        return None;
    }

    let hit = global_rect(ui, drag.layer, hit.intersect(ui.clip_rect()));
    let at_source = response.id == drag.source;
    let crossed = hit.is_positive() && drag.segments.iter().any(|&[start, end]| crosses(hit, start, end));
    (at_source || (crossed && ui.ctx().layer_id_at(hit.center()) == Some(drag.layer))).then_some(drag.value)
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
