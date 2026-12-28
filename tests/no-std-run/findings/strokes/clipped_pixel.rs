//! A line one pixel wide that is clipped or clamped to a single pixel keeps
//! that pixel. The library draws it without the patches of this directory;
//! `check.sh` runs this test with and without them.
//!
//! It is not part of a patch, so it also judges a patch whose own test is old.

use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::chart::{
    AnimatedStackedLineChart, ConnectionStyle, CurveChart, LinePattern, ScatterChart, StackedData,
};
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: i32 = 100;
const LAST: f32 = 64.0;
/// The plot: 65 x 65 pixels for axes of 0 to 64, so data (x, y) is on pixel
/// (10 + x, 74 - y).
const PLOT: Rectangle = Rectangle::new(Point::new(10, 10), Size::new(65, 65));
/// Lines through data outside the plot, and the only pixel of it they touch
const TOUCHING: [([(f32, f32); 2], (i32, i32)); 2] = [
    ([(-8.0, 8.0), (8.0, -8.0)], (10, 74)),
    ([(56.0, 72.0), (72.0, 56.0)], (74, 10)),
];

struct Frame(Vec<Rgb565>);

impl Frame {
    fn new() -> Self {
        Self(vec![Rgb565::BLACK; (SIDE * SIDE) as usize])
    }

    fn lit(&self) -> Vec<(i32, i32)> {
        let all = (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)));
        let lit = |&(x, y): &(i32, i32)| self.0[(y * SIDE + x) as usize] != Rgb565::BLACK;
        all.filter(lit).collect()
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(SIDE as u32, SIDE as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if (0..SIDE).contains(&p.x) && (0..SIDE).contains(&p.y) {
                self.0[(p.y * SIDE + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

fn series(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

/// Only the range of an axis: nothing of the axis itself is drawn.
fn range(orientation: AxisOrientation, position: AxisPosition) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(0.0, LAST, orientation, position)
        .show_line(false)
        .show_ticks(false)
        .show_labels(false)
        .show_grid(false)
}

fn x_axis() -> LinearAxis<f32, Rgb565> {
    range(AxisOrientation::Horizontal, AxisPosition::Bottom)
}

fn y_axis() -> LinearAxis<f32, Rgb565> {
    range(AxisOrientation::Vertical, AxisPosition::Left)
}

fn config() -> ChartConfig<Rgb565> {
    ChartConfig {
        margins: Margins::all(0),
        background_color: None,
        ..ChartConfig::default()
    }
}

/// Patch 1. A scatter chart clips its connection lines to the axis ranges.
#[test]
fn a_scatter_connection_that_touches_a_corner_draws_it() {
    for (points, pixel) in TOUCHING {
        for pattern in [LinePattern::Solid, LinePattern::Dashed] {
            let chart = ScatterChart::builder()
                .point_size(0)
                .with_connections(ConnectionStyle {
                    color: Rgb565::GREEN,
                    width: 1,
                    pattern,
                })
                .with_x_axis(x_axis())
                .with_y_axis(y_axis())
                .build()
                .unwrap();
            let mut frame = Frame::new();
            chart
                .draw(&series(&points), &config(), PLOT, &mut frame)
                .unwrap();
            assert_eq!(frame.lit(), [pixel], "{pattern:?} {points:?}");
        }
    }
}

/// Patch 5, stacked charts. Negative stacks are clamped to the baseline: in a
/// plot one pixel wide that leaves one pixel of the whole line.
#[test]
fn a_stacked_line_clamped_to_one_pixel_draws_it() {
    let mut data = StackedData::<Point2D, 256>::new();
    data.add_layer(series(&[(0.0, -5.0), (1.0, -3.0)]), "", Rgb565::RED)
        .unwrap();
    let chart = AnimatedStackedLineChart::builder().line_width(1);
    let chart = chart.build().unwrap();
    let mut frame = Frame::new();
    // The default margins of 10 leave 1 x 70 pixels.
    let viewport = Rectangle::new(Point::new(30, 5), Size::new(21, 90));
    chart
        .draw(&data, chart.config(), viewport, &mut frame)
        .unwrap();
    assert_eq!(frame.lit(), [(40, 84)]);
}

/// Patch 5, line and curve charts. These do not move the ends of a line that
/// leaves the plot, so its segments keep their length: only the target cuts.
/// Before `dabf2bb`, `integer-math` rounds so that a neighbour is lit as well.
#[test]
fn a_line_or_curve_that_touches_a_corner_draws_it() {
    for (points, pixel) in TOUCHING {
        for smooth in [false, true] {
            let chart = LineChart::builder().line_width(1).smooth(smooth);
            let chart = chart.with_x_axis(x_axis()).with_y_axis(y_axis());
            let chart = chart.build().unwrap();
            let mut frame = Frame::new();
            let mut plot_only = frame.clipped(&PLOT);
            chart
                .draw(&series(&points), &config(), PLOT, &mut plot_only)
                .unwrap();
            assert!(frame.lit().contains(&pixel), "smooth {smooth} {points:?}");
        }
        // A curve chart clips the target to its viewport itself.
        let chart = CurveChart::builder().line_width(1);
        let chart = chart.with_x_axis(x_axis()).with_y_axis(y_axis());
        let chart = chart.build().unwrap();
        let mut frame = Frame::new();
        chart
            .draw(&series(&points), &config(), PLOT, &mut frame)
            .unwrap();
        assert!(frame.lit().contains(&pixel), "curve {points:?}");
    }
}
