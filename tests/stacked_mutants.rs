//! Gaps that mutation testing of `src/chart/stacked.rs` found: the limits of
//! the line chart's frame rate, and the largest viewport that gets a
//! background.
//!
//! No value depends on the maths backend.

#![cfg(feature = "stacked-charts")]

use embedded_charts::chart::traits::{Chart, ChartConfig, Margins};
use embedded_charts::chart::{
    AnimatedStackedBarChart as Bars, AnimatedStackedLineChart as Lines, StackedData,
};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Keeps the solid fills without walking their pixels. It covers every viewport
/// used here, because a fill may be cut to the target.
#[derive(Default)]
struct Fills(Vec<(Rectangle, Rgb565)>);

impl Dimensions for Fills {
    fn bounding_box(&self) -> Rectangle {
        rect(-(1 << 20), -(1 << 20), 1 << 21, 1 << 21)
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        _: I,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.0.push((*area, color));
        Ok(())
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// The first fill of a chart with a blue background.
fn first_fill<C>(chart: C, viewport: Rectangle) -> Option<(Rectangle, Rgb565)>
where
    C: Chart<Rgb565, Data = StackedData<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let mut series = StaticDataSeries::new();
    series.push(Point2D::new(0.0, 1.0)).unwrap();
    let mut data = StackedData::new();
    data.add_layer(series, "layer", Rgb565::RED).unwrap();
    let config = ChartConfig {
        margins: Margins::all(0),
        background_color: Some(Rgb565::BLUE),
        ..ChartConfig::default()
    };
    let mut target = Fills::default();
    chart.draw(&data, &config, viewport, &mut target).unwrap();
    target.0.first().copied()
}

#[test]
fn the_line_chart_keeps_its_frame_rate_between_1_and_120() {
    for (fps, kept) in [
        (0, 1),
        (1, 1),
        (2, 2),
        (120, 120),
        (121, 120),
        (u32::MAX, 120),
    ] {
        let mut set = Lines::<Rgb565>::new();
        set.set_frame_rate(fps);
        assert_eq!(set.frame_rate(), kept, "set_frame_rate({fps})");

        let built = Lines::<Rgb565>::builder().frame_rate(fps).build().unwrap();
        assert_eq!(built.frame_rate(), kept, "builder frame_rate({fps})");
    }
}

/// The other side of `background_is_not_filled_beyond_2_pow_20` in
/// `tests/stacked_gaps.rs`: a viewport that ends on the limit is still filled.
#[test]
fn the_background_is_filled_up_to_2_pow_20() {
    const LIMIT: i32 = 1 << 20;
    const L: u32 = 1 << 20;
    for viewport in [
        rect(0, 0, L, 10),
        rect(0, 0, 10, L),
        rect(-LIMIT, 0, 10, 10),
        rect(0, -LIMIT, 10, 10),
    ] {
        let background = Some((viewport, Rgb565::BLUE));
        assert_eq!(first_fill(Bars::new(), viewport), background, "bars");
        assert_eq!(first_fill(Lines::new(), viewport), background, "lines");
    }
}
