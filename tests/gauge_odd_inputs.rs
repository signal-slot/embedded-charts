//! Gauges with sweeps of many turns, a NaN value or a NaN zone bound.
//!
//! Frames are compared with each other or with the exact ring, which needs no
//! trigonometry, so the tests hold under every math backend.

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
        traits::{Chart, ChartConfig},
        GaugeChart, GaugeChartBuilder, GaugeType, NeedleShape,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: usize = 480;
/// The centre of the viewport inside the default margins.
const CENTRE: i64 = 240;
/// The default radius and background width.
const RADIUS: i64 = 80;
const WIDTH: i64 = 8;
const GRAY: Rgb565 = Rgb565::CSS_GRAY;

/// Frame buffer; `None` marks a pixel nothing was drawn on.
struct Fb(Vec<Option<Rgb565>>);

impl Fb {
    /// Squared distances from the centre of the pixels of `color`.
    fn distances(&self, color: Rgb565) -> impl Iterator<Item = i64> + '_ {
        self.0
            .iter()
            .enumerate()
            .filter(move |(_, &c)| c == Some(color))
            .map(|(i, _)| distance2(i))
    }
}

fn distance2(index: usize) -> i64 {
    let dx = (index % SIDE) as i64 - CENTRE;
    let dy = (index / SIDE) as i64 - CENTRE;
    dx * dx + dy * dy
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(SIDE as u32, SIDE as u32)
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
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < SIDE && (p.y as usize) < SIDE {
                self.0[p.y as usize * SIDE + p.x as usize] = Some(c);
            }
        }
        Ok(())
    }
}

fn frame(builder: GaugeChartBuilder<Rgb565>, value: f32) -> Fb {
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, value)).unwrap();
    let mut fb = Fb(vec![None; SIDE * SIDE]);
    let viewport = Rectangle::new(Point::zero(), Size::new(SIDE as u32, SIDE as u32));
    builder
        .build()
        .unwrap()
        .draw(&data, &ChartConfig::default(), viewport, &mut fb)
        .unwrap();
    fb
}

/// Asserts equality without printing two whole frames.
fn assert_same(got: &Fb, want: &Fb, what: &str) {
    let differing = got.0.iter().zip(&want.0).filter(|(a, b)| a != b).count();
    assert_eq!(differing, 0, "{what}: pixels differ");
}

fn custom(start_angle: f32, end_angle: f32) -> GaugeChartBuilder<Rgb565> {
    GaugeChart::<Rgb565>::builder().gauge_type(GaugeType::Custom {
        start_angle,
        end_angle,
    })
}

/// A gauge without zones whose needle draws nothing.
fn bare(start_angle: f32, end_angle: f32) -> GaugeChartBuilder<Rgb565> {
    custom(start_angle, end_angle)
        .clear_threshold_zones()
        .needle_style(NeedleShape::Line, Rgb565::BLUE, 0.0, 0)
}

#[test]
fn a_sweep_over_1800_degrees_is_drawn_as_the_ring() {
    let inner = (RADIUS - WIDTH / 2).pow(2);
    let outer = (RADIUS + WIDTH / 2).pow(2);
    for (start, end) in [
        (0.0, 1830.0),
        (0.0, 3600.0),
        (0.0, 10_800.0),
        (0.0, 21_600.0),
        (10_800.0, 0.0),
        (-5400.0, 5400.0),
    ] {
        let fb = frame(bare(start, end), 50.0);
        let wrong =
            fb.0.iter()
                .enumerate()
                // The hub lies over the middle.
                .filter(|(i, _)| distance2(*i) > 36)
                .filter(|(i, &c)| c != (inner..=outer).contains(&distance2(*i)).then_some(GRAY))
                .count();
        assert_eq!(wrong, 0, "{start}..{end}: pixels off the ring");
    }
}

/// Up to 1800 degrees the arc is still the 60 thick chords, which reach
/// inside the ring where they span 30 degrees. Not asked of the backends
/// whose end points are not exact.
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    not(any(feature = "fixed-point", feature = "cordic-math"))
))]
#[test]
fn a_sweep_of_1800_degrees_is_still_drawn_as_chords() {
    for (start, end) in [(0.0, 1800.0), (1800.0, 0.0), (-900.0, 900.0)] {
        let fb = frame(bare(start, end), 50.0);
        let nearest = fb.distances(GRAY).min().unwrap();
        assert!(
            nearest < (RADIUS - WIDTH / 2 - 1).pow(2),
            "{start}..{end}: {nearest}"
        );
    }
}

#[test]
fn a_nan_value_draws_no_needle() {
    for gauge_type in [
        GaugeType::Semicircle,
        GaugeType::ThreeQuarter,
        GaugeType::FullCircle,
    ] {
        for shape in [NeedleShape::Line, NeedleShape::Arrow, NeedleShape::Pointer] {
            // A wide needle of no length would show around the hub.
            for width in [2, 20] {
                let gauge = |width| {
                    GaugeChart::<Rgb565>::builder()
                        .gauge_type(gauge_type)
                        .needle_style(shape, Rgb565::BLUE, 0.8, width)
                };
                let fb = frame(gauge(width), f32::NAN);
                assert_eq!(fb.distances(Rgb565::BLUE).count(), 0, "{shape:?} {width}");
                assert_same(
                    &fb,
                    &frame(gauge(0), 50.0),
                    &format!("{gauge_type:?} {shape:?} width {width}"),
                );
            }
        }
    }
}

#[test]
fn a_zone_with_a_nan_bound_is_not_drawn() {
    // The second gauge is drawn as the ring, the others as line segments.
    for (start, end) in [(-90.0, 90.0), (0.0, 3600.0), (-135.0, 135.0)] {
        let gauge = || {
            custom(start, end)
                .clear_threshold_zones()
                .add_threshold_zone(10.0, 40.0, Rgb565::CYAN)
        };
        let want = frame(gauge(), 50.0);
        assert!(want.distances(Rgb565::CYAN).count() > 0);
        for (from, to) in [(f32::NAN, 80.0), (20.0, f32::NAN), (f32::NAN, f32::NAN)] {
            let got = frame(gauge().add_threshold_zone(from, to, Rgb565::MAGENTA), 50.0);
            assert_same(&got, &want, &format!("{start}..{end}, zone {from}..{to}"));
        }
    }
}
