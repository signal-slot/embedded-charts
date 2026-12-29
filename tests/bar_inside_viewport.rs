//! `BarChart` draws only inside the viewport passed to `draw`: half of a wide
//! border lies outside its bar and used to paint next to the chart.
//!
//! No pinned positions, so the checks hold for every maths backend.

#![cfg(feature = "bar")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        BarChart, BarChartBuilder, BarOrientation, BarWidth,
    },
    data::{point::Point2D, series::StaticDataSeries},
    style::{BorderStyle, LineStyle},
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

/// `bars` bars, some of them negative.
fn data(bars: usize) -> StaticDataSeries<Point2D, 256> {
    let mut series = StaticDataSeries::new();
    for i in 0..bars {
        let y = [30.0, -20.0, 50.0, 10.0, -35.0, 44.0][i % 6];
        series.push(Point2D::new(i as f32, y)).unwrap();
    }
    series
}

fn chart(orientation: BarOrientation, width: BarWidth, border: u32) -> BarChartBuilder<Rgb565> {
    BarChart::builder()
        .orientation(orientation)
        .bar_width(width)
        .with_border(BorderStyle::new(
            LineStyle::solid(Rgb565::YELLOW).width(border),
        ))
}

#[test]
fn borders_stay_inside_the_viewport() {
    for orientation in [BarOrientation::Vertical, BarOrientation::Horizontal] {
        // The bars of `Fixed(40)` run past the end of the viewport.
        for (width, bars) in [(BarWidth::Auto, 6), (BarWidth::Fixed(40), 12)] {
            for (border, margin) in [(2, 0), (3, 0), (10, 0), (10, 2), (30, 10)] {
                let chart = chart(orientation, width, border).build().unwrap();
                let case = format!("{orientation:?} {width:?} border {border} margin {margin}");
                assert_inside(&case, |viewport, canvas| {
                    let config = config(margin);
                    chart.draw(&data(bars), &config, viewport, canvas).unwrap()
                });
            }
        }
    }
}

#[test]
fn extreme_viewports_do_not_panic() {
    for orientation in [BarOrientation::Vertical, BarOrientation::Horizontal] {
        for border in [0, 1, 10] {
            let chart = chart(orientation, BarWidth::Auto, border);
            let chart = chart.build().unwrap();
            // At `i32::MIN` a stroke of 2 pixels or more overflows inside
            // embedded-graphics, before it reaches the clip.
            let drawable = |v: &Rectangle| border < 2 || v.top_left.x != i32::MIN;
            for viewport in extreme_viewports().filter(drawable) {
                let _ = chart.draw(&data(6), &config(0), viewport, &mut Canvas::large());
            }
        }
    }
}

/// A viewport far larger than the display still shows the part on it.
#[test]
fn a_huge_viewport_is_drawn_where_it_meets_the_display() {
    let chart = chart(BarOrientation::Vertical, BarWidth::Auto, 2);
    let chart = chart.build().unwrap();
    let mut canvas = Canvas::large();
    let viewport = Rectangle::new(Point::zero(), Size::new((1 << 20) + 100, 60));
    chart
        .draw(&data(6), &config(0), viewport, &mut canvas)
        .unwrap();
    assert!(!canvas.pixels.is_empty());
}
