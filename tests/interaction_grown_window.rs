//! `DataViewport` where `f32` is too coarse for the zoom asked for: the window
//! grown to a few `f32` steps still sits around the zoom anchor.

#![cfg(feature = "interaction")]

use embedded_charts::data::{bounds::FloatBounds, point::Point2D};
use embedded_charts::interaction::DataViewport;
use embedded_graphics::{prelude::*, primitives::Rectangle};

/// A Unix timestamp; `f32` values are 128 apart here.
const T: f32 = 1.7e9;

/// `f32` values are 8 apart here.
const M: f32 = 1.0e8;

/// The full range of one axis and the `f32` step everywhere in it.
///
/// Every range is 8192 steps wide, so it is 2048 times as wide as the grown
/// window and the clamp to the full bounds cannot decide where that sits. All
/// values used here are whole numbers of steps, so they are exact.
#[derive(Debug, Clone, Copy)]
struct Axis {
    min: f32,
    step: f32,
}

impl Axis {
    fn max(self) -> f32 {
        self.min + 8192.0 * self.step
    }
}

const TIMESTAMPS: Axis = Axis {
    min: T,
    step: 128.0,
};
const NEGATIVE_TIMESTAMPS: Axis = Axis {
    min: -T,
    step: 128.0,
};
const LARGE: Axis = Axis { min: M, step: 8.0 };
const NEGATIVE_LARGE: Axis = Axis { min: -M, step: 8.0 };

/// `(x, y)` axes: each magnitude on each axis, with either sign.
const AXES: [(Axis, Axis); 4] = [
    (TIMESTAMPS, NEGATIVE_LARGE),
    (NEGATIVE_TIMESTAMPS, LARGE),
    (LARGE, NEGATIVE_TIMESTAMPS),
    (NEGATIVE_LARGE, TIMESTAMPS),
];

/// Where the anchor lies in the window before the deep zoom, `(x, y)`: left of,
/// at and right of its middle (below, at and above it on Y).
const FRACTIONS: [(f32, f32); 3] = [(0.25, 0.75), (0.5, 0.5), (0.75, 0.25)];

fn plot() -> Rectangle {
    Rectangle::new(Point::new(10, 20), Size::new(101, 101))
}

/// The pixel of [`plot`] at the fractions `(fx, fy)` of the visible window.
fn pixel(fx: f32, fy: f32) -> Point {
    Point::new(10 + (fx * 100.0) as i32, 120 - (fy * 100.0) as i32)
}

/// How the deep zoom is asked for.
#[derive(Debug, Clone, Copy)]
enum By {
    Data,
    Screen,
}

/// One deep zoom: the viewport after it and what it was anchored on.
#[derive(Debug)]
struct Case {
    viewport: DataViewport,
    axes: (Axis, Axis),
    anchor: Point2D,
    fractions: (f32, f32),
}

/// Every combination of axes, anchor fraction, previous window (the full
/// bounds, or an eighth of them) and zoom call.
fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for axes in AXES {
        let (x, y) = axes;
        let full = FloatBounds::new(x.min, x.max(), y.min, y.max()).unwrap();
        for fractions in FRACTIONS {
            for first_zoom in [1.0, 8.0] {
                for by in [By::Data, By::Screen] {
                    let mut viewport = DataViewport::new(full).with_zoom_limits(1.0, 1.0e9);
                    let middle = Point2D::new((x.min + x.max()) * 0.5, (y.min + y.max()) * 0.5);
                    viewport.zoom(first_zoom, middle);
                    let w = viewport.visible();
                    let anchor = Point2D::new(
                        w.min_x + (w.max_x - w.min_x) * fractions.0,
                        w.min_y + (w.max_y - w.min_y) * fractions.1,
                    );
                    // The range over the zoom is below 0.002, far less than
                    // one step: the window has to grow.
                    match by {
                        By::Data => viewport.zoom(1.0e9, anchor),
                        By::Screen => {
                            viewport.zoom_at_screen(1.0e9, pixel(fractions.0, fractions.1), plot())
                        }
                    }
                    cases.push(Case {
                        viewport,
                        axes,
                        anchor,
                        fractions,
                    });
                }
            }
        }
    }
    cases
}

#[test]
fn a_grown_window_contains_the_anchor() {
    for case in cases() {
        let (w, a) = (case.viewport.visible(), case.anchor);
        assert!(w.min_x <= a.x && a.x <= w.max_x, "x: {case:?}");
        assert!(w.min_y <= a.y && a.y <= w.max_y, "y: {case:?}");
    }
}

#[test]
fn a_grown_window_keeps_the_anchor_at_its_fraction() {
    for case in cases() {
        let (w, a, (x, y)) = (case.viewport.visible(), case.anchor, case.axes);
        // Grown to the smallest window `f32` allows.
        assert_eq!(w.max_x - w.min_x, 4.0 * x.step, "x: {case:?}");
        assert_eq!(w.max_y - w.min_y, 4.0 * y.step, "y: {case:?}");

        // The lower edge is `anchor - fraction * width` rounded to the nearest
        // `f32`, so it is off by at most half a step. A whole step would let
        // through a window that starts at an anchor belonging a quarter in.
        let off_x = (a.x - w.min_x) - case.fractions.0 * (w.max_x - w.min_x);
        let off_y = (a.y - w.min_y) - case.fractions.1 * (w.max_y - w.min_y);
        assert!(off_x.abs() <= 0.5 * x.step, "x off by {off_x}: {case:?}");
        assert!(off_y.abs() <= 0.5 * y.step, "y off by {off_y}: {case:?}");
    }
}

#[test]
fn a_grown_window_draws_the_anchor_at_its_fraction() {
    for case in cases() {
        let at = case.viewport.data_to_screen(case.anchor, plot());
        // These fractions of a 4 step window are whole steps, so no rounding.
        assert_eq!(at, pixel(case.fractions.0, case.fractions.1), "{case:?}");
    }
}
