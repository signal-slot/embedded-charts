//! `CurveChart` behaviour that no other test notices when it breaks.
//!
//! Every test compares pictures drawn by the same build, so no rounding of a
//! math backend is pinned.

#![cfg(feature = "line")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        CurveChart, LineChartStyle, MarkerShape, MarkerStyle,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

const DATA: [(f32, f32); 5] = [(0.0, 1.0), (1.0, 8.0), (2.0, 2.0), (3.0, 9.0), (4.0, 3.0)];

fn draw(
    chart: &CurveChart<Rgb565>,
    data: &[(f32, f32)],
    config: &ChartConfig<Rgb565>,
) -> MockDisplay<Rgb565> {
    let mut series = StaticDataSeries::<Point2D, 256>::new();
    for &(x, y) in data {
        series.push(Point2D::new(x, y)).unwrap();
    }
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);
    let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
    chart.draw(&series, config, viewport, &mut display).unwrap();
    display
}

/// The picture of a default chart whose style was changed with `set_style`.
fn styled(change: impl FnOnce(&mut LineChartStyle<Rgb565>)) -> MockDisplay<Rgb565> {
    let mut chart = CurveChart::new();
    let mut style = chart.style().clone();
    change(&mut style);
    chart.set_style(style);
    draw(&chart, &DATA, chart.config())
}

#[test]
fn base_chart_is_the_configured_chart() {
    let chart = CurveChart::builder()
        .line_color(Rgb565::RED)
        .line_width(3)
        .build()
        .unwrap();
    assert_eq!(chart.base_chart().style().line_color, Rgb565::RED);
    assert_eq!(chart.base_chart().style().line_width, 3);
}

/// A single point is placed with the margins passed to `draw`, not with those
/// stored in the chart.
#[test]
fn a_single_point_uses_the_passed_margins() {
    let chart = |margins| {
        CurveChart::builder()
            .with_markers(MarkerStyle {
                shape: MarkerShape::Square,
                size: 4,
                color: Rgb565::GREEN,
                visible: true,
            })
            .margins(margins)
            .build()
            .unwrap()
    };
    let without = chart(Margins::new(0, 0, 0, 0));
    let with = chart(Margins::new(0, 0, 0, 30));
    let point = [(5.0, 10.0)];

    let passed = draw(&without, &point, with.config());
    assert!(passed.eq(&draw(&with, &point, with.config())));
    assert!(!passed.eq(&draw(&without, &point, without.config())));
}

/// `set_style` does not limit the width as the builder does; drawing does.
#[test]
fn the_line_width_is_limited_when_drawing() {
    let width = |line_width| styled(|style| style.line_width = line_width);
    assert!(width(0).eq(&width(1)));
    assert!(width(20).eq(&width(10)));
    assert!(!width(1).eq(&width(10)));
}

#[test]
fn an_area_without_a_fill_color_has_the_line_color() {
    let fill = |fill_area, fill_color| {
        styled(|style| {
            style.fill_area = fill_area;
            style.fill_color = fill_color;
        })
    };
    let line_color = CurveChart::<Rgb565>::new().style().line_color;
    assert!(fill(true, None).eq(&fill(true, Some(line_color))));
    assert!(!fill(true, None).eq(&fill(false, None)));
}

/// The interpolated curve is not smoothed a second time.
#[test]
fn a_smooth_style_does_not_smooth_the_curve_again() {
    let smooth = |smooth| {
        styled(|style| {
            style.smooth = smooth;
            style.smooth_subdivisions = 8;
        })
    };
    assert!(smooth(true).eq(&smooth(false)));
}
