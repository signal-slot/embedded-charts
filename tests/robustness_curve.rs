//! Robustness properties for the curve chart and the interpolation module.
//!
//! No input may panic. Pixels outside the viewport are not asserted for the
//! curve chart: the interpolated line is drawn by `LineChart`, whose clipping
//! is owned by the line item (`robustness_line`); the checks here are about
//! panics, overflow and out-of-range indexing in the curve and interpolation
//! code.
#![cfg(feature = "line")]

mod robustness_support;

use embedded_charts::chart::traits::Chart;
use embedded_charts::chart::{ChartConfig, MarkerShape, MarkerStyle};
use embedded_charts::chart::CurveChart;
use embedded_charts::data::series::StaticDataSeries;
use embedded_charts::data::Point2D;
use embedded_charts::math::interpolation::{
    CurveInterpolator, InterpolationConfig, InterpolationIter, InterpolationType,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use robustness_support::*;

fn fill(points: &[Point2D]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::<Point2D, 256>::new();
    for p in points {
        if s.push(*p).is_err() {
            break;
        }
    }
    s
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