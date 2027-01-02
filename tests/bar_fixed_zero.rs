//! `BarWidth::Fixed(0)` draws no bar, border included. The background is still
//! painted.
//!
//! The expected picture is the background alone, so the checks hold for every
//! maths backend.

#![cfg(feature = "bar")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        BarChart, BarOrientation, BarWidth,
    },
    data::{point::Point2D, series::StaticDataSeries},
    style::{BorderStyle, LineStyle},
};
use embedded_graphics::{
    mock_display::MockDisplay,
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use BarOrientation::{Horizontal, Vertical};

const MARGIN: u32 = 5;
/// Size of the plot, which is square.
const PLOT: u32 = 40;
const BACKGROUND: Rgb565 = Rgb565::WHITE;
const FILL: Rgb565 = Rgb565::BLUE;
const EDGE: Rgb565 = Rgb565::RED;

/// No border, and borders of 1 and 3 pixels.
const BORDERS: [Option<u32>; 3] = [None, Some(1), Some(3)];
/// Without spacing all slots start at the same place, with it they do not.
const SPACINGS: [u32; 2] = [0, 4];

fn display() -> MockDisplay<Rgb565> {
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);
    display
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new_equal(PLOT + 2 * MARGIN))
}

fn draws_only_the_background(o: BarOrientation, values: &[f32]) {
    let mut expected = display();
    viewport()
        .into_styled(PrimitiveStyle::with_fill(BACKGROUND))
        .draw(&mut expected)
        .unwrap();

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (x, &y) in values.iter().enumerate() {
        data.push(Point2D::new(x as f32, y)).unwrap();
    }
    let config: ChartConfig<Rgb565> = ChartConfig {
        margins: Margins::all(MARGIN),
        background_color: Some(BACKGROUND),
        ..ChartConfig::default()
    };

    for border in BORDERS {
        for spacing in SPACINGS {
            let mut builder = BarChart::builder()
                .orientation(o)
                .bar_width(BarWidth::Fixed(0))
                .spacing(spacing)
                .colors(&[FILL]);
            if let Some(width) = border {
                builder =
                    builder.with_border(BorderStyle::new(LineStyle::solid(EDGE).width(width)));
            }
            let mut display = display();
            builder
                .build()
                .unwrap()
                .draw(&data, &config, viewport(), &mut display)
                .unwrap();
            display.assert_eq(&expected);
        }
    }
}

macro_rules! both_orientations {
    ($orientation:ident, $name:ident) => {
        mod $name {
            use super::*;

            #[test]
            fn positive_values_draw_no_bar() {
                draws_only_the_background($orientation, &[10.0, 5.0, 0.0]);
            }

            #[test]
            fn negative_values_draw_no_bar() {
                draws_only_the_background($orientation, &[-10.0, -5.0, -1.0]);
            }

            #[test]
            fn mixed_values_draw_no_bar() {
                draws_only_the_background($orientation, &[10.0, -5.0, 3.0]);
            }
        }
    };
}

both_orientations!(Vertical, vertical);
both_orientations!(Horizontal, horizontal);
