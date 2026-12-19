use serde::{Deserialize, Serialize};

/// The two canvases retain their identity when their placement is swapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Canvas {
    ThreeD,
    TwoD,
}

/// Last known native window bounds, in egui points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CanvasBounds {
    pub position: Option<[f32; 2]>,
    pub size: [f32; 2],
}

/// An explicit bounds update waiting for the active native viewport to report back.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PendingWindowBounds {
    canvas: Canvas,
    requested: CanvasBounds,
    ignored_readbacks: u8,
}

const STALE_WINDOW_READBACKS_AFTER_BOUNDS_PATCH: u8 = 2;

impl CanvasBounds {
    /// Reject incomplete or non-finite window reports before saving them.
    pub fn valid(self) -> bool {
        self.position.is_none_or(|position| position.into_iter().all(f32::is_finite)) && self.size.into_iter().all(|value| value.is_finite() && value > 0.0)
    }
}

/// Native canvas placement belongs to the UI, while both canvases share the document.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DetachedCanvases {
    #[serde(skip)]
    owner: Option<Canvas>,
    /// Bounds of the current native window, retained while its contents are swapped.
    #[serde(skip)]
    window_bounds: Option<CanvasBounds>,
    /// A serialized active-window bounds update awaiting the native viewport readback.
    #[serde(skip)]
    pending_window_bounds: Option<PendingWindowBounds>,
    #[serde(skip)]
    child_stroke: bool,
    #[serde(default)]
    three_d_bounds: Option<CanvasBounds>,
    #[serde(default)]
    two_d_bounds: Option<CanvasBounds>,
}

impl DetachedCanvases {
    pub fn detached(&self, canvas: Canvas) -> bool {
        self.owner == Some(canvas)
    }

    pub fn set_detached(&mut self, canvas: Canvas, detached: bool) {
        if detached {
            if self.owner.is_none() {
                self.window_bounds = self.bounds(canvas);
            }
            if self.owner != Some(canvas) {
                self.pending_window_bounds = None;
            }
            self.owner = Some(canvas);
        } else if self.detached(canvas) {
            self.owner = None;
            self.window_bounds = None;
            self.pending_window_bounds = None;
            self.child_stroke = false;
        }
    }

    pub fn owner(&self) -> Option<Canvas> {
        self.owner
    }

    pub fn swap(&mut self) {
        self.owner = self.owner.map(|canvas| match canvas {
            Canvas::ThreeD => Canvas::TwoD,
            Canvas::TwoD => Canvas::ThreeD,
        });
        self.pending_window_bounds = None;
    }

    pub fn any_detached(&self) -> bool {
        self.owner.is_some()
    }

    pub fn restore_runtime_from(&mut self, previous: &Self) {
        self.owner = previous.owner;
        let bounds = self.owner.and_then(|canvas| self.bounds(canvas));
        self.pending_window_bounds = match (self.owner, bounds, previous.pending_window_bounds) {
            (Some(canvas), Some(requested), Some(pending)) if pending.canvas == canvas && pending.requested == requested => Some(pending),
            (Some(canvas), Some(requested), _) if previous.bounds(canvas) != Some(requested) => {
                Some(PendingWindowBounds { canvas, requested, ignored_readbacks: 0 })
            }
            _ => None,
        };
        self.window_bounds = bounds.or(previous.window_bounds);
        self.child_stroke = previous.child_stroke;
    }

    pub fn child_stroke(&self) -> bool {
        self.child_stroke
    }

    pub fn update_child_stroke(&mut self, active_before: bool, active_after: bool) {
        self.child_stroke = active_after && (self.child_stroke || !active_before);
    }

    pub fn window_bounds(&self) -> Option<CanvasBounds> {
        self.window_bounds
    }

    pub fn bounds(&self, canvas: Canvas) -> Option<CanvasBounds> {
        let bounds = match canvas {
            Canvas::ThreeD => self.three_d_bounds,
            Canvas::TwoD => self.two_d_bounds,
        };
        bounds.filter(|bounds| bounds.valid())
    }

    pub fn remember_bounds(&mut self, canvas: Canvas, reported_bounds: CanvasBounds) {
        if !reported_bounds.valid() {
            return;
        }
        if self.detached(canvas) {
            if let Some(mut pending) = self.pending_window_bounds {
                if pending.canvas == canvas {
                    if !readback_matches(pending.requested, reported_bounds) && pending.ignored_readbacks < STALE_WINDOW_READBACKS_AFTER_BOUNDS_PATCH {
                        pending.ignored_readbacks += 1;
                        self.pending_window_bounds = Some(pending);
                        return;
                    }
                    self.pending_window_bounds = None;
                } else {
                    self.pending_window_bounds = None;
                }
            }
        }
        let known_position =
            if self.detached(canvas) { self.window_bounds.and_then(|bounds| bounds.position) } else { self.bounds(canvas).and_then(|bounds| bounds.position) };
        let bounds = CanvasBounds { position: reported_bounds.position.or(known_position), ..reported_bounds };
        if self.detached(canvas) {
            self.window_bounds = Some(bounds);
        }
        match canvas {
            Canvas::ThreeD => self.three_d_bounds = Some(bounds),
            Canvas::TwoD => self.two_d_bounds = Some(bounds),
        }
    }
}

/// Native viewport readback may round requested bounds to the nearest logical point.
fn readback_matches(requested: CanvasBounds, actual: CanvasBounds) -> bool {
    const TOLERANCE: f32 = 1.0;
    let close = |a: f32, b: f32| (a - b).abs() <= TOLERANCE;
    requested.size.into_iter().zip(actual.size).all(|(a, b)| close(a, b))
        && requested.position.is_none_or(|position| actual.position.is_some_and(|actual| position.into_iter().zip(actual).all(|(a, b)| close(a, b))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_and_closing_preserve_window_positions() {
        let mut canvases = DetachedCanvases::default();
        let bounds = CanvasBounds { position: Some([-800.0, 20.0]), size: [640.0, 480.0] };
        canvases.set_detached(Canvas::ThreeD, true);
        canvases.set_detached(Canvas::TwoD, true);
        canvases.remember_bounds(Canvas::ThreeD, bounds);
        assert!(!canvases.detached(Canvas::ThreeD));
        canvases.set_detached(Canvas::ThreeD, false);

        assert!(canvases.any_detached());
        assert!(!canvases.detached(Canvas::ThreeD));
        assert!(canvases.detached(Canvas::TwoD));
        assert_eq!(canvases.bounds(Canvas::ThreeD), Some(bounds));
        assert_eq!(canvases.bounds(Canvas::TwoD), None);
        canvases.swap();
        assert_eq!(canvases.owner(), Some(Canvas::ThreeD));
        canvases.swap();
        canvases.set_detached(Canvas::TwoD, false);
        assert!(!canvases.any_detached());
    }

    #[test]
    fn swap_keeps_the_current_window_and_reopen_uses_canvas_bounds() {
        let mut canvases = DetachedCanvases::default();
        let first = CanvasBounds { position: Some([10.0, 20.0]), size: [640.0, 480.0] };
        let second = CanvasBounds { position: None, size: [800.0, 600.0] };
        canvases.remember_bounds(Canvas::TwoD, second);
        canvases.set_detached(Canvas::ThreeD, true);
        canvases.remember_bounds(Canvas::ThreeD, first);

        canvases.swap();
        assert_eq!(canvases.window_bounds(), Some(first));
        canvases.set_detached(Canvas::TwoD, false);
        canvases.set_detached(Canvas::TwoD, true);
        assert_eq!(canvases.window_bounds(), Some(second));
        assert_eq!(canvases.bounds(Canvas::ThreeD), Some(first));
    }

    #[test]
    fn only_a_stroke_started_in_the_child_is_owned_by_it() {
        let mut canvases = DetachedCanvases::default();
        canvases.update_child_stroke(true, true);
        assert!(!canvases.child_stroke());
        canvases.update_child_stroke(false, true);
        assert!(canvases.child_stroke());
        canvases.update_child_stroke(true, false);
        assert!(!canvases.child_stroke());
    }

    #[test]
    fn invalid_bounds_do_not_replace_a_valid_position() {
        let mut canvases = DetachedCanvases::default();
        let bounds = CanvasBounds { position: Some([0.0, 0.0]), size: [640.0, 480.0] };
        canvases.remember_bounds(Canvas::TwoD, bounds);
        canvases.remember_bounds(Canvas::TwoD, CanvasBounds { position: Some([f32::NAN, 0.0]), ..bounds });
        canvases.remember_bounds(Canvas::TwoD, CanvasBounds { size: [0.0, 480.0], ..bounds });
        assert_eq!(canvases.bounds(Canvas::TwoD), Some(bounds));
    }

    #[test]
    fn positionless_reports_preserve_known_positions_without_inventing_one() {
        for position in [[-800.0, 20.0], [640.0, -240.0]] {
            let known = CanvasBounds { position: Some(position), size: [640.0, 480.0] };
            let mut canvases = DetachedCanvases::default();
            canvases.remember_bounds(Canvas::TwoD, known);

            canvases.remember_bounds(Canvas::TwoD, CanvasBounds { position: None, size: [800.0, 600.0] });

            assert_eq!(canvases.bounds(Canvas::TwoD), Some(CanvasBounds { position: Some(position), size: [800.0, 600.0] }));
        }

        let mut unknown = DetachedCanvases::default();
        unknown.remember_bounds(Canvas::TwoD, CanvasBounds { position: None, size: [800.0, 600.0] });
        assert_eq!(unknown.bounds(Canvas::TwoD), Some(CanvasBounds { position: None, size: [800.0, 600.0] }));
    }

    #[test]
    fn active_positionless_report_uses_current_window_after_canvas_swap() {
        let window = CanvasBounds { position: Some([-800.0, 20.0]), size: [640.0, 480.0] };
        let two_d_saved = CanvasBounds { position: Some([120.0, -60.0]), size: [800.0, 600.0] };
        let mut canvases = DetachedCanvases::default();
        canvases.remember_bounds(Canvas::TwoD, two_d_saved);
        canvases.set_detached(Canvas::ThreeD, true);
        canvases.remember_bounds(Canvas::ThreeD, window);

        canvases.swap();
        canvases.remember_bounds(Canvas::TwoD, CanvasBounds { position: None, size: [800.0, 600.0] });

        let expected = CanvasBounds { position: window.position, size: [800.0, 600.0] };
        assert_eq!(canvases.window_bounds(), Some(expected));
        assert_eq!(canvases.bounds(Canvas::TwoD), Some(expected));
    }

    #[test]
    fn inherited_position_does_not_acknowledge_positioned_bounds_patch() {
        let old = CanvasBounds { position: Some([-800.0, 20.0]), size: [400.0, 300.0] };
        let requested = CanvasBounds { position: Some([30.0, -40.0]), size: [640.0, 480.0] };
        let mut previous = DetachedCanvases::default();
        previous.set_detached(Canvas::TwoD, true);
        previous.remember_bounds(Canvas::TwoD, old);

        let mut updated = DetachedCanvases::default();
        updated.remember_bounds(Canvas::TwoD, requested);
        updated.restore_runtime_from(&previous);
        updated.remember_bounds(Canvas::TwoD, CanvasBounds { position: None, size: [640.0, 480.0] });

        assert_eq!(updated.pending_window_bounds.unwrap().ignored_readbacks, 1);
        assert_eq!(updated.bounds(Canvas::TwoD), Some(requested));
        assert_eq!(updated.window_bounds(), Some(requested));
    }

    #[test]
    fn active_bounds_patch_waits_for_native_readback_before_accepting_geometry() {
        let mut previous = DetachedCanvases::default();
        let old = CanvasBounds { position: Some([10.0, 20.0]), size: [400.0, 300.0] };
        let requested = CanvasBounds { position: Some([30.0, 40.0]), size: [640.0, 480.0] };
        previous.set_detached(Canvas::TwoD, true);
        previous.remember_bounds(Canvas::TwoD, old);
        previous.update_child_stroke(false, true);

        let mut updated = DetachedCanvases::default();
        updated.remember_bounds(Canvas::TwoD, requested);
        updated.restore_runtime_from(&previous);
        assert_eq!(updated.window_bounds(), Some(requested));
        assert!(updated.detached(Canvas::TwoD), "runtime ownership remains active");
        assert!(updated.child_stroke(), "runtime stroke ownership is retained");

        let mut unrelated_restore = DetachedCanvases::default();
        unrelated_restore.remember_bounds(Canvas::TwoD, requested);
        unrelated_restore.restore_runtime_from(&updated);
        updated = unrelated_restore;
        assert!(updated.pending_window_bounds.is_some(), "an unrelated settings restore keeps the pending bounds update");

        updated.remember_bounds(Canvas::TwoD, old);
        assert_eq!(updated.bounds(Canvas::TwoD), Some(requested), "stale viewport input cannot undo the explicit patch");
        assert_eq!(updated.window_bounds(), Some(requested));

        let rounded = CanvasBounds { position: Some([30.5, 40.0]), size: [640.0, 480.0] };
        updated.remember_bounds(Canvas::TwoD, rounded);
        assert_eq!(updated.bounds(Canvas::TwoD), Some(rounded), "a matching native readback clears the pending request");
        let moved = CanvasBounds { position: Some([50.0, 60.0]), size: [640.0, 480.0] };
        updated.remember_bounds(Canvas::TwoD, moved);
        assert_eq!(updated.bounds(Canvas::TwoD), Some(moved), "later user movement is tracked normally");
    }

    #[test]
    fn two_stale_native_bounds_reports_do_not_undo_an_explicit_patch() {
        let old = CanvasBounds { position: Some([10.0, 20.0]), size: [400.0, 300.0] };
        let requested = CanvasBounds { position: Some([30.0, 40.0]), size: [640.0, 480.0] };
        let constrained = CanvasBounds { position: None, size: [600.0, 450.0] };
        let mut previous = DetachedCanvases::default();
        previous.set_detached(Canvas::TwoD, true);
        previous.remember_bounds(Canvas::TwoD, old);

        let mut updated = DetachedCanvases::default();
        updated.remember_bounds(Canvas::TwoD, requested);
        updated.restore_runtime_from(&previous);
        updated.remember_bounds(Canvas::TwoD, old);
        assert_eq!(updated.bounds(Canvas::TwoD), Some(requested), "the first stale report is ignored");

        updated.remember_bounds(Canvas::TwoD, old);
        assert_eq!(updated.bounds(Canvas::TwoD), Some(requested), "a stale readback on the next child frame is still ignored");

        updated.remember_bounds(Canvas::TwoD, constrained);
        assert_eq!(
            updated.bounds(Canvas::TwoD),
            Some(CanvasBounds { position: requested.position, size: constrained.size }),
            "a constrained position-less report is accepted after the bounded grace without losing the requested position"
        );
        assert!(updated.pending_window_bounds.is_none());
    }

    #[test]
    fn swapping_or_closing_clears_pending_bounds_for_the_previous_owner() {
        let old = CanvasBounds { position: Some([10.0, 20.0]), size: [400.0, 300.0] };
        let requested = CanvasBounds { position: Some([30.0, 40.0]), size: [640.0, 480.0] };
        let mut previous = DetachedCanvases::default();
        previous.set_detached(Canvas::TwoD, true);
        previous.remember_bounds(Canvas::TwoD, old);

        let mut swapped = DetachedCanvases::default();
        swapped.remember_bounds(Canvas::TwoD, requested);
        swapped.restore_runtime_from(&previous);
        swapped.swap();
        assert_eq!(swapped.owner(), Some(Canvas::ThreeD));
        assert!(swapped.pending_window_bounds.is_none());
        let current = CanvasBounds { position: Some([50.0, 60.0]), size: [800.0, 600.0] };
        swapped.remember_bounds(Canvas::ThreeD, current);
        assert_eq!(swapped.bounds(Canvas::ThreeD), Some(current), "the new owner's geometry is tracked");

        let mut closing = DetachedCanvases::default();
        closing.remember_bounds(Canvas::TwoD, requested);
        closing.restore_runtime_from(&previous);
        closing.set_detached(Canvas::TwoD, false);
        assert!(closing.pending_window_bounds.is_none());
        assert_eq!(closing.owner(), None);
    }

    #[test]
    fn restored_explicit_bounds_update_the_open_canvas_geometry() {
        let previous_bounds = CanvasBounds { position: Some([10.0, 20.0]), size: [400.0, 300.0] };
        let restored_bounds = CanvasBounds { position: Some([30.0, 40.0]), size: [640.0, 480.0] };
        let mut previous = DetachedCanvases::default();
        previous.set_detached(Canvas::TwoD, true);
        previous.remember_bounds(Canvas::TwoD, previous_bounds);

        let mut restored = DetachedCanvases::default();
        restored.remember_bounds(Canvas::TwoD, restored_bounds);
        restored.restore_runtime_from(&previous);

        assert_eq!(restored.owner(), Some(Canvas::TwoD));
        assert_eq!(restored.window_bounds(), Some(restored_bounds));
        assert_eq!(restored.bounds(Canvas::TwoD), Some(restored_bounds));
    }
}
