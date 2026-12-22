//! Heatmap behaviour that no other test checks: an empty ramp, blended colour
//! values, getters, cell sizes that do not fit and very large coordinates.
//!
//! The heatmap uses only `f32` and integer arithmetic of its own, so the
//! results are the same for every math backend.
#![cfg(feature = "heatmap")]

use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
use embedded_charts::error::ChartError;
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb888},
    prelude::*,
    primitives::Rectangle,
    Pixel,
};

fn ramp() -> ColorRamp<BinaryColor, 4> {
    ColorRamp::from_colors(&[BinaryColor::Off, BinaryColor::On]).unwrap()
}

#[test]
fn empty_ramp_is_rejected() {
    let result = HeatmapChart::<BinaryColor, 4>::builder()
        .ramp(ColorRamp::new())
        .build();
    assert_eq!(result.unwrap_err(), ChartError::InvalidConfiguration);
}

#[test]
fn blended_colour_is_weighted_by_the_position_between_two_stops() {
    let two =
        ColorRamp::<Rgb888, 2>::from_colors(&[Rgb888::new(200, 100, 50), Rgb888::new(40, 60, 250)])
            .unwrap();
    assert_eq!(two.color_at_blended(0.25), Some(Rgb888::new(160, 90, 100)));

    let three = ColorRamp::<Rgb888, 3>::from_colors(&[
        Rgb888::BLACK,
        Rgb888::new(200, 0, 0),
        Rgb888::new(0, 200, 0),
    ])
    .unwrap();
    assert_eq!(three.color_at_blended(0.75), Some(Rgb888::new(100, 100, 0)));
}

#[test]
fn data_reports_columns_then_rows() {
    let data = HeatmapData::<3, 2>::new();
    assert_eq!((data.cols(), data.rows()), (3, 2));
}

#[test]
fn getters_return_what_the_builder_was_given() {
    let automatic = HeatmapChart::builder().ramp(ramp()).build().unwrap();
    assert_eq!(automatic.ramp(), &ramp());
    assert_eq!(automatic.value_range(), None);

    let chart = HeatmapChart::builder()
        .ramp(ramp())
        .value_range(-2.0, 8.0)
        .cell_gap(3)
        .build()
        .unwrap();
    assert_eq!(chart.value_range(), Some((-2.0, 8.0)));
    assert_eq!(chart.style().cell_gap, 3);
}

#[test]
fn cell_size_is_none_if_either_side_has_no_pixel() {
    let chart = HeatmapChart::builder().ramp(ramp()).build().unwrap();
    let area = |w, h| Rectangle::new(Point::zero(), Size::new(w, h));
    assert_eq!(chart.cell_size::<4, 1>(area(3, 10)), None);
    assert_eq!(chart.cell_size::<1, 4>(area(10, 3)), None);
}

/// Records the filled rectangles without storing any pixel.
#[derive(Default)]
struct Fills(Vec<Rectangle>);

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(u32::MAX, u32::MAX)
    }
}

impl DrawTarget for Fills {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        assert!(pixels.into_iter().next().is_none(), "drawn pixel by pixel");
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _: BinaryColor) -> Result<(), Self::Error> {
        self.0.push(*area);
        Ok(())
    }
}

fn fills<const COLS: usize, const ROWS: usize>(
    background: Option<BinaryColor>,
    viewport: Rectangle,
) -> Vec<Rectangle> {
    let mut builder = HeatmapChart::builder().ramp(ramp());
    if let Some(color) = background {
        builder = builder.background(color);
    }
    let chart = builder.build().unwrap();
    let mut target = Fills::default();
    chart
        .draw(&HeatmapData::<COLS, ROWS>::new(), viewport, &mut target)
        .unwrap();
    target.0
}

#[test]
fn large_coordinates_that_fit_i32_are_filled() {
    for viewport in [
        Rectangle::new(Point::new(100_000, 0), Size::new(100_000, 1)),
        Rectangle::new(Point::new(0, 100_000), Size::new(1, 100_000)),
    ] {
        // Empty grid: the background only.
        assert_eq!(fills::<0, 0>(Some(BinaryColor::On), viewport), [viewport]);
        // One cell: the background, then the cell over all of it.
        assert_eq!(
            fills::<1, 1>(Some(BinaryColor::On), viewport),
            [viewport, viewport]
        );
    }
}

#[test]
fn cell_with_a_side_of_u32_max_is_not_filled() {
    // These viewports end exactly at i32::MAX, so a background would still be
    // filled. There is none here: the fill in question is the cell, whose side
    // of u32::MAX is too long to draw.
    for viewport in [
        Rectangle::new(Point::new(i32::MIN, 0), Size::new(u32::MAX, 1)),
        Rectangle::new(Point::new(0, i32::MIN), Size::new(1, u32::MAX)),
    ] {
        assert_eq!(fills::<1, 1>(None, viewport), []);
    }
}
