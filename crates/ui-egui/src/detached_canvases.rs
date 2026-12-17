use serde::{Deserialize, Serialize};

/// The two canvases retain their identity when their placement is swapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canvas {
    ThreeD,
    TwoD,
}

/// Last known native window bounds, in egui points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CanvasBounds {
    pub position: [f32; 2],
    pub size: [f32; 2],
}

impl CanvasBounds {
    /// Reject incomplete or non-finite window reports before saving them.
    pub fn valid(self) -> bool {
        self.position.into_iter().all(f32::is_finite) && self.size.into_iter().all(|value| value.is_finite() && value > 0.0)
    }
}

/// Native canvas placement belongs to the UI, while both canvases share the document.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DetachedCanvases {
    #[serde(default)]
    three_d: bool,
    #[serde(default)]
    two_d: bool,
    #[serde(default)]
    three_d_bounds: Option<CanvasBounds>,
    #[serde(default)]
    two_d_bounds: Option<CanvasBounds>,
}

impl DetachedCanvases {
    pub fn detached(&self, canvas: Canvas) -> bool {
        match canvas {
            Canvas::ThreeD => self.three_d,
            Canvas::TwoD => self.two_d,
        }
    }

    pub fn set_detached(&mut self, canvas: Canvas, detached: bool) {
        match canvas {
            Canvas::ThreeD => self.three_d = detached,
            Canvas::TwoD => self.two_d = detached,
        }
    }

    pub fn any_detached(&self) -> bool {
        self.three_d || self.two_d
    }

    pub fn bounds(&self, canvas: Canvas) -> Option<CanvasBounds> {
        let bounds = match canvas {
            Canvas::ThreeD => self.three_d_bounds,
            Canvas::TwoD => self.two_d_bounds,
        };
        bounds.filter(|bounds| bounds.valid())
    }

    pub fn remember_bounds(&mut self, canvas: Canvas, bounds: CanvasBounds) {
        if !bounds.valid() {
            return;
        }
        match canvas {
            Canvas::ThreeD => self.three_d_bounds = Some(bounds),
            Canvas::TwoD => self.two_d_bounds = Some(bounds),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_one_canvas_preserves_both_window_positions() {
        let mut canvases = DetachedCanvases::default();
        let bounds = CanvasBounds { position: [-800.0, 20.0], size: [640.0, 480.0] };
        canvases.set_detached(Canvas::ThreeD, true);
        canvases.set_detached(Canvas::TwoD, true);
        canvases.remember_bounds(Canvas::ThreeD, bounds);
        canvases.set_detached(Canvas::ThreeD, false);

        assert!(canvases.any_detached());
        assert!(!canvases.detached(Canvas::ThreeD));
        assert!(canvases.detached(Canvas::TwoD));
        assert_eq!(canvases.bounds(Canvas::ThreeD), Some(bounds));
        assert_eq!(canvases.bounds(Canvas::TwoD), None);
    }

    #[test]
    fn invalid_bounds_do_not_replace_a_valid_position() {
        let mut canvases = DetachedCanvases::default();
        let bounds = CanvasBounds { position: [0.0, 0.0], size: [640.0, 480.0] };
        canvases.remember_bounds(Canvas::TwoD, bounds);
        canvases.remember_bounds(Canvas::TwoD, CanvasBounds { position: [f32::NAN, 0.0], ..bounds });
        canvases.remember_bounds(Canvas::TwoD, CanvasBounds { size: [0.0, 480.0], ..bounds });
        assert_eq!(canvases.bounds(Canvas::TwoD), Some(bounds));
    }
}
