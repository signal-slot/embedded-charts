//! `BarWidth::Percentage` is a share of each bar's slot,
//! `(available size - total spacing) / number of bars`, not of the whole draw
//! area. The bar is centred in its slot.
#![cfg(feature = "bar")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, Margins},
        BarChart, BarOrientation, BarWidth,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Length of the draw area along the axis the bars are laid out on.
const LEN: u32 = 100;
const ORIENTATIONS: [BarOrientation; 2] = [BarOrientation::Vertical, BarOrientation::Horizontal];

/// Records every non-empty rectangle filled; a bar is exactly one.
#[derive(Default)]
struct Fills(Vec<Rectangle>);

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(LEN, LEN)
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        panic!("bars without a border are drawn with fill_solid only");
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
        if area.size.width > 0 && area.size.height > 0 {
            self.0.push(*area);
        }
        Ok(())
    }
}

/// Draw `values` and return `(start, width)` of each bar along the layout axis.
fn bars(o: BarOrientation, share: f32, spacing: u32, values: &[f32]) -> Vec<(i32, u32)> {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, &y) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, y)).unwrap();
    }
    let mut chart: BarChart<Rgb565> = BarChart::builder()
        .orientation(o)
        .bar_width(BarWidth::Percentage(share))
        .spacing(spacing)
        .build()
        .unwrap();
    let mut config = chart.config().clone();
    config.margins = Margins::all(0);
    config.background_color = None;
    chart.set_config(config);

    let mut fills = Fills::default();
    let viewport = Rectangle::new(Point::zero(), Size::new(LEN, LEN));
    chart
        .draw(&data, chart.config(), viewport, &mut fills)
        .unwrap();
    fills
        .0
        .iter()
        .map(|r| match o {
            BarOrientation::Vertical => (r.top_left.x, r.size.width),
            BarOrientation::Horizontal => (r.top_left.y, r.size.height),
        })
        .collect()
}

fn ramp(count: usize) -> Vec<f32> {
    (1..=count).map(|i| i as f32).collect()
}

#[test]
fn every_bar_is_drawn_with_equal_width_centred_in_its_slot() {
    for o in ORIENTATIONS {
        for count in [1usize, 5, 20] {
            for share in [0.25f32, 0.8, 1.0] {
                for spacing in [0u32, 2] {
                    let slot = (LEN - spacing * (count as u32 - 1)) / count as u32;
                    let width = ((slot as f32 * share) as u32).max(1);
                    let expected: Vec<(i32, u32)> = (0..count as u32)
                        .map(|i| {
                            let start = i * (slot + spacing) + (slot - width) / 2;
                            (start as i32, width)
                        })
                        .collect();
                    assert_eq!(
                        bars(o, share, spacing, &ramp(count)),
                        expected,
                        "{o:?}, {count} bars, share {share}, spacing {spacing}"
                    );
                }
            }
        }
    }
}

#[test]
fn five_bars_at_80_percent_take_16_of_each_20_pixel_slot() {
    for o in ORIENTATIONS {
        assert_eq!(
            bars(o, 0.8, 0, &ramp(5)),
            [(2, 16), (22, 16), (42, 16), (62, 16), (82, 16)]
        );
    }
}

#[test]
fn a_share_above_zero_draws_at_least_one_pixel() {
    for o in ORIENTATIONS {
        let drawn = bars(o, 0.001, 0, &ramp(5));
        assert_eq!(drawn, [(9, 1), (29, 1), (49, 1), (69, 1), (89, 1)]);
    }
}

#[test]
fn share_zero_draws_nothing_and_share_above_one_is_clamped() {
    for o in ORIENTATIONS {
        for share in [0.0, -1.0, f32::NAN] {
            assert!(bars(o, share, 0, &ramp(5)).is_empty(), "share {share}");
        }
        for share in [1.5, f32::INFINITY] {
            assert_eq!(bars(o, share, 2, &ramp(5)), bars(o, 1.0, 2, &ramp(5)));
        }
    }
}

/// With no whole pixel per slot, bars are one pixel wide, one pixel plus the
/// spacing apart, and those that fit in the draw area are drawn.
#[test]
fn crowded_bars_are_drawn_while_there_is_room() {
    for o in ORIENTATIONS {
        let drawn = bars(o, 0.8, 0, &ramp(256));
        assert_eq!(drawn, (0..100).map(|i| (i, 1)).collect::<Vec<_>>());

        // 19 gaps of 10 pixels exceed the 100 pixels available.
        let drawn = bars(o, 0.8, 10, &ramp(20));
        assert_eq!(drawn, (0..10).map(|i| (i * 11, 1)).collect::<Vec<_>>());
    }
}

#[test]
fn a_nan_value_keeps_its_slot_empty() {
    for o in ORIENTATIONS {
        let drawn = bars(o, 0.8, 0, &[1.0, 2.0, f32::NAN, 4.0, 5.0]);
        assert_eq!(drawn, [(2, 16), (22, 16), (62, 16), (82, 16)]);
    }
}
