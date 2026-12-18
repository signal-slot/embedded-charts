//! Robustness properties for `BarChart` (see docs/ROBUSTNESS.md, bar table).
#![cfg(feature = "bar")]

mod robustness_support;

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, Margins},
        BarChart, BarOrientation, BarWidth,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use robustness_support::*;

fn series(pts: &[Point2D]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for p in pts {
        let _ = data.push(*p);
    }
    data
}

/// Build a bar chart whose own config carries `margins` and `background`.
/// `draw_bars` reads the margins from the chart's config while `draw` reads
/// the background from the config passed to it, so both are set on the chart
/// and the chart's config is what gets passed to `draw`.
fn chart_with(
    o: BarOrientation,
    w: BarWidth,
    sp: u32,
    margins: Margins,
    colors: &[Rgb565],
    background: Option<Rgb565>,
    stacked: bool,
) -> BarChart<Rgb565> {
    let mut chart = BarChart::builder()
        .orientation(o)
        .bar_width(w)
        .spacing(sp)
        .colors(colors)
        .stacked(stacked)
        .build()
        .unwrap();
    let mut config = chart.config().clone();
    config.margins = margins;
    config.background_color = background;
    chart.set_config(config);
    chart
}

/// Regression: `draw_bars` accumulated each bar position in `u32`/`i32` and
/// added it to the `i32` viewport corner without checking, and computed
/// `total_spacing = spacing * (count - 1)` in `u32`. Both overflowed (a panic
/// in debug builds) for a viewport at the `i32` limits, a spacing of
/// `u32::MAX` or many bars. Positions are now `i64`, clipped to the
/// margin-reduced draw area, and the sums saturate.
#[test]
fn regression_extreme_viewport_bars() {
    // 20 points so `current_pos` walks far enough to overflow.
    let pts: Vec<Point2D> = (0..20).map(|i| Point2D::new(i as f32, i as f32)).collect();
    let data = series(&pts);
    for o in [BarOrientation::Vertical, BarOrientation::Horizontal] {
        // `BarWidth::Fixed(u32::MAX)` is not exercised here: on unfixed code a
        // bar wider than `i32::MAX` hangs in the pixel walk before any
        // overflow, so it would not demonstrate the panic. The property tests
        // below cover it on the fixed code (the bar is clipped to the draw
        // area).
        for w in [
            BarWidth::Auto,
            BarWidth::Percentage(1.0),
            BarWidth::Fixed(1),
        ] {
            for sp in [0u32, 2, u32::MAX] {
                for margins in [Margins::all(10), Margins::all(0)] {
                    // A background exercises the fill as well: embedded-graphics
                    // computes the rectangle centre when filling, which overflowed
                    // for a viewport past i32::MAX.
                    let chart = chart_with(o, w, sp, margins, &[Rgb565::RED], Some(Rgb565::BLACK), false);
                    for vp in [
                        // Corners at the i32 limits.
                        Rectangle::new(Point::new(i32::MAX, i32::MAX), Size::new(0, 0)),
                        Rectangle::new(Point::new(i32::MAX - 20, i32::MAX - 20), Size::new(20, 20)),
                        Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(20, 20)),
                        Rectangle::new(Point::new(0, i32::MAX - 5), Size::new(20, 20)),
                        Rectangle::new(Point::new(i32::MAX - 5, 0), Size::new(20, 20)),
                        // Zero-width or zero-height, and smaller than the
                        // margins: an empty draw area draws nothing.
                        Rectangle::new(Point::new(-1, 0), Size::new(0, 20)),
                        Rectangle::new(Point::new(0, 0), Size::new(20, 0)),
                        Rectangle::new(Point::new(0, 0), Size::new(10, 10)),
                    ] {
                        let mut t = RecordingTarget::<Rgb565>::new();
                        let _ = chart.draw(&data, chart.config(), vp, &mut t);
                    }
                }
            }
        }
    }
}

/// Non-finite values (NaN, ±inf) are skipped instead of normalised to NaN,
/// and a `f32::MIN..f32::MAX` data range no longer yields a NaN bar height
/// (the range overflows `f32`; the normalisation halves the terms first).
/// An all-NaN series draws nothing. Nothing is drawn outside the viewport.
#[test]
fn regression_non_finite_values_skip_bar() {
    let vp = Rectangle::new(Point::new(0, 0), Size::new(100, 100));
    for o in [BarOrientation::Vertical, BarOrientation::Horizontal] {
        for pts in [
            vec![Point2D::new(0.0, f32::NAN)],
            vec![Point2D::new(0.0, f32::INFINITY), Point2D::new(1.0, 1.0)],
            vec![Point2D::new(0.0, f32::NEG_INFINITY)],
            vec![Point2D::new(0.0, f32::MAX), Point2D::new(1.0, f32::MIN)],
        ] {
            let chart = chart_with(
                o,
                BarWidth::Fixed(10),
                2,
                Margins::all(10),
                &[Rgb565::RED],
                None,
                false,
            );
            let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
            let _ = chart.draw(&series(&pts), chart.config(), vp, &mut t);
            t.assert_inside();
            if pts.iter().all(|p| p.y.is_nan()) {
                // Every bar is skipped: nothing at all is drawn.
                assert_eq!(t.pixels(), 0, "an all-NaN series must draw nothing");
            }
        }
    }
}
