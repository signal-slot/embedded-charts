//! The open cubic spline with two x values close to each other: the steep slope
//! of the short segment must not throw the curve out of the data beside it.
//!
//! The rule and the limit checked here are documented at
//! `InterpolationType::CubicSpline`. Interpolation is plain `f32` arithmetic and
//! the drawn curve is only checked roughly, so everything here holds for every
//! math backend.

#![cfg(feature = "line")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        CurveChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
    math::interpolation::{CurveInterpolator, InterpolationConfig, InterpolationType},
};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

const GAPS: [f32; 4] = [0.1, 0.01, 0.001, 0.0];
const SUBDIVISIONS: usize = 16;
/// Documented: a segment leaves the y range of its two points by at most this
/// many times the largest step in y among itself and its neighbours.
const LIMIT: f32 = 2.25;

/// The example of the defect. With a gap of 0.001 the curve ran from about
/// -66413 to 53160.
fn example(gap: f32) -> Vec<Point2D> {
    points(&[
        (0.0, 10.0),
        (1.0, 80.0),
        (2.0, 20.0),
        (10.0, 50.0),
        (10.0 + gap, 5.0),
        (20.0, 60.0),
    ])
}

fn points(data: &[(f32, f32)]) -> Vec<Point2D> {
    data.iter().map(|&(x, y)| Point2D::new(x, y)).collect()
}

fn spline(data: &[Point2D]) -> Vec<Point2D> {
    let config = InterpolationConfig::new(InterpolationType::CubicSpline)
        .with_subdivisions(SUBDIVISIONS as u32);
    CurveInterpolator::interpolate(data, &config)
        .unwrap()
        .to_vec()
}

fn range(curve: &[Point2D]) -> (f32, f32) {
    curve
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), p| {
            (low.min(p.y), high.max(p.y))
        })
}

fn assert_within_limit(data: &[Point2D]) {
    let steps: Vec<f32> = data.windows(2).map(|w| (w[1].y - w[0].y).abs()).collect();
    let size = data.iter().fold(0.0f32, |size, p| size.max(p.y.abs()));
    for (i, p) in spline(data).iter().enumerate() {
        let segment = (i / SUBDIVISIONS).min(steps.len() - 1);
        let (a, b) = (data[segment].y, data[segment + 1].y);
        let around = &steps[segment.saturating_sub(1)..(segment + 2).min(steps.len())];
        let limit = LIMIT * around.iter().fold(0.0f32, |m, s| m.max(*s)) + 1e-5 * size;
        assert!(
            a.min(b) - limit <= p.y && p.y <= a.max(b) + limit,
            "{p:?} is more than {limit} outside {a}..{b} in {data:?}"
        );
    }
}

/// The spline without any limit: the three-point slope at each point, where a
/// neighbour at the same x does not count.
fn unlimited(data: &[Point2D]) -> Vec<Point2D> {
    let secant = |i: usize| {
        let (a, b) = (data[i], data[i + 1]);
        (b.x != a.x).then_some((b.x - a.x, (b.y - a.y) / (b.x - a.x)))
    };
    let slope = |i: usize| {
        let before = i.checked_sub(1).and_then(secant);
        let after = (i + 1 < data.len()).then(|| secant(i)).flatten();
        match (before, after) {
            (Some((h0, s0)), Some((h1, s1))) => s0 + (s1 - s0) * (h0 / (h0 + h1)),
            (Some((_, s)), None) | (None, Some((_, s))) => s,
            (None, None) => 0.0,
        }
    };
    let mut curve = Vec::new();
    for (i, w) in data.windows(2).enumerate() {
        let h = w[1].x - w[0].x;
        let (m0, m1) = (h * slope(i), h * slope(i + 1));
        curve.push(w[0]);
        for j in 1..SUBDIVISIONS {
            let t = j as f32 / SUBDIVISIONS as f32;
            let (t2, t3) = (t * t, t * t * t);
            let y = (2.0 * t3 - 3.0 * t2 + 1.0) * w[0].y
                + (t3 - 2.0 * t2 + t) * m0
                + (-2.0 * t3 + 3.0 * t2) * w[1].y
                + (t3 - t2) * m1;
            curve.push(Point2D::new(w[0].x + t * h, y));
        }
    }
    curve.push(data[data.len() - 1]);
    curve
}

fn assert_close(a: &[Point2D], b: &[Point2D], tolerance: f32, what: &str) {
    assert_eq!(a.len(), b.len());
    for (p, q) in a.iter().zip(b) {
        assert!((p.y - q.y).abs() <= tolerance, "{what}: {p:?} and {q:?}");
    }
}

/// The example stays near its data, 5..80. The dip to about -38 after (2, 20) is
/// that of a steep slope before a segment 8 times as long; it does not come from
/// the close x values and is there without them too.
#[test]
fn close_x_values_do_not_throw_the_curve_out() {
    for gap in GAPS {
        let data = example(gap);
        let (low, high) = range(&spline(&data));
        assert!(
            -40.0 <= low && high <= 85.0,
            "gap {gap}: the curve runs from {low} to {high}"
        );
        assert_within_limit(&data);
    }
}

/// The documented limit holds for every spacing, not only for the example:
/// pseudo-random steps in y, and steps in x between 1 and 1e-5.
#[test]
fn overshoot_stays_within_the_documented_limit() {
    let mut state = 1u32;
    let mut random = move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 16) as f32 / 65536.0
    };
    for _ in 0..5000 {
        let mut x = 0.0;
        let data: Vec<Point2D> = (0..5)
            .map(|_| {
                let exponent = (random() * 6.0) as i32;
                x += (0.1 + 0.9 * random()) * [1.0, 0.5, 0.1, 0.01, 1e-3, 1e-4][exponent as usize];
                Point2D::new(x, random() * 200.0 - 100.0)
            })
            .collect();
        assert_within_limit(&data);
    }
}

#[test]
fn the_curve_passes_through_every_point() {
    for gap in GAPS {
        let data = example(gap);
        let curve = spline(&data);
        assert_eq!(curve.len(), (data.len() - 1) * SUBDIVISIONS + 1);
        for (i, p) in data.iter().enumerate() {
            assert_eq!(curve[i * SUBDIVISIONS], *p, "gap {gap}");
        }
    }
}

#[test]
fn points_on_a_straight_line_stay_on_it() {
    // y = 3 - 2 x, without rounding for these x.
    for gap in [0.125, 1.0 / 128.0, 1.0 / 1024.0, 0.0] {
        let data: Vec<_> = [0.0, 1.0, 2.0, 10.0, 10.0 + gap, 20.0]
            .iter()
            .map(|&x| Point2D::new(x, 3.0 - 2.0 * x))
            .collect();
        for p in spline(&data) {
            assert!((p.y - (3.0 - 2.0 * p.x)).abs() <= 1e-4, "gap {gap}: {p:?}");
        }
    }
    // With the decimal gaps the points are on the line only as far as f32 goes.
    for gap in GAPS {
        let data: Vec<_> = example(gap)
            .iter()
            .map(|p| Point2D::new(p.x, 3.0 - 2.0 * p.x))
            .collect();
        for p in spline(&data) {
            assert!((p.y - (3.0 - 2.0 * p.x)).abs() <= 1e-4, "gap {gap}: {p:?}");
        }
    }
}

/// Powers of two scale without rounding, so the points must be equal.
#[test]
fn scaling_the_data_scales_the_curve() {
    for gap in GAPS {
        let data = example(gap);
        let curve = spline(&data);
        for (sx, sy) in [
            (1024.0, 1.0),
            (1.0, 1024.0),
            (0.125, 64.0),
            (-2.0, 1.0),
            (1.0, -0.5),
        ] {
            let scale = |p: &Point2D| Point2D::new(p.x * sx, p.y * sy);
            let scaled: Vec<_> = data.iter().map(scale).collect();
            let expected: Vec<_> = curve.iter().map(scale).collect();
            assert!(spline(&scaled) == expected, "gap {gap}, ({sx}, {sy})");
        }
    }
}

/// No threshold: 1 % less gap changes the curve by a little only, from a gap
/// almost as wide as its neighbours down to the curve of repeated x values.
#[test]
fn the_curve_changes_steadily_with_the_gap() {
    let mut gap = 7.0f32;
    let mut before = spline(&example(gap));
    while gap > 1e-4 {
        gap *= 0.99;
        let curve = spline(&example(gap));
        assert_close(&curve, &before, 1.0, &format!("gap {gap}"));
        before = curve;
    }
    assert_close(&before, &spline(&example(0.0)), 0.05, "gap 0");
}

/// Repeated x values, and neighbouring segments of which none is shorter than an
/// eighth of the other, give exactly the three-point spline.
#[test]
fn repeated_and_ordinary_spacing_is_not_limited() {
    let ordinary: [&[(f32, f32)]; 3] = [
        &[(0.0, 0.0), (1.0, 5.0), (2.0, -7.0), (3.0, 1.0), (4.0, 1.0)],
        &[(0.0, 3.0), (4.0, -90.0), (5.0, 40.0), (9.0, 41.0)],
        &[(-7.0, 0.1), (-6.5, 900.0), (-2.5, 2.0), (1.0, 3.5)],
    ];
    let shapes = ordinary.iter().map(|shape| points(shape));
    for data in shapes.chain([example(0.0)]) {
        let curve = spline(&data);
        assert!(curve == unlimited(&data), "{data:?}: {curve:?}");
    }
}

/// The peak at (1, 80) is visible in the chart: the curve rises over more
/// than a third of the display there. It was an almost flat line.
#[test]
fn the_peak_is_visible_in_a_chart() {
    for gap in GAPS {
        let mut series = StaticDataSeries::<Point2D, 256>::new();
        for p in example(gap) {
            series.push(p).unwrap();
        }
        let config = ChartConfig {
            margins: Margins::new(0, 0, 0, 0),
            background_color: None,
            ..ChartConfig::default()
        };
        let mut display = MockDisplay::<Rgb565>::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);
        let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
        CurveChart::new()
            .draw(&series, &config, viewport, &mut display)
            .unwrap();

        // 20 units of x on 64 columns: x = 0, 1 and 2 are columns 0, 3 and 6.
        let top = |columns: core::ops::Range<i32>| {
            (0..64)
                .find(|&y| {
                    columns
                        .clone()
                        .any(|x| display.get_pixel(Point::new(x, y)).is_some())
                })
                .unwrap()
        };
        let (start, peak, valley) = (top(0..1), top(2..5), top(7..9));
        assert!(
            peak + 22 < start && peak + 22 < valley,
            "gap {gap}: rows {start}, {peak}, {valley}"
        );
    }
}
