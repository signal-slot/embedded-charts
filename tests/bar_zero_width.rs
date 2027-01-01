//! `BarWidth::Percentage` of 0.0 or NaN draws no bar, border included. The
//! background is still painted, and the smallest share above zero still gives
//! bars 1 pixel wide.
//!
//! Every expected picture is built from rectangles given by hand, so the checks
//! hold for every maths backend.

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
/// Size of the plot, which is square: two slots of 20 pixels, no spacing.
const PLOT: u32 = 40;
const BACKGROUND: Rgb565 = Rgb565::WHITE;
const FILL: Rgb565 = Rgb565::BLUE;
const EDGE: Rgb565 = Rgb565::RED;

/// No border, and borders of 1 and 2 pixels.
const BORDERS: [Option<u32>; 3] = [None, Some(1), Some(2)];

fn display() -> MockDisplay<Rgb565> {
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);
    display
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new_equal(PLOT + 2 * MARGIN))
}

fn drawn(o: BarOrientation, share: f32, border: Option<u32>) -> MockDisplay<Rgb565> {
    let mut builder = BarChart::builder()
        .orientation(o)
        .bar_width(BarWidth::Percentage(share))
        .spacing(0)
        .colors(&[FILL]);
    if let Some(width) = border {
        builder = builder.with_border(BorderStyle::new(LineStyle::solid(EDGE).width(width)));
    }
    let chart = builder.build().unwrap();
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    data.push(Point2D::new(0.0, 10.0)).unwrap();
    data.push(Point2D::new(1.0, 10.0)).unwrap();
    let config: ChartConfig<Rgb565> = ChartConfig {
        margins: Margins::all(MARGIN),
        background_color: Some(BACKGROUND),
        ..ChartConfig::default()
    };
    let mut display = display();
    chart
        .draw(&data, &config, viewport(), &mut display)
        .unwrap();
    display
}

fn background() -> MockDisplay<Rgb565> {
    let mut display = display();
    viewport()
        .into_styled(PrimitiveStyle::with_fill(BACKGROUND))
        .draw(&mut display)
        .unwrap();
    display
}

fn draws_only_the_background(o: BarOrientation, share: f32) {
    for border in BORDERS {
        drawn(o, share, border).assert_eq(&background());
    }
}

/// A share with no whole pixel of a slot: bars 1 pixel wide, 9 pixels into
/// their slots, as long as the plot.
fn draws_one_pixel_bars(o: BarOrientation, share: f32) {
    for border in BORDERS {
        let mut expected = background();
        for slot in [0, 20] {
            let pos = (MARGIN + slot + 9) as i32;
            let bar = match o {
                Vertical => Rectangle::new(Point::new(pos, MARGIN as i32), Size::new(1, PLOT)),
                Horizontal => Rectangle::new(Point::new(MARGIN as i32, pos), Size::new(PLOT, 1)),
            };
            bar.into_styled(PrimitiveStyle::with_fill(FILL))
                .draw(&mut expected)
                .unwrap();
            if let Some(width) = border {
                bar.into_styled(PrimitiveStyle::with_stroke(EDGE, width))
                    .draw(&mut expected)
                    .unwrap();
            }
        }
        drawn(o, share, border).assert_eq(&expected);
    }
}

macro_rules! both_orientations {
    ($orientation:ident, $name:ident) => {
        mod $name {
            use super::*;

            #[test]
            fn zero_draws_no_bar() {
                draws_only_the_background($orientation, 0.0);
            }

            #[test]
            fn nan_draws_no_bar() {
                draws_only_the_background($orientation, f32::NAN);
            }

            /// Values are clamped to `0.0..=1.0`, so this is 0.0 too.
            #[test]
            fn negative_draws_no_bar() {
                draws_only_the_background($orientation, -0.5);
            }

            #[test]
            fn small_share_draws_one_pixel_bars() {
                draws_one_pixel_bars($orientation, 0.001);
            }
        }
    };
}

both_orientations!(Vertical, vertical);
both_orientations!(Horizontal, horizontal);
