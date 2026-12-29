//! NaN and infinite values get the same answer from the bar chart: a point
//! whose y is not finite leaves its place empty, and x is not looked at. Only
//! an empty series has too little data, and a failing draw paints nothing.
#![cfg(feature = "bar")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        BarChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::{ChartError, ChartResult},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const NOT_FINITE: [f32; 3] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

/// Records every rectangle filled; without a border the background and each
/// bar are exactly one.
#[derive(Default)]
struct Fills(Vec<(Rectangle, Rgb565)>);

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(100, 100)
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        panic!("a background and bars without a border are solid fills");
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.0.push((*area, color));
        Ok(())
    }
}

const VIEWPORT: Rectangle = Rectangle::new(Point::zero(), Size::new(100, 100));
const BACKGROUND: (Rectangle, Rgb565) = (VIEWPORT, Rgb565::WHITE);

/// Draws `points` on a white background and returns the result with the fills.
fn draw(
    points: &[(f32, f32)],
    colors: &[Rgb565],
    margin: u32,
) -> (ChartResult<()>, Vec<(Rectangle, Rgb565)>) {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    let chart: BarChart<Rgb565> = BarChart::builder().colors(colors).build().unwrap();
    let config = ChartConfig {
        margins: Margins::all(margin),
        background_color: Some(Rgb565::WHITE),
        ..ChartConfig::default()
    };
    let mut target = Fills::default();
    let result = chart.draw(&data, &config, VIEWPORT, &mut target);
    (result, target.0)
}

#[test]
fn x_is_not_looked_at() {
    let expected = draw(&[(0.0, 5.0)], &[Rgb565::RED], 4);
    assert_eq!(expected.1.len(), 2, "background and one bar");
    for x in NOT_FINITE {
        assert_eq!(draw(&[(x, 5.0)], &[Rgb565::RED], 4), expected, "x = {x}");
    }
}

#[test]
fn a_series_without_a_finite_value_draws_only_the_background() {
    for bad in NOT_FINITE {
        for points in [vec![(0.0, bad)], vec![(0.0, bad), (1.0, bad)]] {
            let (result, fills) = draw(&points, &[Rgb565::RED], 4);
            assert_eq!(result, Ok(()), "{points:?}");
            assert_eq!(fills, [BACKGROUND], "{points:?}");
        }
    }
}

#[test]
fn nan_and_infinite_values_draw_the_same_picture() {
    let picture = |bad| {
        draw(
            &[(0.0, bad), (1.0, 3.0), (2.0, -1.0)],
            &[Rgb565::RED, Rgb565::BLUE],
            4,
        )
    };
    let nan = picture(f32::NAN);
    assert_eq!(nan.0, Ok(()));
    assert_eq!(nan.1.len(), 3, "background and two bars");
    assert_eq!(picture(f32::INFINITY), nan);
    assert_eq!(picture(f32::NEG_INFINITY), nan);
}

#[test]
fn an_empty_series_is_insufficient_data_and_paints_nothing() {
    let (result, fills) = draw(&[], &[Rgb565::RED], 4);
    assert_eq!(result, Err(ChartError::InsufficientData));
    assert_eq!(fills, []);
}

#[test]
fn an_empty_color_list_fails_before_anything_is_painted() {
    for points in [vec![(0.0, 5.0)], vec![(0.0, f32::NAN), (f32::NAN, 5.0)]] {
        let (result, fills) = draw(&points, &[], 4);
        assert_eq!(result, Err(ChartError::InvalidConfiguration), "{points:?}");
        assert_eq!(fills, [], "{points:?}");
    }
}

#[test]
fn an_empty_color_list_does_not_matter_when_there_is_no_bar() {
    // No finite value, then margins that leave no draw area.
    for (value, margin) in [(f32::NAN, 4), (f32::INFINITY, 4), (5.0, 50)] {
        let (result, fills) = draw(&[(0.0, value)], &[], margin);
        assert_eq!(result, Ok(()), "value {value}, margin {margin}");
        assert_eq!(fills, [BACKGROUND], "value {value}, margin {margin}");
    }
}
