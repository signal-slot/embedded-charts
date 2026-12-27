//! What a curve chart does with a line style given to `CurveChart::set_style`,
//! in places where a mutation run found that no other test noticed a changed
//! `src/chart/curve.rs`.
//!
//! The expected pictures follow from the style alone, so the tests hold for
//! every math backend.
#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

use std::collections::BTreeSet;

use embedded_charts::{
    chart::{traits::Chart, CurveChart, LineChartStyle},
    data::{point::Point2D, series::StaticDataSeries},
    math::interpolation::{InterpolationConfig, InterpolationType},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const SIZE: Size = Size::new(120, 90);

/// The pixels drawn in `LINE`. No other colour may be drawn.
#[derive(Default)]
struct Canvas(BTreeSet<(i32, i32)>);

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        SIZE
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            assert_eq!(color, LINE, "at {p:?}");
            self.0.insert((p.x, p.y));
        }
        Ok(())
    }
}

/// Draws straight segments through `points` with `change` made to a plain
/// red style.
fn draw(
    points: &[(f32, f32)],
    change: impl Fn(&mut LineChartStyle<Rgb565>),
) -> BTreeSet<(i32, i32)> {
    let mut chart = CurveChart::new();
    let mut interpolation = InterpolationConfig::default();
    interpolation.interpolation_type = InterpolationType::Linear;
    interpolation.subdivisions = 4;
    chart.set_interpolation_config(interpolation);
    let mut style = LineChartStyle {
        line_color: LINE,
        line_width: 1,
        ..LineChartStyle::default()
    };
    change(&mut style);
    chart.set_style(style);

    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    let viewport = Rectangle::new(Point::zero(), SIZE);
    let mut canvas = Canvas::default();
    chart
        .draw(&data, chart.config(), viewport, &mut canvas)
        .unwrap();
    assert!(!canvas.0.is_empty());
    canvas.0
}

const ZIGZAG: [(f32, f32); 4] = [(0.0, 0.0), (1.0, 8.0), (2.0, 0.0), (3.0, 8.0)];

#[test]
fn line_width_is_limited_to_1_to_10_pixels() {
    // The builder limits the width; `set_style` takes any.
    let rows = |width: u32| {
        // Equal values: a horizontal line, as many rows high as it is wide.
        let flat = draw(&[(0.0, 5.0), (1.0, 5.0), (2.0, 5.0)], |style| {
            style.line_width = width
        });
        let rows: BTreeSet<_> = flat.iter().map(|&(_, y)| y).collect();
        rows.len()
    };
    for (width, want) in [(0, 1), (1, 1), (3, 3), (10, 10), (11, 10), (40, 10)] {
        assert_eq!(rows(width), want, "line_width {width}");
    }
}

#[test]
fn area_without_a_fill_color_is_filled_with_the_line_color() {
    let line = draw(&ZIGZAG, |_| ());
    let filled = draw(&ZIGZAG, |style| {
        style.fill_area = true;
        style.fill_color = None;
    });
    assert!(filled.is_superset(&line));
    // The lowest points are on the bottom of the plot area. Every pixel
    // between the line and that row is filled (`Canvas` checks the colour).
    let bottom = line.iter().map(|&(_, y)| y).max().unwrap();
    for &(x, y) in &line {
        for below in y..bottom {
            assert!(filled.contains(&(x, below)), "({x}, {below}) is empty");
        }
    }
}

#[test]
fn smooth_does_not_bend_the_interpolated_curve() {
    // The interpolation of the curve chart is the only one: `Linear` stays
    // straight whatever `smooth` of the line style says.
    let straight = draw(&ZIGZAG, |style| style.smooth = false);
    let smooth = draw(&ZIGZAG, |style| {
        style.smooth = true;
        style.smooth_subdivisions = 8;
    });
    assert_eq!(smooth, straight);
}
