//! `StackedBarWidth::Auto` with more bars than pixel columns and no spacing:
//! the first bars fill the plot, one column each, and the rest are left out.

#![cfg(feature = "stacked-charts")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        AnimatedStackedBarChart, StackedData,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const WIDTH: usize = 140;
const HEIGHT: usize = 80;

struct Canvas {
    pixels: [[Option<Rgb565>; WIDTH]; HEIGHT],
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(point, color) in pixels {
            // A pixel outside the canvas is outside the plot too.
            assert!(
                (0..WIDTH as i32).contains(&point.x) && (0..HEIGHT as i32).contains(&point.y),
                "pixel outside the canvas: {point:?}"
            );
            self.pixels[point.y as usize][point.x as usize] = Some(color);
        }
        Ok(())
    }
}

/// Two layers of `bars` points each. The points at `empty` are zero in both.
fn data(bars: usize, empty: &[usize]) -> StackedData<Point2D, 256> {
    let mut data = StackedData::new();
    for (value, color) in [(10.0, Rgb565::RED), (5.0, Rgb565::GREEN)] {
        let mut series = StaticDataSeries::<Point2D, 256>::new();
        for x in 0..bars {
            let y = if empty.contains(&x) { 0.0 } else { value };
            series.push(Point2D::new(x as f32, y)).unwrap();
        }
        data.add_layer(series, "layer", color).unwrap();
    }
    data
}

/// Draws `bars` bars with no spacing into a plot of `plot_width` columns set
/// inside a viewport and margins, and checks every pixel of the canvas: the
/// column of each bar with data is filled, everything else is untouched.
fn check(plot_width: u32, bars: usize, empty: &[usize]) {
    let margins = Margins {
        top: 3,
        right: 7,
        bottom: 5,
        left: 9,
    };
    let viewport = Rectangle::new(Point::new(4, 2), Size::new(plot_width + 16, 60));
    let plot = Rectangle::new(Point::new(13, 5), Size::new(plot_width, 52));

    let mut chart = AnimatedStackedBarChart::<Rgb565>::new();
    chart.set_spacing(0);
    let config = ChartConfig {
        margins,
        ..ChartConfig::default()
    };
    let mut canvas = Canvas {
        pixels: [[None; WIDTH]; HEIGHT],
    };
    chart
        .draw(&data(bars, empty), &config, viewport, &mut canvas)
        .unwrap();

    // The tallest stack ends one row below the top of the plot.
    let first_row = plot.top_left.y + 1;
    let end_row = plot.top_left.y + plot.size.height as i32;
    for (y, row) in canvas.pixels.iter().enumerate() {
        for (x, pixel) in row.iter().enumerate() {
            let column = x as i32 - plot.top_left.x;
            let has_bar = column >= 0
                && column < plot_width as i32
                && (column as usize) < bars
                && !empty.contains(&(column as usize));
            let expected = has_bar && (first_row..end_row).contains(&(y as i32));
            assert_eq!(
                pixel.is_some(),
                expected,
                "{bars} bars in {plot_width} columns: pixel ({x}, {y})"
            );
        }
    }
}

#[test]
fn as_many_bars_as_pixels_fill_every_column() {
    check(100, 100, &[]);
}

#[test]
fn one_bar_more_than_pixels_fills_every_column() {
    check(100, 101, &[]);
}

#[test]
fn many_more_bars_than_pixels_stay_inside_the_plot() {
    check(100, 256, &[]);
    check(1, 2, &[]);
    check(1, 256, &[]);
}

#[test]
fn only_the_columns_of_bars_with_data_are_drawn() {
    check(100, 150, &[0, 42, 99, 100]);
}
