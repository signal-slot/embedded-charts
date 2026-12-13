//! Draw-call counts for gauge charts, for the same scenarios as
//! `gauge_render_baseline.rs`. Run with `--nocapture` to print them.
//!
//! The background arc and threshold zones are drawn as height-1 `fill_solid`
//! row spans; only the needle (one thick `Line` per stroke) uses `draw_iter`.

#![cfg(all(feature = "gauge", feature = "floating-point"))]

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
    value: f32,
    extra_zone: bool,
    background: bool,
    shape: NeedleShape,
}

const fn sc(
    name: &'static str,
    gauge_type: GaugeType,
    value: f32,
    extra_zone: bool,
    background: bool,
    shape: NeedleShape,
) -> Scenario {
    Scenario {
        name,
        gauge_type,
        value,
        extra_zone,
        background,
        shape,
    }
}

use GaugeType::{FullCircle, Semicircle, ThreeQuarter};
use NeedleShape::{Arrow, Line};

const SCENARIOS: [Scenario; 12] = [
    sc("semi_min", Semicircle, 0.0, false, false, Arrow),
    sc("semi_mid", Semicircle, 50.0, false, false, Arrow),
    sc("semi_max", Semicircle, 100.0, false, false, Arrow),
    sc("semi_mid_bg", Semicircle, 50.0, false, true, Arrow),
    sc("semi_mid_extra_zone", Semicircle, 50.0, true, false, Arrow),
    sc("semi_mid_line_needle", Semicircle, 50.0, false, false, Line),
    sc("threeq_min", ThreeQuarter, 0.0, false, false, Arrow),
    sc("threeq_mid", ThreeQuarter, 50.0, false, false, Arrow),
    sc(
        "threeq_max_bg_extra",
        ThreeQuarter,
        100.0,
        true,
        true,
        Arrow,
    ),
    sc("full_min", FullCircle, 0.0, false, false, Arrow),
    sc("full_mid", FullCircle, 50.0, false, false, Arrow),
    sc("full_max_bg", FullCircle, 100.0, false, true, Arrow),
];

fn count(s: &Scenario) -> Counts {
    let mut b = GaugeChart::<Rgb565>::builder()
        .gauge_type(s.gauge_type)
        .radius(40)
        .needle_style(s.shape, Rgb565::BLUE, 0.8, 2);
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
const PINNED: [(&str, [usize; 6]); 12] = [
    ("semi_min", [3, 98, 0, 0, 107, 1103]),
    ("semi_mid", [3, 98, 0, 0, 107, 1103]),
    ("semi_max", [3, 98, 0, 0, 107, 1103]),
    ("semi_mid_bg", [3, 98, 0, 0, 108, 13391]),
    ("semi_mid_extra_zone", [3, 98, 0, 0, 112, 1103]),
    ("semi_mid_line_needle", [1, 66, 0, 0, 107, 1103]),
    ("threeq_min", [3, 77, 0, 0, 131, 1607]),
    ("threeq_mid", [3, 98, 0, 0, 131, 1607]),
    ("threeq_max_bg_extra", [3, 77, 0, 0, 136, 13895]),
    ("full_min", [3, 98, 0, 0, 184, 2108]),
    ("full_mid", [3, 98, 0, 0, 184, 2108]),
    ("full_max_bg", [3, 98, 0, 0, 185, 14396]),
];

/// Total draw calls of the per-segment `Line` drawing these counts replace
/// (60 thick lines for the background arc, one per 3 degrees of each zone,
/// plus the needle and hub), per scenario.
const BEFORE_TOTAL_CALLS: [(&str, usize); 12] = [
    ("semi_min", 133),
    ("semi_mid", 133),
    ("semi_max", 133),
    ("semi_mid_bg", 134),
    ("semi_mid_extra_zone", 151),
    ("semi_mid_line_needle", 131),
    ("threeq_min", 163),
    ("threeq_mid", 163),
    ("threeq_max_bg_extra", 191),
    ("full_min", 193),
    ("full_mid", 193),
    ("full_max_bg", 194),
];

#[test]
fn gauge_draws_fewer_calls_than_before() {
    for (s, &(name, before)) in SCENARIOS.iter().zip(BEFORE_TOTAL_CALLS.iter()) {
        assert_eq!(s.name, name);
        let c = count(s);
        assert!(
            c.total_calls() < before,
            "{name}: {} calls, not fewer than {before}",
            c.total_calls()
        );
    }
}

#[test]
fn gauge_arcs_use_fill_solid_not_draw_iter() {
    for s in &SCENARIOS {
        let c = count(s);
        // Only the needle strokes: the shaft, plus two head strokes for an
        // arrow.
        let needle_strokes = if matches!(s.shape, Line) { 1 } else { 3 };
        assert_eq!(c.draw_iter_calls, needle_strokes, "{}", s.name);
        assert_eq!(c.fill_contiguous_calls, 0, "{}", s.name);
        // Arcs are many spans of a row each: on average more than one pixel
        // per call, and at least one call per arc row (radius 40 + 4).
        assert!(c.fill_solid_calls > 88, "{}", s.name);
        assert!(c.fill_solid_pixels > 5 * c.fill_solid_calls, "{}", s.name);
    }
}

#[test]
fn gauge_draw_calls_are_pinned() {
    assert_eq!(SCENARIOS.len(), PINNED.len());
    let mut bad = false;
    for (s, &(name, want)) in SCENARIOS.iter().zip(PINNED.iter()) {
        assert_eq!(s.name, name);
        let c = count(s);
        eprintln!(
            "{}: total_calls={} draw_iter(calls={}, pixels={}) fill_contiguous(calls={}, pixels={}) fill_solid(calls={}, pixels={})  => (\"{}\", {:?}),",
            s.name,
            c.total_calls(),
            c.draw_iter_calls,
            c.draw_iter_pixels,
            c.fill_contiguous_calls,
            c.fill_contiguous_pixels,
            c.fill_solid_calls,
            c.fill_solid_pixels,
            s.name,
            c.tuple()
        );
        bad |= c.tuple() != want;
        let _ = name;
    }
    assert!(!bad, "counts differ from pinned values");
}
