//! Values that are not finite give the same answer wherever they are: `draw`
//! succeeds, the background is painted and no bar is drawn for them. Bars
//! ignore x, so x never matters.
#![cfg(feature = "bar")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        BarChart, BarOrientation,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::ChartError,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const ORIENTATIONS: [BarOrientation; 2] = [BarOrientation::Vertical, BarOrientation::Horizontal];
const BAD: [f32; 3] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
const BACKGROUND: Rgb565 = Rgb565::WHITE;

/// Records every fill; bars without a border and the background are one each.
#[derive(Default)]
struct Fills(Vec<(Rectangle, Rgb565)>);

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(100, 80)
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        panic!("only fills are expected");
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        let color = colors.into_iter().next().unwrap_or(Rgb565::BLACK);
        self.fill_solid(area, color)
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.0.push((*area, color));
        Ok(())
    }
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(100, 80))
}

fn series(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

fn config() -> ChartConfig<Rgb565> {
    ChartConfig {
        margins: Margins::all(4),
        background_color: Some(BACKGROUND),
        ..ChartConfig::default()
    }
}

fn chart(o: BarOrientation) -> BarChart<Rgb565> {
    BarChart::builder().orientation(o).build().unwrap()
}

/// The bars drawn, after checking that the background was painted first.
fn bars(o: BarOrientation, points: &[(f32, f32)]) -> Vec<(Rectangle, Rgb565)> {
    let mut fills = Fills::default();
    let result = chart(o).draw(&series(points), &config(), viewport(), &mut fills);
    assert_eq!(result, Ok(()), "{o:?} {points:?}");
    assert_eq!(fills.0[0], (viewport(), BACKGROUND), "{o:?} {points:?}");
    fills.0.split_off(1)
}

#[test]
fn a_nan_x_does_not_hide_the_only_bar() {
    for o in ORIENTATIONS {
        let expected = bars(o, &[(1.0, 5.0)]);
        assert_eq!(expected.len(), 1);
        for x in BAD {
            assert_eq!(bars(o, &[(x, 5.0)]), expected, "{o:?} x = {x}");
        }
    }
}

#[test]
fn a_series_without_a_finite_value_draws_the_background_only() {
    for o in ORIENTATIONS {
        for y in BAD {
            assert_eq!(bars(o, &[(0.0, y)]), [], "{o:?} y = {y}");
            assert_eq!(bars(o, &[(y, y)]), [], "{o:?} x = y = {y}");
        }
        let all: Vec<(f32, f32)> = BAD.iter().map(|&y| (f32::NAN, y)).collect();
        assert_eq!(bars(o, &all), [], "{o:?}");
    }
}

#[test]
fn valid_bars_keep_their_place_and_height_next_to_invalid_ones() {
    for o in ORIENTATIONS {
        // The middle value does not set the range, so losing it moves nothing.
        let valid = bars(o, &[(0.0, 10.0), (1.0, 4.0), (2.0, -5.0)]);
        assert_eq!(valid.len(), 3);
        for bad in BAD {
            // The second bar is replaced, not removed: its place stays empty.
            let mixed = bars(o, &[(f32::NAN, 10.0), (bad, bad), (bad, -5.0)]);
            assert_eq!(mixed, [valid[0], valid[2]], "{o:?} {bad}");
        }
    }
}

#[test]
fn an_empty_series_is_still_an_error_and_paints_nothing() {
    for o in ORIENTATIONS {
        let mut fills = Fills::default();
        let result = chart(o).draw(&series(&[]), &config(), viewport(), &mut fills);
        assert_eq!(result, Err(ChartError::InsufficientData));
        assert!(fills.0.is_empty());
    }
}

#[test]
fn an_empty_color_list_fails_before_anything_is_painted() {
    for o in ORIENTATIONS {
        let chart: BarChart<Rgb565> = BarChart::builder()
            .orientation(o)
            .colors(&[])
            .build()
            .unwrap();
        let mut fills = Fills::default();
        let result = chart.draw(&series(&[(0.0, 1.0)]), &config(), viewport(), &mut fills);
        assert_eq!(result, Err(ChartError::InvalidConfiguration));
        assert!(fills.0.is_empty(), "{o:?} {:?}", fills.0);

        // With no bar to draw no colour is needed.
        let result = chart.draw(
            &series(&[(0.0, f32::NAN)]),
            &config(),
            viewport(),
            &mut fills,
        );
        assert_eq!(result, Ok(()));
        assert_eq!(fills.0, [(viewport(), BACKGROUND)]);
    }
}

#[cfg(feature = "animations")]
#[test]
fn the_animated_chart_answers_the_same() {
    use embedded_charts::chart::{traits::AnimatedChart, AnimatedBarChart};

    for o in ORIENTATIONS {
        let mut animated: AnimatedBarChart<Rgb565> = AnimatedBarChart::new();
        animated.set_orientation(o);
        let mut cases = vec![vec![(f32::NAN, 5.0)]];
        for bad in BAD {
            cases.push(vec![(0.0, bad)]);
            cases.push(vec![(0.0, 10.0), (bad, bad)]);
        }
        for points in cases {
            let expected = bars(o, &points);
            let data = series(&points);
            for progress in [None, Some(50)] {
                let mut fills = Fills::default();
                let result = match progress {
                    None => animated.draw(&data, &config(), viewport(), &mut fills),
                    Some(p) => animated.draw_animated(&data, &config(), viewport(), &mut fills, p),
                };
                assert_eq!(result, Ok(()), "{o:?} {points:?}");
                assert_eq!(fills.0[0], (viewport(), BACKGROUND));
                assert_eq!(fills.0[1..], expected, "{o:?} {points:?}");
            }
        }
    }
}
