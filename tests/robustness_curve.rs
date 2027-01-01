//! Robustness properties for the curve chart and the interpolation module.
//!
//! No input may panic. Pixels outside the viewport are not asserted for the
//! curve chart: the interpolated line is drawn by `LineChart`, whose clipping
//! is checked in `robustness_line`; the checks here are about panics, overflow
//! and out-of-range indexing in the curve and interpolation code.
#![cfg(feature = "line")]

mod robustness_support;

use embedded_charts::chart::traits::Chart;
use embedded_charts::chart::{ChartConfig, MarkerShape, MarkerStyle};
use embedded_charts::chart::{CurveChart, CurveChartBuilder};
use embedded_charts::data::series::StaticDataSeries;
use embedded_charts::data::Point2D;
use embedded_charts::math::interpolation::{
    CurveInterpolator, InterpolationConfig, InterpolationIter, InterpolationType,
    MAX_INTERPOLATED_POINTS,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use proptest::prelude::*;
use robustness_support::*;

/// Viewports of ordinary size that reach past `i32::MAX`.
const PAST_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

/// Series used by the draw properties. Under the integer, fixed-point and CORDIC
/// backends the line chart's transform (`src/chart/line.rs`) does
/// its range arithmetic in the backend number type and overflows for huge
/// values, so there the series is limited to small finite values; float
/// backends get the full adversarial set.
#[cfg(any(feature = "floating-point", feature = "libm-math"))]
fn draw_series(len: std::ops::Range<usize>) -> impl Strategy<Value = Vec<Point2D>> {
    series_of(len)
}

#[cfg(not(any(feature = "floating-point", feature = "libm-math")))]
fn draw_series(len: std::ops::Range<usize>) -> impl Strategy<Value = Vec<Point2D>> {
    proptest::collection::vec(
        (-1000.0f32..1000.0, -1000.0f32..1000.0).prop_map(|(x, y)| Point2D::new(x, y)),
        len,
    )
}

fn kind() -> impl Strategy<Value = InterpolationType> {
    prop_oneof![
        Just(InterpolationType::Linear),
        Just(InterpolationType::CubicSpline),
        Just(InterpolationType::CatmullRom),
        Just(InterpolationType::Bezier),
    ]
}

fn subdivisions() -> impl Strategy<Value = u32> {
    prop_oneof![
        Just(0u32),
        Just(1u32),
        Just(2u32),
        3u32..40,
        Just(1000u32),
        Just(u32::MAX),
        any::<u32>(),
    ]
}

fn tension() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(f32::NAN),
        Just(-1.0f32),
        Just(2.0f32),
        Just(f32::INFINITY),
        Just(f32::MAX),
        adversarial_f32(),
        0.0f32..=1.0,
    ]
}

fn config() -> impl Strategy<Value = InterpolationConfig> {
    (kind(), subdivisions(), tension(), any::<bool>()).prop_map(|(k, s, t, c)| {
        InterpolationConfig::new(k)
            .with_subdivisions(s)
            .with_tension(t)
            .with_closed(c)
    })
}

fn fill(points: &[Point2D]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::<Point2D, 256>::new();
    for p in points {
        if s.push(*p).is_err() {
            break;
        }
    }
    s
}

/// Adversarial sizes (0, 1, smaller than the margins) with the top-left kept
/// away from the `i32` limits and the size capped at 4096. Drawing the
/// interpolated line at the `i32` limits or at sizes near `u32::MAX` fails inside
/// `LineChart::draw` (`src/chart/line.rs`); see `curve_draw_i32_extreme_viewports`.
fn sized_viewport() -> impl Strategy<Value = Rectangle> {
    adversarial_viewport().prop_map(|r| {
        Rectangle::new(
            Point::new(
                r.top_left.x.clamp(-1 << 20, 1 << 20),
                r.top_left.y.clamp(-1 << 20, 1 << 20),
            ),
            Size::new(r.size.width.min(4096), r.size.height.min(4096)),
        )
    })
}

fn draw_curve(cfg: InterpolationConfig, points: &[Point2D], viewport: Rectangle, markers: bool) {
    let mut chart = CurveChart::<Rgb565>::new();
    chart.set_interpolation_config(cfg);
    if markers {
        let mut st = chart.style().clone();
        st.markers = Some(MarkerStyle {
            shape: MarkerShape::Circle,
            size: 6,
            color: Rgb565::RED,
            visible: true,
        });
        chart.set_style(st);
    }
    let data = fill(points);
    let mut target = RecordingTarget::<Rgb565>::new();
    let _ = chart.draw(&data, &ChartConfig::default(), viewport, &mut target);
}

proptest! {
    #[test]
    fn interpolate_never_panics(
        pts in long_series_of(0..300usize),
        cfg in config(),
    ) {
        if let Ok(out) = CurveInterpolator::interpolate(&pts, &cfg) {
            prop_assert!(out.len() <= MAX_INTERPOLATED_POINTS);
        }
    }

    #[test]
    fn interpolate_degenerate_series(
        pts in all_equal_series(0..40usize),
        cfg in config(),
    ) {
        let _ = CurveInterpolator::interpolate(&pts, &cfg);
    }

    #[test]
    fn interpolate_unsorted_and_duplicate_x(
        xs in proptest::collection::vec(prop_oneof![Just(0.0f32), Just(1.0), -5.0f32..5.0], 0..40usize),
        ys in proptest::collection::vec(adversarial_f32(), 40usize),
        cfg in config(),
    ) {
        let pts: Vec<Point2D> = xs.iter().zip(ys.iter()).map(|(x, y)| Point2D::new(*x, *y)).collect();
        let _ = CurveInterpolator::interpolate(&pts, &cfg);
    }

    #[test]
    fn iterator_is_safe(
        pts in series_of(0..40usize),
        cfg in config(),
    ) {
        if let Ok(it) = InterpolationIter::new(&pts, &cfg) {
            // `u32::MAX` subdivisions make the iterator very long; bound it.
            for _ in it.take(5000) {}
        }
        if let Ok(it) = InterpolationIter::catmull_rom(&pts, cfg.subdivisions) {
            for _ in it.take(5000) {}
        }
        if let Ok(it) = InterpolationIter::linear(&pts, cfg.subdivisions) {
            for _ in it.take(5000) {}
        }
    }

    #[test]
    fn smoothing_never_panics(
        pts in long_series_of(0..300usize),
        idx in any::<usize>(),
        factor in adversarial_f32(),
        iterations in 0u32..4,
    ) {
        let _ = CurveInterpolator::smooth_point(&pts, idx, factor);
        let _ = CurveInterpolator::smooth_series(&pts, factor, iterations);
    }

    #[test]
    fn curve_draw_never_panics(
        pts in draw_series(0..40usize),
        cfg in config(),
        viewport in prop_oneof![normal_viewport(), sized_viewport()],
        markers in any::<bool>(),
    ) {
        draw_curve(cfg, &pts, viewport, markers);
    }

    #[test]
    fn curve_draw_tiny_viewports(
        pts in draw_series(0..12usize),
        cfg in config(),
        viewport in sized_viewport(),
    ) {
        draw_curve(cfg, &pts, viewport, true);
    }

    #[test]
    fn curve_draw_all_equal(
        pts in all_equal_series(0..12usize),
        cfg in config(),
        viewport in normal_viewport(),
    ) {
        draw_curve(cfg, &pts, viewport, true);
    }

    #[test]
    fn curve_draw_full_capacity(
        cfg in config(),
        viewport in normal_viewport(),
        y in adversarial_f32(),
    ) {
        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for i in 0..256 {
            prop_assert!(data.push(Point2D::new(i as f32, y)).is_ok());
        }
        // One past capacity is an error, not a panic.
        prop_assert!(data.push(Point2D::new(0.0, 0.0)).is_err());
        let mut chart = CurveChart::<Rgb565>::new();
        chart.set_interpolation_config(cfg);
        let mut target = RecordingTarget::<Rgb565>::new();
        let _ = chart.draw(&data, &ChartConfig::default(), viewport, &mut target);
    }

    #[test]
    fn builder_clamps(
        k in kind(),
        s in subdivisions(),
        t in tension(),
        closed in any::<bool>(),
        width in any::<u32>(),
    ) {
        let chart = CurveChartBuilder::<Rgb565>::new()
            .interpolation_type(k)
            .subdivisions(s)
            .tension(t)
            .closed(closed)
            .line_width(width)
            .build();
        if let Ok(chart) = chart {
            let c = chart.interpolation_config();
            prop_assert!((2..=32).contains(&c.subdivisions));
            prop_assert!(c.tension >= 0.0 && c.tension <= 1.0 || c.tension.is_nan());
        }
    }
}

/// Top-left near `i32::MIN`/`i32::MAX`. Both `CurveChart::draw` and the line
/// chart it delegates to must survive extreme viewports without overflowing.
#[test]
fn curve_draw_i32_extreme_viewports() {
    let mut runner = proptest::test_runner::TestRunner::default();
    runner
        .run(
            &(series_of(0..12usize), config(), adversarial_viewport()),
            |(pts, cfg, vp)| {
                draw_curve(cfg, &pts, vp, true);
                Ok(())
            },
        )
        .unwrap();
}

/// Regression: `Margins::apply_to` added the margin to the top-left without
/// saturating, so a viewport at `i32::MAX` overflowed (reached from the
/// single-point path of `CurveChart::draw`). The fix is already on main; this
/// keeps it from coming back.
#[test]
fn single_point_in_viewport_at_i32_max() {
    let vp = Rectangle::new(Point::new(i32::MAX, i32::MAX), Size::new(0, 0));
    draw_curve(
        InterpolationConfig::default(),
        &[Point2D::new(1.0, 1.0)],
        vp,
        false,
    );
}

fn two_points() -> [Point2D; 3] {
    [
        Point2D::new(0.0, 0.0),
        Point2D::new(1.0, 2.0),
        Point2D::new(2.0, 1.0),
    ]
}

/// Regression: markers of a curve in a viewport beyond `i32::MAX / 4` made the
/// circle primitive overflow its `i32` arithmetic.
#[test]
fn marker_at_i32_limits_does_not_overflow() {
    for x in [1_500_000_000, 2_000_000_000, -2_000_000_000] {
        let vp = Rectangle::new(Point::new(x, 0), Size::new(100, 100));
        draw_curve(InterpolationConfig::default(), &two_points(), vp, true);
    }
}

/// Regression: an infinite or NaN tension (reachable through
/// `set_interpolation_config`) turned Bezier control points into inf/NaN, which
/// overflowed the backend number type of the line transform under fixed-point.
#[test]
fn non_finite_tension_gives_finite_curve() {
    let pts = [
        Point2D::new(0.0, 0.0),
        Point2D::new(0.0, 0.0),
        Point2D::new(-16.9, 288.7),
    ];
    for tension in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 1e30, -5.0] {
        let cfg = InterpolationConfig::new(InterpolationType::Bezier)
            .with_subdivisions(4)
            .with_tension(tension);
        let out = CurveInterpolator::interpolate(&pts, &cfg).unwrap();
        assert!(out.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
        let it = InterpolationIter::new(&pts, &cfg).unwrap();
        assert!(it.take(100).all(|p| p.x.is_finite() && p.y.is_finite()));
        draw_curve(
            cfg,
            &pts,
            Rectangle::new(Point::zero(), Size::new(40, 40)),
            false,
        );
    }
}

/// Regression: infinite x values with a zero-size viewport at `i32::MIN`
/// overflowed in the line chart transform.
#[test]
fn infinite_x_in_viewport_at_i32_min() {
    let vp = Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(0, 0));
    let mut cfg = InterpolationConfig::default();
    cfg.interpolation_type = InterpolationType::Linear;
    cfg.subdivisions = 0;
    cfg.tension = f32::NAN;
    cfg.closed = false;
    draw_curve(
        cfg,
        &[
            Point2D::new(f32::INFINITY, -572249400000.0),
            Point2D::new(f32::INFINITY, 1.1754944e-38),
        ],
        vp,
        true,
    );
}

#[test]
fn clipping_target_curve() {
    let chart = CurveChart::<Rgb565>::builder()
        .background_color(Rgb565::BLACK)
        .with_title("T")
        .build()
        .unwrap();
    assert_draws_clipped(CLIPPING_VIEWPORTS, |viewport, target| {
        let _ = chart.draw(&clipping_series(), chart.config(), viewport, target);
    });
}

#[test]
fn clipping_target_curve_past_limit() {
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::grid::{GridBuilder, GridSpacing};
    for background in [false, true] {
        let builder = || {
            let b = CurveChart::<Rgb565>::builder().with_title("T");
            if background {
                b.background_color(Rgb565::BLACK)
            } else {
                b
            }
        };
        let marker = MarkerStyle {
            shape: MarkerShape::Circle,
            size: 6,
            color: Rgb565::RED,
            visible: true,
        };
        let grid = GridBuilder::new()
            .horizontal_linear(GridSpacing::Auto)
            .vertical_linear(GridSpacing::Pixels(20));
        let x_axis = LinearAxis::new(0.0, 2.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
        let y_axis = LinearAxis::new(0.0, 3.0, AxisOrientation::Vertical, AxisPosition::Left);
        let charts = [
            builder(),
            builder().with_markers(marker),
            builder().fill_area(Rgb565::BLUE),
            builder()
                .with_grid(grid.build())
                .with_x_axis(x_axis)
                .with_y_axis(y_axis),
        ];
        for chart in charts {
            let chart = chart.build().unwrap();
            assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
                let _ = chart.draw(&clipping_series(), chart.config(), viewport, target);
            });
        }
    }
}
