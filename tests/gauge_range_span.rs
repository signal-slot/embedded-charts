//! Value ranges whose span `max - min` is close to, or past, what an `f32`
//! holds, and ranges that are only one `f32` step wide.
#![cfg(feature = "gauge")]

use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

const HALF: f32 = f32::MAX / 2.0;

const SIDE: usize = 100;

#[derive(PartialEq)]
struct Frame(Vec<Option<Rgb565>>);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(SIDE as u32, SIDE as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(at, color) in pixels {
            if self.bounding_box().contains(at) {
                self.0[at.y as usize * SIDE + at.x as usize] = Some(color);
            }
        }
        Ok(())
    }
}

/// Both ways to build: the inherent method and the `ChartBuilder` trait's.
fn build_both_ways(min: f32, max: f32) -> [ChartResult<GaugeChart<Rgb565>>; 2] {
    let builder = || GaugeChart::<Rgb565>::builder().value_range(min, max);
    [builder().build(), ChartBuilder::build(builder())]
}

/// The frame of a gauge without zones, so that only the needle depends on the
/// range and the value.
fn render(min: f32, max: f32, value: f32) -> Frame {
    let chart = GaugeChart::<Rgb565>::builder()
        .value_range(min, max)
        .clear_threshold_zones()
        .radius(30)
        .build()
        .unwrap();
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, value)).unwrap();
    let mut frame = Frame(vec![None; SIDE * SIDE]);
    let viewport = frame.bounding_box();
    chart
        .draw(&data, chart.config(), viewport, &mut frame)
        .unwrap();
    frame
}

#[test]
fn range_whose_span_overflows_is_rejected() {
    let ranges = [
        (f32::MIN, f32::MAX),
        // One step wider than a span of f32::MAX: rounds to infinity.
        (-HALF, HALF.next_up()),
        (-HALF.next_up(), HALF),
        (-f32::MAX, f32::MAX / 4.0),
    ];
    for (min, max) in ranges {
        assert!((max - min).is_infinite());
        for (min, max) in [(min, max), (max, min)] {
            for result in build_both_ways(min, max) {
                assert!(
                    matches!(result, Err(ChartError::InvalidConfiguration)),
                    "{min}..{max}"
                );
            }
        }
    }
}

#[test]
fn needle_is_placed_in_the_widest_ranges() {
    // Spans of exactly f32::MAX, symmetric and from zero.
    for (min, max) in [(-HALF, HALF), (0.0, f32::MAX), (f32::MIN, 0.0)] {
        assert_eq!(max - min, f32::MAX);
        for (min, max, dial) in [(min, max, (0.0, 100.0)), (max, min, (100.0, 0.0))] {
            for result in build_both_ways(min, max) {
                assert!(result.is_ok(), "{min}..{max}");
            }
            let (low, high) = (min.min(max), min.max(max));
            let middle = low / 2.0 + high / 2.0;
            for (value, percent) in [(low, 0.0), (middle, 50.0), (high, 100.0)] {
                assert!(
                    render(min, max, value) == render(dial.0, dial.1, percent),
                    "{value} in {min}..{max}"
                );
            }
        }
    }
    // The needle moves between the ends, so the comparisons above can fail.
    assert!(render(0.0, 100.0, 0.0) != render(0.0, 100.0, 50.0));
    assert!(render(0.0, 100.0, 50.0) != render(0.0, 100.0, 100.0));
}

#[test]
fn range_one_step_wide_puts_the_needle_at_its_ends() {
    let smallest = f32::from_bits(1);
    let ranges = [
        (1.0f32, 1.0f32.next_up()),
        (-100.0f32.next_up(), -100.0),
        (0.0, smallest),
        (f32::MAX.next_down(), f32::MAX),
    ];
    for (low, high) in ranges {
        for (min, max) in [(low, high), (high, low)] {
            assert!(
                render(min, max, min) == render(0.0, 100.0, 0.0),
                "{min}..{max}"
            );
            assert!(
                render(min, max, max) == render(0.0, 100.0, 100.0),
                "{min}..{max}"
            );
        }
    }
}
