//! How a gauge is drawn where the pinned pictures do not look: value ranges
//! other than 0 to 100, values outside the range, no data, reversed ranges and
//! angles, margins that differ from side to side, a background on a part of
//! the target and needle lengths other than 0.8.
//!
//! The tests compare frames with each other or measure where pixels lie, so
//! they hold under every math backend and stored checksums are not needed.

#![cfg(all(
    feature = "gauge",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        GaugeChart, GaugeChartBuilder, GaugeType, NeedleShape,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 160;
const H: usize = 144;
/// Colors no default part of the gauge has.
const NEEDLE: Rgb565 = Rgb565::BLUE;
const BACKGROUND: Rgb565 = Rgb565::WHITE;
/// Color of the default hub.
const HUB: Rgb565 = Rgb565::BLACK;

/// Frame buffer; `None` marks a pixel nothing was drawn on.
#[derive(PartialEq)]
struct Fb(Vec<Option<Rgb565>>);

impl Fb {
    /// Positions of the pixels for which `keep` holds.
    fn positions(&self, keep: impl Fn(Option<Rgb565>) -> bool) -> Vec<Point> {
        self.0
            .iter()
            .enumerate()
            .filter(|(_, &c)| keep(c))
            .map(|(i, _)| Point::new((i % W) as i32, (i / W) as i32))
            .collect()
    }

    fn of_color(&self, color: Rgb565) -> Vec<Point> {
        self.positions(|c| c == Some(color))
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.0[p.y as usize * W + p.x as usize] = Some(c);
            }
        }
        Ok(())
    }
}

/// A three-quarter gauge of radius 50 with a blue needle.
fn gauge() -> GaugeChartBuilder<Rgb565> {
    GaugeChart::<Rgb565>::builder()
        .gauge_type(GaugeType::ThreeQuarter)
        .radius(50)
        .needle_style(NeedleShape::Arrow, NEEDLE, 0.8, 2)
}

fn whole_frame() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(W as u32, H as u32))
}

fn draw(
    builder: GaugeChartBuilder<Rgb565>,
    value: Option<f32>,
    config: &ChartConfig<Rgb565>,
    viewport: Rectangle,
) -> Fb {
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    if let Some(value) = value {
        data.push(Point2D::new(0.0, value)).unwrap();
    }
    let mut fb = Fb(vec![None; W * H]);
    builder
        .build()
        .unwrap()
        .draw(&data, config, viewport, &mut fb)
        .unwrap();
    fb
}

fn frame(builder: GaugeChartBuilder<Rgb565>, value: f32) -> Fb {
    draw(builder, Some(value), &ChartConfig::default(), whole_frame())
}

/// Asserts equality without printing two whole frames.
fn assert_same(got: &Fb, want: &Fb, what: &str) {
    let differing = got.0.iter().zip(&want.0).filter(|(a, b)| a != b).count();
    assert_eq!(differing, 0, "{what}: pixels differ");
}

/// Moving the range, the zones and the value by the same amount changes
/// nothing: values are placed relative to the minimum.
#[test]
fn values_and_zones_are_placed_relative_to_the_minimum() {
    let zoned = |offset: f32| {
        gauge()
            .value_range(offset, offset + 100.0)
            .clear_threshold_zones()
            .add_threshold_zone(offset, offset + 25.0, Rgb565::CYAN)
            .add_threshold_zone(offset + 50.0, offset + 100.0, Rgb565::MAGENTA)
    };
    for offset in [50.0, -50.0, -300.0] {
        for value in [0.0, 25.0, 75.0, 100.0] {
            assert_same(
                &frame(zoned(offset), offset + value),
                &frame(zoned(0.0), value),
                &format!("offset {offset}, value {value}"),
            );
        }
    }
}

#[test]
fn a_value_outside_the_range_is_shown_at_the_nearer_end() {
    let low = frame(gauge(), 0.0);
    let high = frame(gauge(), 100.0);
    assert!(low != high, "the needle tells the ends apart");
    for value in [-1.0, -40.0, -1000.0] {
        assert_same(&frame(gauge(), value), &low, &format!("value {value}"));
    }
    for value in [101.0, 140.0, 1000.0] {
        assert_same(&frame(gauge(), value), &high, &format!("value {value}"));
    }
}

#[test]
fn without_data_the_needle_shows_zero() {
    // Zero is inside the range, away from both ends and the middle.
    let ranged = || gauge().value_range(-50.0, 150.0);
    let empty = draw(ranged(), None, &ChartConfig::default(), whole_frame());
    assert_same(&empty, &frame(ranged(), 0.0), "no data");
    assert!(empty != frame(ranged(), -50.0), "not the minimum");
}

#[test]
fn a_reversed_range_runs_the_dial_backwards() {
    let dial = |min, max| gauge().value_range(min, max).clear_threshold_zones();
    for value in [0.0, 25.0, 50.0, 75.0, 100.0] {
        assert_same(
            &frame(dial(100.0, 0.0), value),
            &frame(dial(0.0, 100.0), 100.0 - value),
            &format!("value {value}"),
        );
    }
}

/// `min` is at `start_angle` and `max` at `end_angle` also when the start is
/// the larger angle. Only the needle is compared: it lies over the arc.
#[test]
fn a_custom_gauge_with_reversed_angles_turns_the_needle_backwards() {
    let dial = |start_angle, end_angle| {
        gauge().gauge_type(GaugeType::Custom {
            start_angle,
            end_angle,
        })
    };
    for value in [0.0, 25.0, 50.0, 75.0, 100.0] {
        let reversed = frame(dial(135.0, -135.0), value).of_color(NEEDLE);
        let forward = frame(dial(-135.0, 135.0), 100.0 - value).of_color(NEEDLE);
        assert!(!forward.is_empty(), "value {value}");
        assert_eq!(reversed, forward, "value {value}");
    }
}

/// The gauge sits in the middle of the viewport inside the margins of the
/// config given to `draw`, with a different margin on each side.
#[test]
fn the_gauge_is_centered_inside_the_margins() {
    let config = ChartConfig {
        margins: Margins::new(30, 6, 10, 24),
        ..ChartConfig::default()
    };
    let viewport = Rectangle::new(Point::new(7, 3), Size::new(150, 136));
    // Value 0 keeps the needle's color off the hub, which lies on top anyway.
    let fb = draw(gauge(), Some(0.0), &config, viewport);
    let hub = fb.of_color(HUB);
    let left = hub.iter().map(|p| p.x).min().expect("a hub");
    let top = hub.iter().map(|p| p.y).min().unwrap();
    // The default hub of radius 5 starts 5 pixels before the center, which is
    // at x = 7 + 24 + (150 - 24 - 6) / 2 and y = 3 + 30 + (136 - 30 - 10) / 2.
    assert_eq!(Point::new(left + 5, top + 5), Point::new(91, 81));
}

#[test]
fn the_background_fills_the_viewport_and_nothing_outside_it() {
    let config = ChartConfig {
        background_color: Some(BACKGROUND),
        ..ChartConfig::default()
    };
    let viewport = Rectangle::new(Point::new(20, 12), Size::new(120, 112));
    let fb = draw(gauge(), Some(50.0), &config, viewport);
    let drawn = fb.positions(|c| c.is_some());
    assert!(drawn.iter().all(|&p| viewport.contains(p)));
    assert_eq!(drawn.len(), 120 * 112);
    assert!(fb.of_color(BACKGROUND).len() > drawn.len() / 2);
}

/// The farthest needle pixel is `length * radius` from the center.
#[test]
fn the_needle_reaches_its_length_times_the_radius() {
    let center = Point::new(W as i32 / 2, H as i32 / 2);
    for length in [0.25, 0.5, 1.0] {
        for value in [0.0, 20.0, 50.0, 90.0] {
            let fb = frame(
                gauge().needle_style(NeedleShape::Line, NEEDLE, length, 1),
                value,
            );
            let tip = fb
                .of_color(NEEDLE)
                .iter()
                .map(|&p| {
                    let d = p - center;
                    ((d.x * d.x + d.y * d.y) as f64).sqrt()
                })
                .fold(0.0, f64::max);
            let want = f64::from(length) * 50.0;
            // Room for the truncation to pixels and the coarser backends.
            assert!(
                (tip - want).abs() <= 2.5,
                "length {length}, value {value}: tip at {tip}, want {want}"
            );
        }
    }
}
