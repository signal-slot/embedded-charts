//! Bar chart behaviour that a mutation run of `src/chart/bar.rs` found few
//! tests for. The expected rectangles are worked out from the documented rules.

#![cfg(feature = "bar")]

use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle, Pixel};

const ORIENTATIONS: [BarOrientation; 2] = [BarOrientation::Vertical, BarOrientation::Horizontal];

/// Records the filled rectangles without drawing them, so that they may lie
/// anywhere in the `i32` range.
#[derive(Default)]
struct Fills(Vec<(Rectangle, Rgb565)>);

impl Dimensions for Fills {
    fn bounding_box(&self) -> Rectangle {
        // The chart clips to this area, and the bars may lie anywhere.
        Rectangle::new(Point::zero(), Size::new_equal(i32::MAX as u32))
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        panic!("everything here is drawn with fill_solid");
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.0.push((*area, color));
        Ok(())
    }
}

fn series(values: &[f32]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for (x, &y) in values.iter().enumerate() {
        data.push(Point2D::new(x as f32, y)).unwrap();
    }
    data
}

/// No margins, and `background` if given.
fn config(background: Option<Rgb565>) -> ChartConfig<Rgb565> {
    ChartConfig {
        margins: Margins::all(0),
        background_color: background,
        ..ChartConfig::default()
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// 60 pixels of the viewport lie below `i32::MAX`; the bars and the
/// background end there.
#[test]
fn a_viewport_past_the_end_of_i32_is_cut_off_there() {
    const LEFT: i32 = i32::MAX - 60;
    let background = Rgb565::new(3, 5, 7);
    for o in ORIENTATIONS {
        let chart: BarChart<Rgb565> = BarChart::builder()
            .orientation(o)
            .bar_width(BarWidth::Fixed(20))
            .spacing(5)
            .colors(&[Rgb565::RED])
            .build()
            .unwrap();
        // Across the bars, 100 pixels of which 60 are left; along them, too.
        let mut fills = Fills::default();
        let viewport = rect(LEFT, LEFT, 100, 100);
        chart
            .draw(
                &series(&[2.0, 1.0, 2.0]),
                &config(Some(background)),
                viewport,
                &mut fills,
            )
            .unwrap();
        let areas: Vec<Rectangle> = fills.0.iter().map(|f| f.0).collect();
        // 20 wide every 25 pixels; the value 2 is 60 long, 1 is 30 long.
        let bars = match o {
            BarOrientation::Vertical => [
                rect(LEFT, LEFT, 20, 60),
                rect(LEFT + 25, LEFT + 30, 20, 30),
                rect(LEFT + 50, LEFT, 10, 60),
            ],
            BarOrientation::Horizontal => [
                rect(LEFT, LEFT, 60, 20),
                rect(LEFT, LEFT + 25, 30, 20),
                rect(LEFT, LEFT + 50, 60, 10),
            ],
        };
        assert_eq!(areas[0], rect(LEFT, LEFT, 60, 60), "{o:?}: background");
        assert_eq!(areas[1..], bars, "{o:?}");
    }
}

/// "The chart cycles through these colors, one bar after the other"; a skipped
/// value keeps its place.
#[test]
fn bars_cycle_through_the_colors() {
    let colors = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE];
    let chart: BarChart<Rgb565> = BarChart::builder()
        .bar_width(BarWidth::Fixed(3))
        .colors(&colors)
        .build()
        .unwrap();
    let mut fills = Fills::default();
    chart
        .draw(
            &series(&[1.0, 1.0, 1.0, 1.0, f32::NAN, 1.0, 1.0, 1.0]),
            &config(None),
            rect(0, 0, 100, 10),
            &mut fills,
        )
        .unwrap();
    let drawn: Vec<Rgb565> = fills.0.iter().map(|f| f.1).collect();
    assert_eq!(drawn, [0, 1, 2, 0, 2, 0, 1].map(|i| colors[i]));
}
