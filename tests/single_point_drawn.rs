//! A chart of a single point shows it: a dot as wide as the line, where the
//! point belongs, inside the plot area.

#![cfg(any(feature = "line", feature = "stacked-lines"))]
// Some helpers are only used by some of the chart features.
#![allow(dead_code, unused_imports)]

use embedded_charts::{
    chart::traits::{Chart, ChartBuilder, ChartConfig, Margins},
    data::{point::Point2D, series::StaticDataSeries, DataSeries},
    error::ChartResult,
};
use embedded_graphics::{
    pixelcolor::{Rgb565, RgbColor},
    prelude::*,
    primitives::Rectangle,
};

type Series = StaticDataSeries<Point2D, 256>;

const SIZE: Size = Size::new(101, 81);

/// Records the pixels drawn, and how often single pixels are sent.
struct Frame {
    pixels: Vec<Rgb565>,
    per_pixel: usize,
}

impl Frame {
    fn new() -> Self {
        Self {
            pixels: vec![Rgb565::BLACK; (SIZE.width * SIZE.height) as usize],
            per_pixel: 0,
        }
    }

    fn set(&mut self, p: Point, color: Rgb565) {
        if Rectangle::new(Point::zero(), SIZE).contains(p) {
            self.pixels[(p.y * SIZE.width as i32 + p.x) as usize] = color;
        }
    }

    /// The smallest rectangle around everything drawn, which must be of one
    /// colour and fill it.
    fn dot(&self) -> Option<(Rectangle, Rgb565)> {
        let inked: Vec<(Point, Rgb565)> = Rectangle::new(Point::zero(), SIZE)
            .points()
            .zip(&self.pixels)
            .filter(|(_, &c)| c != Rgb565::BLACK)
            .map(|(p, &c)| (p, c))
            .collect();
        let color = inked.first()?.1;
        let min = |f: fn(Point) -> i32| inked.iter().map(|(p, _)| f(*p)).min().unwrap();
        let max = |f: fn(Point) -> i32| inked.iter().map(|(p, _)| f(*p)).max().unwrap();
        let rect = Rectangle::with_corners(
            Point::new(min(|p| p.x), min(|p| p.y)),
            Point::new(max(|p| p.x), max(|p| p.y)),
        );
        assert_eq!(
            inked.len() as u32,
            rect.size.width * rect.size.height,
            "not a solid rectangle"
        );
        assert!(inked.iter().all(|&(_, c)| c == color), "several colours");
        Some((rect, color))
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        SIZE
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            self.per_pixel += 1;
            self.set(p, c);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        area.points().for_each(|p| self.set(p, color));
        Ok(())
    }
}

fn margins(px: u32) -> Margins {
    Margins {
        top: px,
        bottom: px,
        left: px,
        right: px,
    }
}

fn config(margin: u32) -> ChartConfig<Rgb565> {
    ChartConfig {
        background_color: None,
        margins: margins(margin),
        ..ChartConfig::default()
    }
}

fn series(points: &[(f32, f32)]) -> Series {
    let mut data = Series::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

fn draw<C>(chart: &C, points: &[(f32, f32)], margin: u32) -> Frame
where
    C: Chart<Rgb565, Data = Series, Config = ChartConfig<Rgb565>>,
{
    let mut frame = Frame::new();
    let viewport = Rectangle::new(Point::zero(), SIZE);
    chart
        .draw(&series(points), &config(margin), viewport, &mut frame)
        .unwrap();
    frame
}

fn square(left: i32, top: i32, side: u32) -> Rectangle {
    Rectangle::new(Point::new(left, top), Size::new(side, side))
}

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::chart::{CurveChart, LineChart, LineChartStyle, MarkerStyle};
    #[cfg(feature = "anti-aliasing")]
    use embedded_charts::render::aa::AntiAlias;

    fn line(width: u32) -> LineChart<Rgb565> {
        let mut chart = LineChart::new();
        chart.set_style(LineChartStyle {
            line_color: Rgb565::GREEN,
            line_width: width,
            ..LineChartStyle::default()
        });
        chart
    }

    /// Every variant without visible markers, with a 3 pixel green line.
    fn check_all(expected: Rectangle, points: &[(f32, f32)], margin: u32) {
        let mut styles = vec![];
        for smooth in [false, true] {
            for fill in [false, true] {
                let style = LineChartStyle {
                    line_color: Rgb565::GREEN,
                    line_width: 3,
                    smooth,
                    fill_area: fill,
                    fill_color: fill.then_some(Rgb565::RED),
                    ..LineChartStyle::default()
                };
                #[cfg(feature = "anti-aliasing")]
                styles.push(LineChartStyle {
                    anti_alias: Some(AntiAlias::over(Rgb565::BLACK)),
                    ..style.clone()
                });
                styles.push(LineChartStyle {
                    markers: Some(MarkerStyle {
                        visible: false,
                        ..MarkerStyle::default()
                    }),
                    ..style.clone()
                });
                styles.push(style);
            }
        }
        for style in styles {
            let mut chart = LineChart::new();
            chart.set_style(style.clone());
            let frame = draw(&chart, points, margin);
            assert_eq!(
                frame.dot(),
                Some((expected, Rgb565::GREEN)),
                "line: {style:?}"
            );
            assert_eq!(frame.per_pixel, 0, "line: {style:?}");

            let mut curve: CurveChart<Rgb565> = CurveChart::new();
            curve.set_style(style.clone());
            let frame = draw(&curve, points, margin);
            assert_eq!(
                frame.dot(),
                Some((expected, Rgb565::GREEN)),
                "curve: {style:?}"
            );
            assert_eq!(frame.per_pixel, 0, "curve: {style:?}");
        }
    }

    #[test]
    fn the_dot_is_in_the_middle_of_an_automatic_range() {
        // The plot area is 81 x 61 from (10, 10): its middle is (50, 40).
        check_all(square(49, 39, 3), &[(7.0, -3.0)], 10);
    }

    #[test]
    fn the_dot_follows_the_margins_of_the_passed_config() {
        // 61 x 41 from (20, 20).
        check_all(square(49, 39, 3), &[(7.0, -3.0)], 20);
        // 101 x 81, the whole viewport.
        check_all(square(49, 39, 3), &[(7.0, -3.0)], 0);
    }

    #[test]
    fn the_dot_is_as_wide_as_the_line_and_at_least_one_pixel() {
        for (width, side) in [(0, 1), (1, 1), (2, 2), (5, 5), (10, 10)] {
            let frame = draw(&line(width), &[(1.0, 1.0)], 10);
            let left = 50 - side as i32 / 2;
            let top = 40 - side as i32 / 2;
            assert_eq!(
                frame.dot(),
                Some((square(left, top, side), Rgb565::GREEN)),
                "width {width}"
            );
        }
    }

    #[test]
    fn a_huge_width_stays_inside_the_plot_area() {
        let frame = draw(&line(u32::MAX), &[(1.0, 1.0)], 10);
        let plot = Rectangle::new(Point::new(10, 10), Size::new(81, 61));
        assert_eq!(frame.dot(), Some((plot, Rgb565::GREEN)));
    }

    fn with_axes() -> LineChart<Rgb565> {
        let hidden = |orientation, position| {
            LinearAxis::new(0.0, 10.0, orientation, position)
                .show_line(false)
                .show_ticks(false)
                .show_labels(false)
        };
        let x = hidden(AxisOrientation::Horizontal, AxisPosition::Bottom);
        let y = hidden(AxisOrientation::Vertical, AxisPosition::Left);
        LineChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(3)
            .with_x_axis(x)
            .with_y_axis(y)
            .build()
            .unwrap()
    }

    #[test]
    fn a_fixed_range_places_the_dot_and_hides_a_point_outside_it() {
        let chart = with_axes();
        let at = |point| draw(&chart, &[point], 10).dot().map(|(rect, _)| rect);
        assert_eq!(at((5.0, 5.0)), Some(square(49, 39, 3)));
        // On the limits: the part inside the plot area.
        assert_eq!(at((0.0, 0.0)), Some(square(10, 69, 2)));
        assert_eq!(at((10.0, 10.0)), Some(square(89, 10, 2)));
        for outside in [(-0.5, 5.0), (10.5, 5.0), (5.0, -0.5), (5.0, 10.5)] {
            assert_eq!(at(outside), None, "{outside:?}");
        }
    }

    #[test]
    fn a_point_that_is_not_finite_is_still_an_error() {
        let mut frame = Frame::new();
        let viewport = Rectangle::new(Point::zero(), SIZE);
        let data = series(&[(0.0, f32::NAN)]);
        assert!(line(3)
            .draw(&data, &config(10), viewport, &mut frame)
            .is_err());
        assert_eq!(frame.dot(), None);
    }

    #[test]
    fn margins_that_leave_no_plot_area_draw_nothing() {
        assert_eq!(draw(&line(3), &[(1.0, 1.0)], 60).dot(), None);
    }

    #[test]
    fn markers_alone_show_the_point() {
        let chart = LineChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(9)
            .with_markers(MarkerStyle::default())
            .build()
            .unwrap();
        let frame = draw(&chart, &[(1.0, 1.0)], 10);
        // The default marker is red and 4 pixels wide: no green around it.
        assert!(!frame.pixels.contains(&Rgb565::GREEN));
        assert!(frame.pixels.contains(&Rgb565::RED));
    }

    #[test]
    fn a_failing_display_is_reported() {
        struct Broken;
        impl OriginDimensions for Broken {
            fn size(&self) -> Size {
                SIZE
            }
        }
        impl DrawTarget for Broken {
            type Color = Rgb565;
            type Error = ();
            fn draw_iter<I>(&mut self, _: I) -> Result<(), ()>
            where
                I: IntoIterator<Item = Pixel<Rgb565>>,
            {
                Err(())
            }
        }
        let viewport = Rectangle::new(Point::zero(), SIZE);
        let data = series(&[(1.0, 1.0)]);
        assert_eq!(
            line(3).draw(&data, &config(10), viewport, &mut Broken),
            Err(embedded_charts::error::ChartError::RenderingError)
        );
    }
}
