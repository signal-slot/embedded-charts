//! The stacked line chart draws only inside the viewport passed to `draw`:
//! strokes wider than one pixel used to paint next to the chart.
//!
//! No pinned positions, so the checks hold for every maths backend.

#![cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        AnimatedStackedLineChart, StackedData,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::collections::HashMap;

const W: u32 = 80;
const H: u32 = 60;
/// Where the viewport is put on the canvas: at the origin, moved, and partly
/// at negative coordinates.
const CORNERS: [Point; 3] = [Point::new(0, 0), Point::new(37, 23), Point::new(-30, -20)];

/// A display, usually larger than the viewport, that keeps what it shows.
struct Canvas {
    area: Rectangle,
    pixels: HashMap<(i32, i32), Rgb565>,
}

impl Canvas {
    fn new(area: Rectangle) -> Self {
        let pixels = HashMap::new();
        Self { area, pixels }
    }

    fn large() -> Self {
        Self::new(Rectangle::new(Point::new(-300, -300), Size::new(800, 800)))
    }

    /// Pixels outside (`false`) or inside (`true`) of `area`.
    fn part(&self, area: Rectangle, inside: bool) -> HashMap<(i32, i32), Rgb565> {
        let pixels = self.pixels.iter().map(|(p, c)| (*p, *c));
        pixels
            .filter(|((x, y), _)| area.contains(Point::new(*x, *y)) == inside)
            .collect()
    }
}

impl Dimensions for Canvas {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if self.area.contains(p) {
                self.pixels.insert((p.x, p.y), c);
            }
        }
        Ok(())
    }

    /// Only the part on the display, in `i64`: areas may be huge here.
    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let range = |a: i32, n: u32, b: i32, m: u32| {
            let end = (a as i64 + n as i64).min(b as i64 + m as i64);
            a.max(b) as i64..end
        };
        let (a, b) = (area, self.area);
        for y in range(a.top_left.y, a.size.height, b.top_left.y, b.size.height) {
            for x in range(a.top_left.x, a.size.width, b.top_left.x, b.size.width) {
                self.pixels.insert((x as i32, y as i32), color);
            }
        }
        Ok(())
    }
}

/// `draw` writes nothing outside its viewport, and inside it the picture that
/// a display of just that size shows.
fn assert_inside(case: &str, draw: impl Fn(Rectangle, &mut Canvas)) {
    for corner in CORNERS {
        let viewport = Rectangle::new(corner, Size::new(W, H));
        let (mut large, mut exact) = (Canvas::large(), Canvas::new(viewport));
        draw(viewport, &mut large);
        draw(viewport, &mut exact);
        let outside = large.part(viewport, false).len();
        assert_eq!(outside, 0, "{case} at {corner:?}: pixels outside");
        let shown = large.part(viewport, true);
        assert!(!shown.is_empty(), "{case} at {corner:?}: nothing drawn");
        assert!(shown == exact.part(viewport, true), "{case} at {corner:?}");
    }
}

/// Viewports at the `i32` limits, where `clipped()` alone would overflow.
fn extreme_viewports() -> impl Iterator<Item = Rectangle> {
    let corners = [i32::MIN, -(1 << 30), -5, 1 << 21, i32::MAX - 10, i32::MAX];
    let sizes = [0, 60, 1 << 21, i32::MAX as u32, u32::MAX];
    corners.into_iter().flat_map(move |c| {
        let area = move |s| Rectangle::new(Point::new_equal(c), Size::new_equal(s));
        sizes.into_iter().map(area)
    })
}

fn config(margin: u32) -> ChartConfig<Rgb565> {
    ChartConfig {
        margins: Margins::all(margin),
        ..ChartConfig::default()
    }
}

/// Two layers that touch the bottom, the top and both sides of the plot.
fn data() -> StackedData<Point2D, 256> {
    let mut data = StackedData::new();
    let layers = [[0.0, 9.0, 0.0, 9.0], [3.0, 0.0, 9.0, 1.0]];
    for (layer, color) in layers.iter().zip([Rgb565::RED, Rgb565::GREEN]) {
        let mut series = StaticDataSeries::new();
        for (x, y) in layer.iter().enumerate() {
            series.push(Point2D::new(x as f32, *y)).unwrap();
        }
        data.add_layer(series, "layer", color).unwrap();
    }
    data
}

fn chart(line_width: u32) -> AnimatedStackedLineChart<Rgb565> {
    let builder = AnimatedStackedLineChart::builder();
    builder.line_width(line_width).build().unwrap()
}

#[test]
fn wide_strokes_stay_inside_the_viewport() {
    for (width, margin) in [(3, 0), (4, 0), (7, 0), (10, 0), (10, 2), (30, 10)] {
        let case = format!("line width {width} margin {margin}");
        assert_inside(&case, |viewport, canvas| {
            let config = config(margin);
            chart(width)
                .draw(&data(), &config, viewport, canvas)
                .unwrap()
        });
    }
}

/// A steep first segment put one column of the default stroke, two pixels
/// wide, left of the viewport.
#[test]
fn the_default_stroke_stays_inside_the_viewport() {
    let mut series = StaticDataSeries::new();
    for i in 0..40 {
        let y = [0.0, 50.0][i % 2];
        series.push(Point2D::new(i as f32, y)).unwrap();
    }
    let mut data = StackedData::new();
    data.add_layer(series, "layer", Rgb565::RED).unwrap();
    let chart = AnimatedStackedLineChart::new();
    assert_inside("default stroke", |viewport, canvas| {
        chart.draw(&data, &config(0), viewport, canvas).unwrap()
    });
}

#[test]
fn extreme_viewports_do_not_panic() {
    // The areas are filled row by row, so sizes between a display's and the
    // largest one would only take long.
    let sizes = |v: &Rectangle| v.size.height <= 60 || v.size.height == u32::MAX;
    for width in [1, 10] {
        // At `i32::MIN` a stroke of 2 pixels or more may overflow inside
        // embedded-graphics, before it reaches the clip.
        let drawable = |v: &Rectangle| width < 2 || v.top_left.x != i32::MIN;
        for viewport in extreme_viewports().filter(sizes).filter(drawable) {
            let _ = chart(width).draw(&data(), &config(0), viewport, &mut Canvas::large());
        }
    }
}

/// A viewport far wider than the display still shows the part on it. It takes
/// many points: embedded-graphics overflows on very long single lines.
#[test]
fn a_huge_viewport_is_drawn_where_it_meets_the_display() {
    let mut series = StaticDataSeries::new();
    for i in 0..256 {
        series.push(Point2D::new(i as f32, 5.0)).unwrap();
    }
    let mut data = StackedData::new();
    data.add_layer(series, "layer", Rgb565::RED).unwrap();

    let mut canvas = Canvas::large();
    let viewport = Rectangle::new(Point::zero(), Size::new((1 << 20) + 100, 60));
    chart(1)
        .draw(&data, &config(0), viewport, &mut canvas)
        .unwrap();
    assert!(!canvas.pixels.is_empty());
}
