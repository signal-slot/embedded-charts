//! Robustness properties for zoom, pan and hit testing (`src/interaction.rs`).
#![cfg(feature = "interaction")]

mod robustness_support;

use embedded_charts::data::{DataSeries, FloatBounds, Point2D, StaticDataSeries};
use embedded_charts::interaction::{
    draw_highlight, find_nearest_point, highlight_bounds, DataViewport, HighlightStyle,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use proptest::prelude::*;
use robustness_support::*;

/// Bounds built field by field, so that NaN, inf and `min > max` are possible.
fn raw_bounds() -> impl Strategy<Value = FloatBounds> {
    (
        adversarial_f32(),
        adversarial_f32(),
        adversarial_f32(),
        adversarial_f32(),
    )
        .prop_map(|(min_x, max_x, min_y, max_y)| FloatBounds {
            min_x,
            max_x,
            min_y,
            max_y,
        })
}

/// Finite, ordered bounds (what `FloatBounds::new` accepts, plus zero range).
fn ordered_bounds() -> impl Strategy<Value = FloatBounds> {
    (finite_f32(), finite_f32(), finite_f32(), finite_f32()).prop_map(|(a, b, c, d)| FloatBounds {
        min_x: a.min(b),
        max_x: a.max(b),
        min_y: c.min(d),
        max_y: c.max(d),
    })
}

fn any_bounds() -> impl Strategy<Value = FloatBounds> {
    prop_oneof![raw_bounds(), ordered_bounds()]
}

fn extreme_i32() -> impl Strategy<Value = i32> {
    prop_oneof![
        Just(i32::MIN),
        Just(i32::MAX),
        (0i32..8).prop_map(|d| i32::MIN + d),
        (0i32..8).prop_map(|d| i32::MAX - d),
        -1000i32..1000,
        any::<i32>(),
    ]
}

fn extreme_point() -> impl Strategy<Value = Point> {
    (extreme_i32(), extreme_i32()).prop_map(|(x, y)| Point::new(x, y))
}

#[derive(Debug, Clone)]
enum Op {
    Zoom(f32, Point2D),
    ZoomScreen(f32, Point),
    Pan(f32, f32),
    PanScreen(i32, i32),
    Limits(f32, f32),
    Reset,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (adversarial_f32(), adversarial_point()).prop_map(|(f, a)| Op::Zoom(f, a)),
        (adversarial_f32(), extreme_point()).prop_map(|(f, p)| Op::ZoomScreen(f, p)),
        (adversarial_f32(), adversarial_f32()).prop_map(|(x, y)| Op::Pan(x, y)),
        (extreme_i32(), extreme_i32()).prop_map(|(x, y)| Op::PanScreen(x, y)),
        (adversarial_f32(), adversarial_f32()).prop_map(|(a, b)| Op::Limits(a, b)),
        Just(Op::Reset),
    ]
}

fn apply(vp: &mut DataViewport, op: &Op, screen: Rectangle) {
    match *op {
        Op::Zoom(f, a) => vp.zoom(f, a),
        Op::ZoomScreen(f, p) => vp.zoom_at_screen(f, p, screen),
        Op::Pan(x, y) => vp.pan(x, y),
        Op::PanScreen(x, y) => vp.pan_screen(x, y, screen),
        Op::Limits(a, b) => vp.set_zoom_limits(a, b),
        Op::Reset => vp.reset(),
    }
}

proptest! {
    #[test]
    fn viewport_ops_do_not_panic(
        bounds in any_bounds(),
        screen in adversarial_viewport(),
        ops in proptest::collection::vec(op(), 0..24),
    ) {
        let mut vp = DataViewport::new(bounds);
        for o in &ops {
            apply(&mut vp, o, screen);
            let _ = (vp.visible(), vp.zoom_level(), vp.zoom_limits(), vp.full_bounds());
            let _ = vp.contains(Point2D::new(0.0, 0.0));
        }
        vp.reset();
    }

    #[test]
    fn repeated_zoom_and_pan_do_not_panic(
        bounds in ordered_bounds(),
        factor in adversarial_f32(),
        pan in adversarial_f32(),
        anchor in adversarial_point(),
        screen in adversarial_viewport(),
        n in 1usize..200,
    ) {
        let mut vp = DataViewport::new(bounds);
        for _ in 0..n {
            vp.zoom(factor, anchor);
            vp.pan(pan, -pan);
            vp.pan_screen(i32::MAX, i32::MIN, screen);
            vp.zoom_at_screen(factor, Point::new(i32::MIN, i32::MAX), screen);
        }
    }

    #[test]
    fn coordinate_mapping_does_not_panic(
        bounds in any_bounds(),
        screen in adversarial_viewport(),
        p in adversarial_point(),
        at in extreme_point(),
    ) {
        let vp = DataViewport::new(bounds);
        let _ = vp.data_to_screen(p, screen);
        let _ = vp.screen_to_data(at, screen);
    }

    #[test]
    fn hit_test_does_not_panic(
        bounds in any_bounds(),
        screen in adversarial_viewport(),
        a in series_of(0..12),
        b in series_of(0..3),
        at in extreme_point(),
        radius in prop_oneof![Just(0u32), Just(1), Just(u32::MAX), Just(i32::MAX as u32), any::<u32>()],
        ops in proptest::collection::vec(op(), 0..6),
    ) {
        let mut vp = DataViewport::new(bounds);
        for o in &ops { apply(&mut vp, o, screen); }
        let sets: [&[Point2D]; 2] = [&a, &b];
        let _ = find_nearest_point(&sets, &vp, screen, at, radius);
        let _ = find_nearest_point(&sets[..1], &vp, screen, at, radius);
        let empty: [&[Point2D]; 0] = [];
        prop_assert!(find_nearest_point(&empty, &vp, screen, at, radius).is_none());
        let mut s = StaticDataSeries::<Point2D, 8>::new();
        for p in a.iter().take(8) { s.push(*p).unwrap(); }
        // Full capacity: one more push is an Err, not a panic.
        if s.len() == 8 { prop_assert!(s.push(Point2D::new(0.0, 0.0)).is_err()); }
        let _ = find_nearest_point(&s, &vp, screen, at, radius);
    }

    #[test]
    fn hit_on_single_point_and_zero_screen(
        p in adversarial_point(),
        at in extreme_point(),
        top_left in extreme_point(),
        w in 0u32..2, h in 0u32..2,
    ) {
        let screen = Rectangle::new(top_left, Size::new(w, h));
        let vp = DataViewport::new(FloatBounds { min_x: p.x, max_x: p.x, min_y: p.y, max_y: p.y });
        let data = [p];
        let _ = find_nearest_point(&[&data[..]], &vp, screen, at, u32::MAX);
    }

    #[test]
    fn highlight_does_not_panic(
        bounds in any_bounds(),
        screen in adversarial_viewport(),
        a in series_of(1..4),
        size in prop_oneof![0u32..64, Just(u32::MAX), Just(u32::MAX / 2), any::<u32>()],
        square in any::<bool>(),
    ) {
        let vp = DataViewport::new(bounds);
        let at = screen.top_left;
        // Highlight any point, even one the hit test would not return.
        for p in &a {
            let hit = embedded_charts::interaction::HitResult {
                series_index: 0,
                point_index: 0,
                point: *p,
                screen_point: vp.data_to_screen(*p, screen),
                distance_sq: 0,
            };
            let _ = at;
            let style = if square {
                HighlightStyle::square(Rgb565::RED, size)
            } else {
                HighlightStyle::crosshair(Rgb565::RED, size)
            };
            let mut t = RecordingTarget::<Rgb565>::new();
            // Huge markers only get the bounds computed: drawing them would
            // fill billions of pixels into the recording target.
            if size <= 64 {
                draw_highlight(&hit, &style, &mut t).unwrap();
            }
            let _ = highlight_bounds(&hit, &style);
        }
    }

    /// A viewport window never leaves the full bounds and stays finite.
    #[test]
    fn window_stays_inside_full_bounds(
        bounds in ordered_bounds(),
        ops in proptest::collection::vec(op(), 0..24),
        screen in normal_viewport(),
    ) {
        let mut vp = DataViewport::new(bounds);
        for o in &ops { apply(&mut vp, o, screen); }
        let v = vp.visible();
        let f = vp.full_bounds();
        prop_assert!(!v.min_x.is_nan() && !v.max_x.is_nan() && !v.min_y.is_nan() && !v.max_y.is_nan());
        prop_assert!(v.min_x >= f.min_x && v.max_x <= f.max_x);
        prop_assert!(v.min_y >= f.min_y && v.max_y <= f.max_y);
    }
}

#[cfg(feature = "line")]
mod chart {
    use super::*;
    use embedded_charts::prelude::*;

    proptest! {
        /// The visible window applied to a line chart draw: no panic, and
        /// nothing outside the viewport.
        #[test]
        fn zoomed_line_chart_draws_inside_viewport(
            // Moderate bounds: the line chart's own handling of huge data
            // (fixed-point overflow) is covered by robustness_line.
            bounds in (-1000.0f32..1000.0, -1000.0f32..1000.0, -1000.0f32..1000.0, -1000.0f32..1000.0)
                .prop_map(|(a, b, c, d)| FloatBounds {
                    min_x: a.min(b), max_x: a.max(b), min_y: c.min(d), max_y: c.max(d),
                }),
            ops in proptest::collection::vec(op(), 0..8),
            viewport in normal_viewport(),
            pts in series_of(0..16),
        ) {
            let mut vp = DataViewport::new(bounds);
            for o in &ops { apply(&mut vp, o, viewport); }
            let v = vp.visible();
            let mut data = StaticDataSeries::<Point2D, 256>::new();
            for p in &pts {
                if vp.contains(*p) { data.push(*p).unwrap(); }
            }
            let _ = v;
            let chart = LineChart::builder().line_color(Rgb565::RED).build().unwrap();
            let mut t = RecordingTarget::<Rgb565>::with_allowed(viewport);
            let _ = chart.draw(&data, &ChartConfig::default(), viewport, &mut t);
            t.assert_inside();
        }
    }
}

#[test]
fn screen_to_data_extreme_coordinates_do_not_overflow() {
    let vp = DataViewport::new(FloatBounds {
        min_x: 0.0,
        max_x: 10.0,
        min_y: 0.0,
        max_y: 10.0,
    });
    let screen = Rectangle::new(Point::new(i32::MAX - 5, i32::MAX - 5), Size::new(100, 100));
    let _ = vp.screen_to_data(Point::new(i32::MIN, i32::MIN), screen);
    let screen = Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(100, 100));
    let _ = vp.screen_to_data(Point::new(i32::MAX, i32::MAX), screen);
}

#[test]
fn highlight_at_extreme_pixels_does_not_overflow() {
    use embedded_charts::interaction::HitResult;
    for c in [
        Point::new(i32::MIN, i32::MIN),
        Point::new(i32::MAX, i32::MAX),
    ] {
        let hit = HitResult {
            series_index: 0,
            point_index: 0,
            point: Point2D::new(0.0, 0.0),
            screen_point: c,
            distance_sq: 0,
        };
        for style in [
            HighlightStyle::crosshair(Rgb565::RED, 4),
            HighlightStyle::square(Rgb565::RED, 4),
        ] {
            let mut t = RecordingTarget::<Rgb565>::new();
            draw_highlight(&hit, &style, &mut t).unwrap();
            let _ = highlight_bounds(&hit, &style);
        }
    }
}

/// The marker was filled as rectangles that do not fit `i32`, on which a
/// display that clips with `Rectangle::intersection` overflows.
#[test]
fn highlight_at_the_limit_fits_a_clipping_display() {
    use embedded_charts::interaction::HitResult;
    let viewports = [
        (i32::MAX, i32::MAX, 1, 1),
        (i32::MAX - 2, 0, 1, 1),
        (0, i32::MAX - 2, 1, 1),
    ];
    for size in [0, 4, u32::MAX] {
        for style in [
            HighlightStyle::crosshair(Rgb565::RED, size),
            HighlightStyle::square(Rgb565::RED, size),
        ] {
            assert_draws_clipped(&viewports, |viewport, target| {
                let hit = HitResult {
                    series_index: 0,
                    point_index: 0,
                    point: Point2D::new(0.0, 0.0),
                    screen_point: viewport.top_left,
                    distance_sq: 0,
                };
                draw_highlight(&hit, &style, target).unwrap();
            });
        }
    }
}
