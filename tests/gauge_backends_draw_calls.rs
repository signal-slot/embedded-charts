//! Gauge draw-call counts under every math backend.
//!
//! `gauge_draw_calls.rs` only runs with `floating-point`. This file runs the
//! same fixtures (at two radii) under each backend and checks that the
//! background arc, threshold zones and needle go through `fill_solid` spans
//! and not through per-pixel `draw_iter`. Counts are pinned per backend; the
//! backend is chosen by cfg with the precedence
//! `floating-point > libm-math > fixed-point > cordic-math > integer-math`.
//! Run with `--nocapture` to print the observed table.

#![cfg(feature = "gauge")]
// Only the selected backend's table is used.
#![allow(dead_code)]

use embedded_charts::{
    chart::{
        gauge::{GaugeChart, GaugeType, NeedleShape},
        traits::{Chart, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: u32 = 128;
const H: u32 = 96;

/// Counts calls; draws nothing.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    fill_contiguous_calls: usize,
    fill_contiguous_pixels: usize,
    fill_solid_calls: usize,
    fill_solid_pixels: usize,
}

impl Counts {
    fn total_calls(&self) -> usize {
        self.draw_iter_calls + self.fill_contiguous_calls + self.fill_solid_calls
    }
    fn tuple(&self) -> [usize; 6] {
        [
            self.draw_iter_calls,
            self.draw_iter_pixels,
            self.fill_contiguous_calls,
            self.fill_contiguous_pixels,
            self.fill_solid_calls,
            self.fill_solid_pixels,
        ]
    }
}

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

#[derive(Clone, Copy)]
struct Scenario {
    name: &'static str,
    gauge_type: GaugeType,
    radius: u32,
    value: f32,
    extra_zone: bool,
    background: bool,
}

const fn sc(
    name: &'static str,
    gauge_type: GaugeType,
    radius: u32,
    value: f32,
    extra_zone: bool,
    background: bool,
) -> Scenario {
    Scenario {
        name,
        gauge_type,
        radius,
        value,
        extra_zone,
        background,
    }
}

use GaugeType::{FullCircle, Semicircle, ThreeQuarter};

const SCENARIOS: [Scenario; 12] = [
    sc("semi_min_r40", Semicircle, 40, 0.0, false, false),
    sc("semi_mid_bg_r40", Semicircle, 40, 50.0, false, true),
    sc("semi_mid_zone_r40", Semicircle, 40, 50.0, true, false),
    sc(
        "threeq_max_bg_zone_r40",
        ThreeQuarter,
        40,
        100.0,
        true,
        true,
    ),
    sc("full_mid_r40", FullCircle, 40, 50.0, false, false),
    sc("full_max_bg_r40", FullCircle, 40, 100.0, false, true),
    sc("semi_min_r24", Semicircle, 24, 0.0, false, false),
    sc("semi_mid_bg_r24", Semicircle, 24, 50.0, false, true),
    sc("semi_mid_zone_r24", Semicircle, 24, 50.0, true, false),
    sc(
        "threeq_max_bg_zone_r24",
        ThreeQuarter,
        24,
        100.0,
        true,
        true,
    ),
    sc("full_mid_r24", FullCircle, 24, 50.0, false, false),
    sc("full_max_bg_r24", FullCircle, 24, 100.0, false, true),
];

fn count(s: &Scenario) -> Counts {
    let mut b = GaugeChart::<Rgb565>::builder()
        .gauge_type(s.gauge_type)
        .radius(s.radius)
        .needle_style(NeedleShape::Arrow, Rgb565::BLUE, 0.8, 2);
    if s.extra_zone {
        b = b.add_threshold_zone(10.0, 40.0, Rgb565::CYAN);
    }
    let chart = b.build().unwrap();
    let mut config = ChartConfig::default();
    if s.background {
        config.background_color = Some(Rgb565::WHITE);
    }
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, s.value)).unwrap();
    let mut t = CountingTarget {
        counts: Counts::default(),
    };
    chart
        .draw(
            &data,
            &config,
            Rectangle::new(Point::zero(), Size::new(W, H)),
            &mut t,
        )
        .unwrap();
    t.counts
}

/// (name, [draw_iter calls, draw_iter px, fill_contiguous calls, px, fill_solid calls, px])
type Table = [(&'static str, [usize; 6]); 12];

#[cfg(feature = "floating-point")]
const PINNED: Table = FP;
#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
const PINNED: Table = LIBM;
#[cfg(all(
    not(any(feature = "floating-point", feature = "libm-math")),
    feature = "fixed-point"
))]
const PINNED: Table = FIXED;
#[cfg(all(
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    )),
    feature = "cordic-math"
))]
const PINNED: Table = CORDIC;
#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math"
)))]
const PINNED: Table = INTEGER;

const FP: Table = [
    ("semi_min_r40", [0, 0, 0, 0, 189, 1201]),
    ("semi_mid_bg_r40", [0, 0, 0, 0, 142, 13489]),
    ("semi_mid_zone_r40", [0, 0, 0, 0, 146, 1201]),
    ("threeq_max_bg_zone_r40", [0, 0, 0, 0, 203, 13972]),
    ("full_mid_r40", [0, 0, 0, 0, 266, 2206]),
    ("full_max_bg_r40", [0, 0, 0, 0, 219, 14494]),
    ("semi_min_r24", [0, 0, 0, 0, 131, 765]),
    ("semi_mid_bg_r24", [0, 0, 0, 0, 110, 13053]),
    ("semi_mid_zone_r24", [0, 0, 0, 0, 114, 765]),
    ("threeq_max_bg_zone_r24", [0, 0, 0, 0, 143, 13338]),
    ("full_mid_r24", [0, 0, 0, 0, 176, 1360]),
    ("full_max_bg_r24", [0, 0, 0, 0, 155, 13648]),
];

const LIBM: Table = [
    ("semi_min_r40", [0, 0, 0, 0, 189, 1201]),
    ("semi_mid_bg_r40", [0, 0, 0, 0, 142, 13489]),
    ("semi_mid_zone_r40", [0, 0, 0, 0, 146, 1201]),
    ("threeq_max_bg_zone_r40", [0, 0, 0, 0, 203, 13972]),
    ("full_mid_r40", [0, 0, 0, 0, 266, 2206]),
    ("full_max_bg_r40", [0, 0, 0, 0, 219, 14494]),
    ("semi_min_r24", [0, 0, 0, 0, 131, 765]),
    ("semi_mid_bg_r24", [0, 0, 0, 0, 110, 13053]),
    ("semi_mid_zone_r24", [0, 0, 0, 0, 114, 765]),
    ("threeq_max_bg_zone_r24", [0, 0, 0, 0, 143, 13338]),
    ("full_mid_r24", [0, 0, 0, 0, 176, 1360]),
    ("full_max_bg_r24", [0, 0, 0, 0, 155, 13648]),
];

const FIXED: Table = [
    ("semi_min_r40", [0, 0, 0, 0, 187, 1199]),
    ("semi_mid_bg_r40", [0, 0, 0, 0, 142, 13487]),
    ("semi_mid_zone_r40", [0, 0, 0, 0, 146, 1199]),
    ("threeq_max_bg_zone_r40", [0, 0, 0, 0, 201, 13966]),
    ("full_mid_r40", [0, 0, 0, 0, 264, 2204]),
    ("full_max_bg_r40", [0, 0, 0, 0, 219, 14492]),
    ("semi_min_r24", [0, 0, 0, 0, 131, 763]),
    ("semi_mid_bg_r24", [0, 0, 0, 0, 112, 13051]),
    ("semi_mid_zone_r24", [0, 0, 0, 0, 115, 763]),
    ("threeq_max_bg_zone_r24", [0, 0, 0, 0, 141, 13333]),
    ("full_mid_r24", [0, 0, 0, 0, 174, 1358]),
    ("full_max_bg_r24", [0, 0, 0, 0, 155, 13646]),
];

const CORDIC: Table = [
    ("semi_min_r40", [0, 0, 0, 0, 187, 1199]),
    ("semi_mid_bg_r40", [0, 0, 0, 0, 142, 13487]),
    ("semi_mid_zone_r40", [0, 0, 0, 0, 146, 1199]),
    ("threeq_max_bg_zone_r40", [0, 0, 0, 0, 203, 13966]),
    ("full_mid_r40", [0, 0, 0, 0, 264, 2204]),
    ("full_max_bg_r40", [0, 0, 0, 0, 219, 14492]),
    ("semi_min_r24", [0, 0, 0, 0, 129, 763]),
    ("semi_mid_bg_r24", [0, 0, 0, 0, 110, 13051]),
    ("semi_mid_zone_r24", [0, 0, 0, 0, 114, 763]),
    ("threeq_max_bg_zone_r24", [0, 0, 0, 0, 143, 13333]),
    ("full_mid_r24", [0, 0, 0, 0, 174, 1358]),
    ("full_max_bg_r24", [0, 0, 0, 0, 155, 13646]),
];

const INTEGER: Table = [
    ("semi_min_r40", [0, 0, 0, 0, 189, 1201]),
    ("semi_mid_bg_r40", [0, 0, 0, 0, 142, 13489]),
    ("semi_mid_zone_r40", [0, 0, 0, 0, 146, 1201]),
    ("threeq_max_bg_zone_r40", [0, 0, 0, 0, 203, 13972]),
    ("full_mid_r40", [0, 0, 0, 0, 266, 2206]),
    ("full_max_bg_r40", [0, 0, 0, 0, 219, 14494]),
    ("semi_min_r24", [0, 0, 0, 0, 131, 765]),
    ("semi_mid_bg_r24", [0, 0, 0, 0, 110, 13053]),
    ("semi_mid_zone_r24", [0, 0, 0, 0, 114, 765]),
    ("threeq_max_bg_zone_r24", [0, 0, 0, 0, 143, 13338]),
    ("full_mid_r24", [0, 0, 0, 0, 176, 1360]),
    ("full_max_bg_r24", [0, 0, 0, 0, 155, 13648]),
];

#[test]
fn gauge_arcs_and_zones_avoid_draw_iter_on_every_backend() {
    for s in &SCENARIOS {
        let c = count(s);
        assert_eq!(c.draw_iter_calls, 0, "{}", s.name);
        assert_eq!(c.draw_iter_pixels, 0, "{}", s.name);
        assert_eq!(c.fill_contiguous_calls, 0, "{}", s.name);
        // Spans, not single pixels: at least one call per arc row, and more
        // than one pixel per call on average.
        assert!(c.fill_solid_calls > 2 * s.radius as usize, "{}", s.name);
        assert!(c.fill_solid_pixels > c.fill_solid_calls, "{}", s.name);
    }
}

#[test]
fn gauge_draw_calls_are_pinned_per_backend() {
    let mut bad = false;
    for (s, &(name, want)) in SCENARIOS.iter().zip(PINNED.iter()) {
        assert_eq!(s.name, name);
        let c = count(s);
        eprintln!("    (\"{}\", {:?}),", s.name, c.tuple());
        bad |= c.tuple() != want;
    }
    assert!(!bad, "counts differ from pinned values");
}
