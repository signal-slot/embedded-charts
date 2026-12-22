//! `AnimatedBarChart` holds settings only, so it is about as small as
//! `BarChart`, and it draws exactly the data it is given.

#![cfg(all(feature = "bar", feature = "animations"))]

use core::mem::size_of;
use embedded_charts::{
    chart::{
        traits::{AnimatedChart, Chart, ChartBuilder},
        AnimatedBarChart, BarChart, BarOrientation, BarWidth,
    },
    data::{point::Point2D, series::StaticDataSeries},
    style::{BorderStyle, LineStyle},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Room for a few settings of its own, far below a data series.
const ALLOWANCE: usize = 64;

const WIDTH: usize = 64;
const HEIGHT: usize = 48;

struct Frame([Rgb565; WIDTH * HEIGHT]);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            if (0..WIDTH as i32).contains(&p.x) && (0..HEIGHT as i32).contains(&p.y) {
                self.0[p.y as usize * WIDTH + p.x as usize] = color;
            }
        }
        Ok(())
    }
}

#[test]
fn animated_bar_chart_is_about_as_small_as_bar_chart() {
    let animated = size_of::<AnimatedBarChart<Rgb565>>();
    let plain = size_of::<BarChart<Rgb565>>();
    assert!(
        animated <= plain + ALLOWANCE,
        "AnimatedBarChart {animated} bytes, BarChart {plain} bytes"
    );
}

#[test]
fn animated_bar_chart_draws_the_same_pixels_as_bar_chart() {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (x, y) in [6.0, -3.0, 9.0, 0.0, 4.0].into_iter().enumerate() {
        data.push(Point2D::new(x as f32, y)).unwrap();
    }
    let viewport = Rectangle::new(Point::zero(), Size::new(WIDTH as u32, HEIGHT as u32));
    let colors = [Rgb565::RED, Rgb565::GREEN];
    let border = BorderStyle::new(LineStyle::solid(Rgb565::BLUE));

    for orientation in [BarOrientation::Vertical, BarOrientation::Horizontal] {
        let plain: BarChart<Rgb565> = BarChart::builder()
            .orientation(orientation)
            .bar_width(BarWidth::Auto)
            .spacing(2)
            .colors(&colors)
            .with_border(border)
            .background_color(Rgb565::WHITE)
            .build()
            .unwrap();
        let animated: AnimatedBarChart<Rgb565> = AnimatedBarChart::builder()
            .orientation(orientation)
            .bar_width(BarWidth::Auto)
            .spacing(2)
            .colors(&colors)
            .with_border(border)
            .background_color(Rgb565::WHITE)
            .build()
            .unwrap();

        let mut expected = Frame([Rgb565::BLACK; WIDTH * HEIGHT]);
        plain
            .draw(&data, plain.config(), viewport, &mut expected)
            .unwrap();
        assert!(expected.0.contains(&Rgb565::RED), "no bar drawn");

        let mut drawn = Frame([Rgb565::BLACK; WIDTH * HEIGHT]);
        animated
            .draw(&data, animated.config(), viewport, &mut drawn)
            .unwrap();
        assert!(drawn.0 == expected.0, "draw, {orientation:?}");

        for progress in [0u8, 50, 100] {
            let mut drawn = Frame([Rgb565::BLACK; WIDTH * HEIGHT]);
            animated
                .draw_animated(&data, animated.config(), viewport, &mut drawn, progress)
                .unwrap();
            assert!(
                drawn.0 == expected.0,
                "draw_animated {progress}, {orientation:?}"
            );
        }
    }
}
