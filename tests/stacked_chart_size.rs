//! The animated stacked charts hold settings only, so their size is far below
//! that of the data they draw, and they draw exactly the data they are given.

#![cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]

use core::mem::size_of;
use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig},
        AnimatedStackedBarChart, AnimatedStackedLineChart, StackedData,
    },
    data::point::Point2D,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

/// Far below `StackedData<Point2D, 256>` (about 17 KB), with room for the
/// chart's config on 32-bit and 64-bit targets.
const LIMIT: usize = 1024;

#[test]
fn animated_stacked_charts_are_far_smaller_than_their_data() {
    assert!(size_of::<StackedData<Point2D, 256>>() > 16 * LIMIT);

    let bars = size_of::<AnimatedStackedBarChart<Rgb565>>();
    let lines = size_of::<AnimatedStackedLineChart<Rgb565>>();
    assert!(
        bars < LIMIT && lines < LIMIT,
        "bar chart {bars} bytes, line chart {lines} bytes, limit {LIMIT}"
    );
}

#[cfg(feature = "animations")]
mod pixels {
    use super::*;
    use embedded_charts::{
        animation::Interpolatable, chart::traits::AnimatedChart, data::series::StaticDataSeries,
    };
    use embedded_graphics::primitives::Rectangle;

    const WIDTH: usize = 64;
    const HEIGHT: usize = 48;

    struct Frame([Rgb565; WIDTH * HEIGHT]);

    impl OriginDimensions for Frame {
        fn size(&self) -> Size {
            Size::new(WIDTH as u32, HEIGHT as u32)
        }
    }

    impl DrawTarget for Frame {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Rgb565>>,
        {
            for Pixel(p, color) in pixels {
                if (0..WIDTH as i32).contains(&p.x) && (0..HEIGHT as i32).contains(&p.y) {
                    self.0[p.y as usize * WIDTH + p.x as usize] = color;
                }
            }
            Ok(())
        }
    }

    impl Frame {
        fn new() -> Self {
            Self([Rgb565::BLACK; WIDTH * HEIGHT])
        }

        /// FNV-1a over the raw colour values, row by row.
        fn hash(&self) -> u32 {
            self.0
                .iter()
                .flat_map(|c| c.into_storage().to_le_bytes())
                .fold(0x811c_9dc5, |h, b| {
                    (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
                })
        }
    }

    /// Two layers of four points.
    fn data(layers: [[f32; 4]; 2]) -> StackedData<Point2D, 256> {
        let mut data = StackedData::new();
        for (values, color) in layers.into_iter().zip([Rgb565::RED, Rgb565::GREEN]) {
            let mut series = StaticDataSeries::new();
            for (x, y) in values.into_iter().enumerate() {
                series.push(Point2D::new(x as f32, y)).unwrap();
            }
            data.add_layer(series, "layer", color).unwrap();
        }
        data
    }

    /// Draw the transition between two data sets at several progress values,
    /// through both `draw` and `draw_animated`, and compare each frame with the
    /// hash recorded when the charts still had their unused data field.
    fn check<T>(chart: &T, expected: [u32; 5])
    where
        T: Chart<Rgb565, Data = StackedData<Point2D, 256>, Config = ChartConfig<Rgb565>>
            + AnimatedChart<Rgb565>,
    {
        let from = data([[2.0, 8.0, 4.0, 6.0], [4.0, 2.0, 8.0, 2.0]]);
        let to = data([[8.0, 2.0, 6.0, 4.0], [2.0, 6.0, 2.0, 10.0]]);
        let config = ChartConfig::default();
        let viewport = Rectangle::new(Point::zero(), Size::new(WIDTH as u32, HEIGHT as u32));

        let mut hashes = [0; 5];
        for (hash, percent) in hashes.iter_mut().zip([0u8, 25, 50, 75, 100]) {
            let progress = f32::from(percent) / 100.0;
            let now = from.clone().interpolate(to.clone(), progress).unwrap();

            let mut drawn = Frame::new();
            chart.draw(&now, &config, viewport, &mut drawn).unwrap();

            let mut animated = Frame::new();
            chart
                .draw_animated(&now, &config, viewport, &mut animated, percent)
                .unwrap();

            assert!(drawn.0 == animated.0, "progress {percent} %");
            *hash = drawn.hash();
        }
        assert_eq!(hashes, expected, "got {hashes:#010x?}");
    }

    #[test]
    fn bar_chart_pixels_are_unchanged() {
        check(
            &AnimatedStackedBarChart::<Rgb565>::new(),
            [
                0x0abd_06e5,
                0x62ef_6398,
                0x8192_ba25,
                0xe336_bbed,
                0x5b67_54c5,
            ],
        );
    }

    #[test]
    fn line_chart_pixels_are_unchanged() {
        check(
            &AnimatedStackedLineChart::<Rgb565>::new(),
            [
                0x7532_8f75,
                0x39e0_ffc0,
                0x9d40_754d,
                0xf335_d208,
                0x89b6_0d2d,
            ],
        );
    }
}
