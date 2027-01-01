//! Robustness properties for the error-bar renderer: no panic for any data,
//! bounds, cap width or viewport, and no pixel outside the viewport.
#![cfg(feature = "error-bars")]

mod robustness_support;

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::data::{DataBounds, Point2D};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use proptest::prelude::*;
use robustness_support::*;

fn error_value() -> impl Strategy<Value = ErrorValue> {
    (
        adversarial_f32(),
        adversarial_f32(),
        proptest::option::of((adversarial_f32(), adversarial_f32())),
    )
        .prop_map(|(lo, hi, x)| {
            let e = ErrorValue::asymmetric(lo, hi);
            match x {
                Some((a, b)) => e.with_x_asymmetric(a, b),
                None => e,
            }
        })
}

fn error_point() -> impl Strategy<Value = ErrorPoint> {
    (adversarial_point(), error_value()).prop_map(|(p, e)| ErrorPoint::new(p, e))
}

/// Viewport near i32 extremes or the origin with sizes up to a few hundred
/// pixels: whiskers are drawn pixel by pixel into the recording target, so
/// multi-billion-pixel viewports would only measure the test's run time.
fn drawable_viewport() -> impl Strategy<Value = Rectangle> {
    (adversarial_viewport(), 0u32..300, 0u32..300)
        .prop_map(|(v, w, h)| Rectangle::new(v.top_left, Size::new(w, h)))
}

/// Stroke widths up to a handful of pixels: a wider stroke is not clipped to
/// the viewport and is drawn pixel by pixel into the recording target.
fn stroke() -> impl Strategy<Value = u32> {
    prop_oneof![Just(0u32), Just(1), 2u32..8]
}

fn dim() -> impl Strategy<Value = u32> {
    prop_oneof![
        Just(0u32),
        Just(1),
        2u32..64,
        Just(u32::MAX / 2),
        Just(u32::MAX)
    ]
}

fn margins() -> impl Strategy<Value = Margins> {
    (dim(), dim(), dim(), dim())
        .prop_map(|(top, right, bottom, left)| Margins::new(top, right, bottom, left))
}

fn bounds() -> impl Strategy<Value = DataBounds<f32, f32>> {
    (
        adversarial_f32(),
        adversarial_f32(),
        adversarial_f32(),
        adversarial_f32(),
    )
        .prop_map(|(min_x, max_x, min_y, max_y)| DataBounds {
            min_x,
            max_x,
            min_y,
            max_y,
        })
}

fn data<const N: usize>(pts: &[ErrorPoint]) -> ErrorBarData<N> {
    let mut d = ErrorBarData::<N>::new();
    for p in pts {
        let _ = d.push(*p);
    }
    d
}

fn renderer(
    line: u32,
    cap: u32,
    m: Margins,
    b: Option<DataBounds<f32, f32>>,
) -> ErrorBarRenderer<Rgb565> {
    let mut bld = ErrorBarRenderer::<Rgb565>::builder()
        .line_width(line)
        .cap_width(cap)
        .margins(m);
    if let Some(b) = b {
        bld = bld.bounds(b);
    }
    bld.build()
}

proptest! {
    #[test]
    fn draw_never_panics(
        pts in proptest::collection::vec(error_point(), 0..24),
        vp in drawable_viewport(),
        m in margins(),
        line in stroke(),
        cap in dim(),
        b in proptest::option::of(bounds()),
    ) {
        let d = data::<32>(&pts);
        let r = renderer(line, cap, m, b);
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = r.draw(&d, vp, &mut t);
    }

    #[test]
    fn draw_with_bounds_never_panics(
        pts in proptest::collection::vec(error_point(), 0..24),
        vp in drawable_viewport(),
        m in margins(),
        cap in dim(),
        b in bounds(),
    ) {
        let d = data::<32>(&pts);
        let r = renderer(1, cap, m, None);
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = r.draw_with_bounds(&d, vp, &b, &mut t);
    }

    #[test]
    fn bounds_never_panics(pts in proptest::collection::vec(error_point(), 0..24)) {
        let d = data::<32>(&pts);
        let _ = d.bounds();
    }

    #[test]
    fn push_past_capacity_is_err(
        pts in proptest::collection::vec(error_point(), 5..12),
    ) {
        let mut d = ErrorBarData::<4>::new();
        for (i, p) in pts.iter().enumerate() {
            let r = d.push(*p);
            prop_assert_eq!(r.is_err(), i >= 4);
        }
        prop_assert_eq!(d.len(), 4);
    }

    #[test]
    fn to_screen_never_panics(
        x in adversarial_f32(), y in adversarial_f32(),
        vp in adversarial_viewport(), m in margins(), b in bounds(),
    ) {
        let r = renderer(1, 5, m, None);
        let _ = r.to_screen(x, y, vp, &b);
    }

    // Everything is clipped to the viewport (pixels of wide strokes may extend
    // by half the line width, so the stroke is kept at 1 px here).
    #[test]
    fn nothing_outside_viewport(
        pts in proptest::collection::vec(error_point(), 0..24),
        vp in normal_viewport(),
        m in margins(),
        cap in dim(),
        b in proptest::option::of(bounds()),
    ) {
        let d = data::<32>(&pts);
        let r = renderer(1, cap, m, b);
        let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
        let _ = r.draw(&d, vp, &mut t);
        t.assert_inside();
    }

    #[test]
    fn all_equal_points_never_panic(
        pt in adversarial_point(), e in error_value(), n in 0usize..8,
        vp in drawable_viewport(),
    ) {
        let d = data::<8>(&vec![ErrorPoint::new(pt, e); n]);
        let r = renderer(1, 5, Margins::all(10), None);
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = r.draw(&d, vp, &mut t);
    }
}

// Regression: margins and viewports near the integer limits overflowed.
#[test]
fn extreme_margins_and_viewport_do_not_overflow() {
    let r = renderer(1, 5, Margins::all(u32::MAX), None);
    let b = DataBounds {
        min_x: 0.0,
        max_x: 1.0,
        min_y: 0.0,
        max_y: 1.0,
    };
    for vp in [
        Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(0, 0)),
        Rectangle::new(Point::new(i32::MAX, i32::MAX), Size::new(300, 300)),
        Rectangle::new(Point::new(i32::MAX - 1, 0), Size::new(u32::MAX, u32::MAX)),
    ] {
        let _ = r.to_screen(0.5, 0.5, vp, &b);
        let r2 = renderer(1, u32::MAX, Margins::all(0), None);
        let d = data::<2>(&[ErrorPoint::new(
            Point2D::new(0.5, 0.5),
            ErrorValue::symmetric(0.0),
        )]);
        let mut t = RecordingTarget::<Rgb565>::new();
        let vp = Rectangle::new(
            vp.top_left,
            Size::new(vp.size.width.min(300), vp.size.height.min(300)),
        );
        let _ = r2.draw_with_bounds(&d, vp, &b, &mut t);
    }
    // An infinite error scales to an infinite screen offset.
    let _ = r.to_screen(
        f32::INFINITY,
        f32::NEG_INFINITY,
        Rectangle::new(Point::zero(), Size::new(50, 50)),
        &b,
    );
}

#[test]
fn empty_and_single_point() {
    let r = renderer(1, 5, Margins::all(10), None);
    let vp = Rectangle::new(Point::zero(), Size::new(100, 100));
    let mut t = RecordingTarget::<Rgb565>::new();
    assert!(r.draw(&ErrorBarData::<4>::new(), vp, &mut t).is_err());
    let d = data::<4>(&[ErrorPoint::new(
        Point2D::new(1.0, 1.0),
        ErrorValue::symmetric(1.0),
    )]);
    let _ = r.draw(&d, vp, &mut t);
}

// Regression: inverted bounds put the whisker end beyond the viewport on the
// wrong side; the whisker was drawn billions of pixels long.
#[test]
fn inverted_bounds_whiskers_stay_inside_viewport() {
    let vp = Rectangle::new(Point::new(0, 0), Size::new(100, 100));
    let b = DataBounds {
        min_x: 10.0,
        max_x: 0.0,
        min_y: 10.0,
        max_y: 0.0,
    };
    let d = data::<2>(&[ErrorPoint::new(
        Point2D::new(5.0, 5.0),
        ErrorValue::symmetric(1.0e9).with_x(1.0e9),
    )]);
    let r = renderer(1, 5, Margins::all(0), None);
    let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
    let _ = r.draw_with_bounds(&d, vp, &b, &mut t);
    t.assert_inside();
}

// Regression: an unbounded `line_width` reached `fill_solid` / `with_stroke`
// unchanged and could overflow or take extremely long.
#[test]
fn extreme_line_width_does_not_panic_or_hang() {
    let b = DataBounds {
        min_x: 0.0,
        max_x: 10.0,
        min_y: 0.0,
        max_y: 10.0,
    };
    let d = data::<4>(&[
        ErrorPoint::new(Point2D::new(2.0, 5.0), ErrorValue::symmetric(2.0)),
        ErrorPoint::new(
            Point2D::new(8.0, 5.0),
            ErrorValue::symmetric(1.0).with_x_asymmetric(1.0, 1.0),
        ),
    ]);
    for vp in [
        Rectangle::new(Point::new(0, 0), Size::new(40, 40)),
        Rectangle::new(Point::new(i32::MAX - 20, i32::MAX - 20), Size::new(40, 40)),
        Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(40, 40)),
    ] {
        for w in [0u32, 1, 290, 1 << 15, u32::MAX] {
            for cap in [0u32, 5] {
                let r = renderer(w, cap, Margins::all(2), Some(b));
                let mut t = RecordingTarget::<Rgb565>::new();
                let _ = r.draw_with_bounds(&d, vp, &b, &mut t);
            }
        }
    }
}

#[test]
fn clipping_target_error_bars() {
    let points: [ErrorPoint; 3] = core::array::from_fn(|i| {
        let i = i as f32;
        ErrorPoint::new(Point2D::new(i, i), ErrorValue::symmetric(1.0).with_x(1.0))
    });
    let data = data::<3>(&points);
    let renderer = ErrorBarRenderer::<Rgb565>::builder()
        .color(Rgb565::RED)
        .line_width(3)
        .build();
    assert_draws_clipped(CLIPPING_VIEWPORTS, |viewport, target| {
        let _ = renderer.draw(&data, viewport, target);
    });
}

/// Viewports of an ordinary size that reach past `i32::MAX`.
const PAST_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

// The renderer has neither a background colour nor a border.
#[test]
fn past_limit_error_bars() {
    let points: [ErrorPoint; 5] = core::array::from_fn(|i| {
        let i = i as f32;
        ErrorPoint::new(Point2D::new(i, i), ErrorValue::symmetric(1.0).with_x(1.0))
    });
    let data = data::<5>(&points);
    for margins in [Margins::all(0), Margins::all(10)] {
        for line in [1, 3, u32::MAX] {
            for cap in [0, 5, u32::MAX] {
                let renderer = renderer(line, cap, margins, None);
                // The errors below are ignored, so make sure that there is a drawing.
                let mut t = RecordingTarget::<Rgb565>::new();
                let ordinary = Rectangle::new(Point::zero(), Size::new(240, 240));
                renderer.draw(&data, ordinary, &mut t).unwrap();
                assert!(t.pixels() > 0);
                assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
                    let _ = renderer.draw(&data, viewport, target);
                });
            }
        }
    }
}
