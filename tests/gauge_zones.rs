//! Threshold zones of the gauge: `clear_threshold_zones`, the limit of eight
//! zones, and which zones draw nothing.
#![cfg(feature = "gauge")]

use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: usize = 200;
const CENTRE: i32 = SIDE as i32 / 2;

struct Frame([[Rgb565; SIDE]; SIDE]);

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
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < SIDE && (p.y as usize) < SIDE {
                self.0[p.y as usize][p.x as usize] = c;
            }
        }
        Ok(())
    }
}

impl Frame {
    fn count(&self, color: Rgb565) -> usize {
        self.0.iter().flatten().filter(|&&c| c == color).count()
    }

    /// The lowest row holding `color`.
    fn lowest_row(&self, color: Rgb565) -> Option<i32> {
        let row = self.0.iter().rposition(|row| row.contains(&color))?;
        Some(row as i32)
    }
}

/// The frame of the built gauge showing 50, centred in a 200x200 target.
fn draw(builder: GaugeChartBuilder<Rgb565>) -> Frame {
    let chart = builder.build().unwrap();
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, 50.0)).unwrap();
    let mut frame = Frame([[Rgb565::WHITE; SIDE]; SIDE]);
    let viewport = Rectangle::new(Point::zero(), frame.size());
    chart
        .draw(&data, chart.config(), viewport, &mut frame)
        .unwrap();
    frame
}

const DEFAULT_ZONE_COLORS: [Rgb565; 3] = [Rgb565::GREEN, Rgb565::YELLOW, Rgb565::RED];

/// Nine colors that no other part of the gauge uses.
const OWN_COLORS: [Rgb565; 9] = [
    Rgb565::new(31, 0, 1),
    Rgb565::new(0, 63, 1),
    Rgb565::new(1, 0, 31),
    Rgb565::new(31, 63, 1),
    Rgb565::new(31, 1, 31),
    Rgb565::new(1, 63, 31),
    Rgb565::new(20, 10, 1),
    Rgb565::new(1, 20, 10),
    Rgb565::new(10, 1, 20),
];

/// Adds `count` zones side by side, each a ninth of the range 0 to 100.
fn add_own_zones(
    mut builder: GaugeChartBuilder<Rgb565>,
    count: usize,
) -> GaugeChartBuilder<Rgb565> {
    for (i, &color) in OWN_COLORS.iter().take(count).enumerate() {
        let start = i as f32 * 100.0 / 9.0;
        builder = builder.add_threshold_zone(start, start + 100.0 / 9.0, color);
    }
    builder
}

fn gauge_types() -> [GaugeType; 3] {
    [
        GaugeType::Semicircle,
        GaugeType::ThreeQuarter,
        GaugeType::FullCircle,
    ]
}

#[test]
fn clearing_leaves_no_zone_pixels() {
    for gauge_type in gauge_types() {
        let builder = || GaugeChart::<Rgb565>::builder().gauge_type(gauge_type);
        let with_defaults = draw(builder());
        for color in DEFAULT_ZONE_COLORS {
            assert!(with_defaults.count(color) > 0, "{gauge_type:?} {color:?}");
        }

        let cleared = draw(add_own_zones(builder(), 2).clear_threshold_zones());
        for color in DEFAULT_ZONE_COLORS.into_iter().chain(OWN_COLORS) {
            assert_eq!(cleared.count(color), 0, "{gauge_type:?} {color:?}");
        }
        // The background arc is still there.
        assert!(cleared.count(Rgb565::CSS_GRAY) > 0, "{gauge_type:?}");

        let chart = builder().clear_threshold_zones().build().unwrap();
        assert!(chart.style().threshold_zones.is_empty());
    }
}

#[test]
fn eight_own_zones_are_drawn_after_clearing_and_a_ninth_is_not() {
    for gauge_type in gauge_types() {
        let builder = GaugeChart::<Rgb565>::builder()
            .gauge_type(gauge_type)
            .clear_threshold_zones();
        let frame = draw(add_own_zones(builder, 9));
        for color in &OWN_COLORS[..8] {
            assert!(frame.count(*color) > 0, "{gauge_type:?} {color:?}");
        }
        assert_eq!(frame.count(OWN_COLORS[8]), 0, "{gauge_type:?}");
        for color in DEFAULT_ZONE_COLORS {
            assert_eq!(frame.count(color), 0, "{gauge_type:?} {color:?}");
        }
    }
}

#[test]
fn the_default_zones_count_towards_the_limit() {
    let builder = add_own_zones(GaugeChart::<Rgb565>::builder(), 6);
    let chart = builder.build().unwrap();
    let zones = &chart.style().threshold_zones;
    assert_eq!(zones.len(), 8);
    assert!(zones.iter().all(|zone| zone.color != OWN_COLORS[5]));
    assert_eq!(zones[7].color, OWN_COLORS[4]);
}

#[test]
fn a_zone_that_starts_at_or_above_its_end_draws_nothing() {
    for gauge_type in gauge_types() {
        for (start, end) in [(80.0, 20.0), (50.0, 50.0)] {
            let frame = draw(
                GaugeChart::<Rgb565>::builder()
                    .gauge_type(gauge_type)
                    .clear_threshold_zones()
                    .add_threshold_zone(start, end, OWN_COLORS[0]),
            );
            assert_eq!(frame.count(OWN_COLORS[0]), 0, "{gauge_type:?} {start}");
        }
    }
}

#[test]
fn a_custom_gauge_whose_angles_run_backwards_has_no_zones() {
    let frame = draw(
        GaugeChart::<Rgb565>::builder().gauge_type(GaugeType::Custom {
            start_angle: 180.0,
            end_angle: 0.0,
        }),
    );
    for color in DEFAULT_ZONE_COLORS {
        assert_eq!(frame.count(color), 0, "{color:?}");
    }
    assert!(frame.count(Rgb565::CSS_GRAY) > 0);
}

#[test]
fn the_default_zones_keep_their_values_under_another_range() {
    let builder = || GaugeChart::<Rgb565>::builder().value_range(0.0, 200.0);
    let chart = builder().build().unwrap();
    let zones = &chart.style().threshold_zones;
    let values: Vec<_> = zones.iter().map(|zone| (zone.start, zone.end)).collect();
    assert_eq!(values, [(0.0, 30.0), (30.0, 70.0), (70.0, 100.0)]);

    // They fill only the first half of the semicircle's dial, which ends
    // level with the centre.
    let frame = draw(builder());
    for color in DEFAULT_ZONE_COLORS {
        let lowest = frame.lowest_row(color).unwrap();
        assert!(lowest <= CENTRE + 4, "{color:?} reaches row {lowest}");
    }
}
