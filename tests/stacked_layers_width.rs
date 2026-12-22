//! Regression tests for two stacked chart defects: a failed `add_layer` must
//! leave the stack as it was, and `StackedBarWidth::Auto` must make room for
//! the spacing between the bars.

#![cfg(feature = "stacked-charts")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        StackedData,
    },
    data::{point::Point2D, series::StaticDataSeries, DataSeries},
    error::ChartError,
};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;

fn series<const N: usize>(points: usize) -> StaticDataSeries<Point2D, N> {
    let mut series = StaticDataSeries::new();
    for x in 0..points {
        series.push(Point2D::new(x as f32, 10.0)).unwrap();
    }
    series
}

/// 33 bytes, one more than a layer label holds.
const LONG_LABEL: &str = "123456789012345678901234567890123";

#[test]
fn add_layer_with_too_long_label_changes_nothing() {
    let mut data = StackedData::<Point2D, 4>::new();
    data.add_layer(series(2), "first", Rgb565::RED).unwrap();

    let failed = data.add_layer(series(3), LONG_LABEL, Rgb565::GREEN);
    assert!(matches!(failed, Err(ChartError::MemoryFull)));
    assert_eq!(data.layer_count(), 1);
    assert!(data.layer(1).is_none());
    assert_eq!(data.label(0), Some("first"));
    assert_eq!(data.color(0), Some(Rgb565::RED));
    assert_eq!(data.label(1), None);
    assert_eq!(data.color(1), None);

    data.add_layer(series(2), "second", Rgb565::BLUE).unwrap();
    assert_eq!(data.layer_count(), 2);
    assert_eq!(data.label(1), Some("second"));
    assert_eq!(data.color(1), Some(Rgb565::BLUE));
}

#[test]
fn add_layer_accepts_a_32_byte_label() {
    let mut data = StackedData::<Point2D, 4>::new();
    let label = &LONG_LABEL[..32];
    data.add_layer(series(1), label, Rgb565::RED).unwrap();
    assert_eq!(data.label(0), Some(label));
}

#[test]
fn add_layer_to_a_full_stack_changes_nothing() {
    let mut data = StackedData::<Point2D, 4>::new();
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    for name in names {
        data.add_layer(series(1), name, Rgb565::RED).unwrap();
    }

    for label in ["extra", LONG_LABEL] {
        let failed = data.add_layer(series(2), label, Rgb565::GREEN);
        assert!(matches!(failed, Err(ChartError::MemoryFull)));
    }
    assert_eq!(data.layer_count(), names.len());
    for (index, name) in names.into_iter().enumerate() {
        assert_eq!(data.layer(index).map(|layer| layer.len()), Some(1));
        assert_eq!(data.label(index), Some(name));
        assert_eq!(data.color(index), Some(Rgb565::RED));
    }
    assert_eq!(data.label(names.len()), None);
    assert_eq!(data.color(names.len()), None);
}

/// Records the x extent of every solid fill.
struct BarRecorder {
    bars: Vec<(i32, u32)>,
}

impl OriginDimensions for BarRecorder {
    fn size(&self) -> Size {
        Size::new(100, 100)
    }
}

impl DrawTarget for BarRecorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        panic!("stacked bars are drawn with solid fills");
    }

    fn fill_solid(
        &mut self,
        area: &embedded_graphics::primitives::Rectangle,
        _color: Self::Color,
    ) -> Result<(), Self::Error> {
        if !area.is_zero_sized() {
            self.bars.push((area.top_left.x, area.size.width));
        }
        Ok(())
    }
}

/// Draws one layer of `points` bars into a 100x100 area without margins and
/// returns `(x, width)` of each bar.
fn draw_bars(points: usize, spacing: u32) -> Vec<(i32, u32)> {
    use embedded_charts::chart::AnimatedStackedBarChart;

    let mut data = StackedData::<Point2D, 256>::new();
    data.add_layer(series(points), "layer", Rgb565::RED)
        .unwrap();
    let mut chart = AnimatedStackedBarChart::<Rgb565>::new();
    chart.set_spacing(spacing);
    let config = ChartConfig {
        margins: Margins::all(0),
        ..ChartConfig::default()
    };
    let mut target = BarRecorder { bars: Vec::new() };
    let viewport = target.bounding_box();
    chart.draw(&data, &config, viewport, &mut target).unwrap();
    target.bars
}

#[test]
fn auto_width_leaves_room_for_the_spacing() {
    assert_eq!(draw_bars(4, 20), [(0, 10), (30, 10), (60, 10), (90, 10)]);
}

#[test]
fn auto_width_draws_every_bar_that_can_fit() {
    for points in 1..=20usize {
        for spacing in 0..=30u32 {
            let gaps = spacing * (points as u32 - 1);
            if points as u32 + gaps > 100 {
                continue;
            }
            let bars = draw_bars(points, spacing);
            let width = (100 - gaps) / points as u32;
            assert_eq!(bars.len(), points, "{points} bars, spacing {spacing}");
            assert!(bars.iter().all(|&(x, w)| w == width && x >= 0));
            let &(last_x, last_width) = bars.last().unwrap();
            assert!(last_x + last_width as i32 <= 100);
        }
    }
}

#[test]
fn auto_width_is_one_pixel_when_the_spacing_leaves_no_room() {
    assert_eq!(draw_bars(4, 40), [(0, 1), (41, 1), (82, 1)]);
    assert_eq!(draw_bars(4, u32::MAX), [(0, 1)]);
}

#[test]
fn auto_width_without_spacing_is_an_equal_share() {
    assert_eq!(draw_bars(4, 0), [(0, 25), (25, 25), (50, 25), (75, 25)]);
    // More points than pixels and no spacing: one column each, the last is left out.
    let one_column_each: Vec<(i32, u32)> = (0..100).map(|x| (x, 1)).collect();
    assert_eq!(draw_bars(101, 0), one_column_each);
}
