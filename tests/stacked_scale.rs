//! The vertical scale of the stacked charts: the largest running total over all
//! layers and points, also with negative layers and non-finite values.
//!
//! The plot is 100x50 pixels with no margins, so row 49 is the baseline and a
//! value equal to the scale reaches row 0 (lines) or is 49 rows high (bars).
//! `[[a, b], [c, d]]` means two layers with two points each.

#![cfg(feature = "stacked-charts")]

use embedded_charts::chart::{
    traits::{Chart, ChartConfig, Margins},
    AnimatedStackedBarChart, AnimatedStackedLineChart, StackedData,
};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::collections::BTreeMap;

const COLORS: [Rgb565; 3] = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE];
const WIDTH: i32 = 100;
const HEIGHT: i32 = 50;

/// Keeps every pixel, also those outside the viewport.
#[derive(Default)]
struct PixelMap(BTreeMap<(i32, i32), Rgb565>);

impl OriginDimensions for PixelMap {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for PixelMap {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            self.0.insert((p.x, p.y), c);
        }
        Ok(())
    }
}

fn draw<C>(chart: C, layers: &[&[f32]]) -> BTreeMap<(i32, i32), Rgb565>
where
    C: Chart<Rgb565, Data = StackedData<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let mut data = StackedData::new();
    for (i, values) in layers.iter().enumerate() {
        let mut series = StaticDataSeries::<Point2D, 256>::new();
        for (x, &y) in values.iter().enumerate() {
            series.push(Point2D::new(x as f32, y)).unwrap();
        }
        data.add_layer(series, "layer", COLORS[i]).unwrap();
    }
    let config = ChartConfig::<Rgb565> {
        margins: Margins {
            top: 0,
            right: 0,
            bottom: 0,
            left: 0,
        },
        background_color: None,
        ..ChartConfig::default()
    };
    let viewport = Rectangle::new(Point::zero(), Size::new(WIDTH as u32, HEIGHT as u32));
    let mut target = PixelMap::default();
    chart.draw(&data, &config, viewport, &mut target).unwrap();
    target.0
}

/// Height of each layer's segment in each of the two bars. With the default
/// spacing of 5 the bars cover columns 0..47 and 52..99.
fn bar_heights(layers: &[&[f32]]) -> Vec<[usize; 2]> {
    let pixels = draw(AnimatedStackedBarChart::new(), layers);
    COLORS[..layers.len()]
        .iter()
        .map(|color| {
            [10, 80].map(|x| {
                (0..HEIGHT)
                    .filter(|&y| pixels.get(&(x, y)) == Some(color))
                    .count()
            })
        })
        .collect()
}

/// Topmost painted row in the first and in the last column of the line chart.
fn line_tops(layers: &[&[f32]]) -> [i32; 2] {
    let mut chart = AnimatedStackedLineChart::new();
    chart.set_line_width(1);
    let pixels = draw(chart, layers);
    assert!(pixels
        .keys()
        .all(|&(x, y)| (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y)));
    [0, WIDTH - 1].map(|x| {
        (0..HEIGHT)
            .find(|&y| pixels.contains_key(&(x, y)))
            .expect("column is empty")
    })
}

// A negative upper layer: the running total reaches 10 although the total
// after the top layer is only 5.
const NEGATIVE_LAYER: [&[f32]; 2] = [&[10.0, 5.0], &[-5.0, 0.0]];

#[test]
fn bars_scale_to_the_largest_running_total() {
    let heights = bar_heights(&NEGATIVE_LAYER);
    assert_eq!(heights[0], [49, 24]);
    assert_eq!(heights[1], [0, 0]);
}

#[test]
fn lines_scale_to_the_largest_running_total() {
    assert_eq!(line_tops(&NEGATIVE_LAYER), [0, 25]);
}

// Every total after the top layer is negative.
const NEGATIVE_TOTALS: [&[f32]; 2] = [&[5.0, 2.0], &[-10.0, -10.0]];

#[test]
fn bars_with_negative_totals_stay_in_proportion() {
    assert_eq!(bar_heights(&NEGATIVE_TOTALS)[0], [49, 19]);
    assert_eq!(bar_heights(&[&[5.0, 5.0], &[-10.0, -10.0]])[0], [49, 49]);
}

#[test]
fn lines_with_negative_totals_stay_in_proportion() {
    assert_eq!(line_tops(&NEGATIVE_TOTALS), [0, 30]);
    assert_eq!(line_tops(&[&[5.0, 5.0], &[-10.0, -10.0]]), [0, 0]);
}

#[test]
fn bars_without_a_positive_total_are_empty() {
    for layers in [[&[0.0, 0.0], &[0.0, 0.0]], [&[-1.0, 0.0], &[-2.0, -3.0]]] {
        let layers: [&[f32]; 2] = [layers[0], layers[1]];
        assert_eq!(bar_heights(&layers), [[0, 0], [0, 0]]);
        assert_eq!(line_tops(&layers), [49, 49]);
    }
}

#[test]
fn bars_keep_the_finite_values_beside_an_infinite_one() {
    for bad in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        assert_eq!(bar_heights(&[&[10.0, bad]]), [[49, 0]], "{bad}");
    }
}

#[test]
fn lines_keep_the_finite_values_beside_an_infinite_one() {
    for bad in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        assert_eq!(line_tops(&[&[10.0, bad]]), [0, 49], "{bad}");
    }
}

// The layers above a non-finite value stand on the finite ones below it.
const NON_FINITE_BELOW: [&[f32]; 3] = [&[10.0, 10.0], &[10.0, f32::NAN], &[20.0, 20.0]];

#[test]
fn bars_add_nothing_for_a_non_finite_value() {
    // 49 rows are a total of 40.
    assert_eq!(
        bar_heights(&NON_FINITE_BELOW),
        [[12, 12], [12, 0], [25, 24]]
    );
}

#[test]
fn lines_add_nothing_for_a_non_finite_value() {
    assert_eq!(line_tops(&NON_FINITE_BELOW), [0, 13]);
}

// Finite values whose sum overflows `f32`: the running total stays at
// `f32::MAX`. Beside it, 10 is less than one row.
const OVERFLOW: [&[f32]; 2] = [&[10.0, f32::MAX], &[0.0, f32::MAX]];

#[test]
fn bars_draw_an_overflowing_sum_at_full_height() {
    assert_eq!(bar_heights(&OVERFLOW), [[0, 49], [0, 0]]);
}

#[test]
fn lines_draw_an_overflowing_sum_at_full_height() {
    assert_eq!(line_tops(&OVERFLOW), [49, 0]);
}
