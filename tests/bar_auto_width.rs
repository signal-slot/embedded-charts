//! Bars of automatic width stay visible when there are too many for 5 pixels
//! each. 0.4.0 drew the last of them into the margin; with bars clipped to the
//! draw area, a minimum of 5 pixels cut them off or left them out.
#![cfg(feature = "bar")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        BarChart, BarOrientation,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*};
use BarOrientation::{Horizontal, Vertical};

/// The values 20, 21, 22 and so on.
fn values(count: usize) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for i in 0..count {
        data.push(Point2D::new(i as f32, 20.0 + i as f32)).unwrap();
    }
    data
}

/// Thickness of every bar of `chart` with default settings on a 64x64 display
/// (44 pixels of plot), read along the zero line.
fn bars<T>(chart: &T, orientation: BarOrientation, count: usize) -> Vec<usize>
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let mut display = MockDisplay::new();
    // A bar that reached past the display would panic here.
    let view = display.bounding_box();
    chart
        .draw(&values(count), &ChartConfig::default(), view, &mut display)
        .unwrap();
    // The default margins are 10 pixels: the zero line is the bottom row of
    // the plot for vertical bars and its left column for horizontal ones.
    let lit: Vec<bool> = (0..64)
        .map(|i| match orientation {
            Vertical => display.get_pixel(Point::new(i, 53)).is_some(),
            Horizontal => display.get_pixel(Point::new(10, i)).is_some(),
        })
        .collect();
    lit.split(|on| !on)
        .map(<[bool]>::len)
        .filter(|len| *len > 0)
        .collect()
}

/// Bar count and the thickness each bar must then have: the slot is
/// `(44 - 2 * (count - 1)) / count` pixels, rounded down.
const CASES: [(usize, usize); 4] = [(6, 5), (7, 4), (8, 3), (15, 1)];

#[test]
fn automatic_bars_that_cannot_be_5_pixels_wide_are_all_drawn() {
    for orientation in [Vertical, Horizontal] {
        let chart: BarChart<Rgb565> = BarChart::builder()
            .orientation(orientation)
            .build()
            .unwrap();
        for (count, width) in CASES {
            assert_eq!(
                bars(&chart, orientation, count),
                vec![width; count],
                "{orientation:?}, {count} values"
            );
        }
    }
}

#[cfg(feature = "animations")]
#[test]
fn animated_bar_chart_follows_the_same_rule() {
    use embedded_charts::chart::AnimatedBarChart;

    for orientation in [Vertical, Horizontal] {
        let chart: AnimatedBarChart<Rgb565> = AnimatedBarChart::builder()
            .orientation(orientation)
            .build()
            .unwrap();
        for (count, width) in CASES {
            assert_eq!(
                bars(&chart, orientation, count),
                vec![width; count],
                "{orientation:?}, {count} values"
            );
        }
    }
}
