//! Tests for behaviour of the bar charts that no other test notices: builder
//! methods of the animated chart that must keep the options set before them,
//! the empty draw area of a viewport at the `i32` limit, and bars that must
//! lie inside the margins.

#![cfg(all(feature = "bar", feature = "animations"))]

use embedded_charts::{chart::AnimatedBarChart, prelude::*};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Records the rectangles passed to `fill_solid` without rasterising them, so
/// that a wrong, huge rectangle fails a test at once instead of hanging it.
#[derive(Default)]
struct Fills(Vec<Rectangle>);

impl Dimensions for Fills {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::zero(), Size::new(320, 240))
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        self.0.push(*area);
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

#[test]
fn animated_frame_rate_keeps_earlier_options() {
    let chart: AnimatedBarChart<Rgb565> = AnimatedBarChart::builder()
        .orientation(BarOrientation::Horizontal)
        .spacing(7)
        .frame_rate(30)
        .build()
        .unwrap();

    assert_eq!(chart.orientation(), BarOrientation::Horizontal);
    assert_eq!(chart.style().spacing, 7);
}

#[test]
fn animated_stacked_sets_the_flag_and_keeps_earlier_options() {
    let chart: AnimatedBarChart<Rgb565> = AnimatedBarChart::builder()
        .orientation(BarOrientation::Horizontal)
        .stacked(true)
        .build()
        .unwrap();

    assert!(chart.style().stacked);
    assert_eq!(chart.orientation(), BarOrientation::Horizontal);
}

#[test]
fn animated_with_title_sets_the_title_and_keeps_earlier_options() {
    let chart: AnimatedBarChart<Rgb565> = AnimatedBarChart::builder()
        .orientation(BarOrientation::Horizontal)
        .with_title("Load")
        .build()
        .unwrap();

    assert_eq!(chart.config().title.as_deref(), Some("Load"));
    assert_eq!(chart.orientation(), BarOrientation::Horizontal);
}

#[test]
fn empty_area_at_the_i32_limit_draws_nothing() {
    // With no colours, drawing any bar is an error, even a zero-sized one.
    let chart: BarChart<Rgb565> = BarChart::builder().colors(&[]).build().unwrap();
    let data = series(&[1.0, 2.0]);

    // Only one side of the draw area is empty in each case.
    for corner in [Point::new(i32::MAX, 0), Point::new(0, i32::MAX)] {
        let mut fills = Fills::default();
        let result = chart.draw(
            &data,
            &ChartConfig::default(),
            Rectangle::new(corner, Size::new(100, 100)),
            &mut fills,
        );

        assert!(result.is_ok(), "{corner:?}: {result:?}");
        assert_eq!(fills.0, [], "{corner:?}");
    }
}

#[test]
fn every_bar_lies_inside_the_margins() {
    let data = series(&[3.0, -2.0, 1.0]);
    let config: ChartConfig<Rgb565> = ChartConfig::default();
    let viewport = Rectangle::new(Point::new(20, 30), Size::new(100, 80));
    let area = config.margins.apply_to(viewport);

    for orientation in [BarOrientation::Vertical, BarOrientation::Horizontal] {
        let chart: BarChart<Rgb565> = BarChart::builder()
            .orientation(orientation)
            .build()
            .unwrap();
        let mut fills = Fills::default();
        chart.draw(&data, &config, viewport, &mut fills).unwrap();

        assert_eq!(fills.0.len(), 3, "{orientation:?}: {:?}", fills.0);
        for bar in &fills.0 {
            assert!(
                bar.size.width > 0 && bar.size.height > 0,
                "{orientation:?}: empty bar {bar:?}"
            );
            // The intersection is the bar itself only if the area holds all of it.
            assert_eq!(
                bar.intersection(&area),
                *bar,
                "{orientation:?}: {bar:?} leaves {area:?}"
            );
        }
    }
}
