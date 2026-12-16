//! Pins the draw-call counts of one stacked bar chart (3 series x 6) and one
//! stacked line chart (3 series x 16) under every math backend. Stacked charts
//! are only measured here; the counts say what the chart does today.
//!
//! Run each backend with
//! `cargo test --no-default-features --features "<backend>,stacked-charts" --test stacked_backends_draw_calls`.

#![cfg(feature = "stacked-charts")]

use embedded_charts::{
    chart::{
        stacked::{AnimatedStackedBarChart, AnimatedStackedLineChart, StackedData},
        traits::{Chart, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: u32 = 320;
const H: u32 = 240;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    fill_solid_calls: usize,
    fill_solid_pixels: usize,
    fill_contiguous_calls: usize,
    fill_contiguous_pixels: usize,
}

impl Counts {
    fn tuple(&self) -> [usize; 6] {
        [
            self.draw_iter_calls,
            self.draw_iter_pixels,
            self.fill_solid_calls,
            self.fill_solid_pixels,
            self.fill_contiguous_calls,
            self.fill_contiguous_pixels,
        ]
    }
}

#[derive(Default)]
struct CountingTarget {
    counts: Counts,
}

impl OriginDimensions for CountingTarget {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for CountingTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.counts.draw_iter_calls += 1;
        self.counts.draw_iter_pixels += pixels.into_iter().count();
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_contiguous_calls += 1;
        self.counts.fill_contiguous_pixels += colors
            .into_iter()
            .count()
            .min((area.size.width * area.size.height) as usize);
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_solid_calls += 1;
        self.counts.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

fn stacked_data(n: usize) -> StackedData<Point2D, 256> {
    let mut data = StackedData::<Point2D, 256>::new();
    let mk = |f: &dyn Fn(f32) -> f32| {
        let mut s = StaticDataSeries::<Point2D, 256>::new();
        for i in 0..n {
            s.push(Point2D::new(i as f32, f(i as f32))).unwrap();
        }
        s
    };
    data.add_layer(mk(&|x| 10.0 + x * 2.0), "A", Rgb565::BLUE)
        .unwrap();
    data.add_layer(mk(&|x| 6.0 + (x * 0.9).sin() * 3.0), "B", Rgb565::RED)
        .unwrap();
    data.add_layer(mk(&|x| 4.0 + x), "C", Rgb565::GREEN)
        .unwrap();
    data
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(W, H))
}

/// Expected `[iter calls, iter pixels, solid calls, solid pixels,
/// contiguous calls, contiguous pixels]`.
const BARS: [usize; 6] = [0, 0, 18, 51525, 0, 0];
const LINES: [usize; 6] = [45, 1870, 4048, 41725, 0, 0];

#[test]
fn stacked_bars_3x6_draw_calls() {
    let mut t = CountingTarget::default();
    AnimatedStackedBarChart::<Rgb565>::new()
        .draw(
            &stacked_data(6),
            &ChartConfig::default(),
            viewport(),
            &mut t,
        )
        .unwrap();
    assert_eq!(t.counts.tuple(), BARS);
}

#[test]
fn stacked_lines_3x16_draw_calls() {
    let mut t = CountingTarget::default();
    AnimatedStackedLineChart::<Rgb565>::new()
        .draw(
            &stacked_data(16),
            &ChartConfig::default(),
            viewport(),
            &mut t,
        )
        .unwrap();
    assert_eq!(t.counts.tuple(), LINES);
}
