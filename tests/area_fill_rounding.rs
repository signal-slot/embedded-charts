//! The area fill of line and curve charts has the same edge wherever the
//! chart sits, above or below y = 0.
//!
//! No golden hashes: the reference is the same chart at y = 0.

#![cfg(feature = "line")]

use std::collections::{BTreeMap, BTreeSet};

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        CurveChart, LineChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
    math::interpolation::InterpolationType,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const LINE: Rgb565 = Rgb565::new(31, 63, 31);
const FILL: Rgb565 = Rgb565::new(0, 20, 31);

/// Viewport size; the default margins leave a plot area of 101 x 50.
const SIZE: Size = Size::new(121, 70);

/// Rising and falling segments whose edges fall between pixel rows.
const SORTED: [(f32, f32); 7] = [
    (0.0, 0.0),
    (1.0, 7.0),
    (2.0, 3.0),
    (3.0, 10.0),
    (4.0, 9.0),
    (5.0, 1.0),
    (6.0, 4.0),
];

/// x goes back and forth: the fill searches the segments for every column.
const UNSORTED: [(f32, f32); 6] = [
    (0.0, 2.0),
    (4.0, 9.0),
    (2.0, 0.0),
    (6.0, 10.0),
    (5.0, 1.0),
    (9.0, 6.0),
];

/// A target that reaches far into negative coordinates and records the final
/// picture and every pixel painted in the fill colour, also those the line
/// covers afterwards. Positions are relative to the viewport at `(0, top)`.
struct Recorder {
    top: i32,
    picture: BTreeMap<(i32, i32), u16>,
    fill: BTreeSet<(i32, i32)>,
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::new(-512, -512), Size::new(1024, 1024))
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            let at = (p.x, p.y - self.top);
            self.picture.insert(at, c.into_storage());
            if c == FILL {
                self.fill.insert(at);
            }
        }
        Ok(())
    }
}

fn render<T>(chart: &T, points: &[(f32, f32)], top: i32) -> Recorder
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let mut data = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    let mut target = Recorder {
        top,
        picture: BTreeMap::new(),
        fill: BTreeSet::new(),
    };
    chart
        .draw(
            &data,
            &ChartConfig::default(),
            Rectangle::new(Point::new(0, top), SIZE),
            &mut target,
        )
        .unwrap();
    target
}

/// Draw at every y offset from -200 to 200 and compare with y = 0.
fn assert_same_at_every_offset<T>(chart: &T, points: &[(f32, f32)])
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let reference = render(chart, points, 0);
    assert!(reference.fill.len() > 500, "the chart must be filled");

    let mut wrong = Vec::new();
    let mut example = None;
    for top in -200..=200 {
        let moved = render(chart, points, top);
        if moved.fill != reference.fill || moved.picture != reference.picture {
            wrong.push(top);
            example.get_or_insert_with(|| {
                moved
                    .fill
                    .symmetric_difference(&reference.fill)
                    .next()
                    .copied()
            });
        }
    }
    assert!(
        wrong.is_empty(),
        "picture differs from y = 0 at {} offsets ({:?}..={:?}); a differing fill pixel: {:?}",
        wrong.len(),
        wrong.first(),
        wrong.last(),
        example.flatten(),
    );
}

fn line(smooth: bool) -> LineChart<Rgb565> {
    LineChart::builder()
        .line_color(LINE)
        .fill_area(FILL)
        .smooth(smooth)
        .build()
        .unwrap()
}

fn curve() -> CurveChart<Rgb565> {
    CurveChart::builder()
        .interpolation_type(InterpolationType::CatmullRom)
        .subdivisions(8)
        .line_color(LINE)
        .fill_area(FILL)
        .build()
        .unwrap()
}

#[test]
fn filled_line() {
    assert_same_at_every_offset(&line(false), &SORTED);
}

#[test]
fn filled_line_with_unsorted_x() {
    assert_same_at_every_offset(&line(false), &UNSORTED);
}

#[test]
fn filled_smoothed_line() {
    assert_same_at_every_offset(&line(true), &SORTED);
}

#[test]
fn filled_smoothed_line_with_unsorted_x() {
    assert_same_at_every_offset(&line(true), &UNSORTED);
}

#[test]
fn filled_curve() {
    assert_same_at_every_offset(&curve(), &SORTED);
}

#[test]
fn filled_curve_with_unsorted_x() {
    assert_same_at_every_offset(&curve(), &UNSORTED);
}
