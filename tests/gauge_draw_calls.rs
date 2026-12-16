//! Draw-call counts for gauge charts, for the same scenarios as
//! `gauge_render_baseline.rs`. Run with `--nocapture` to print them.
//!
//! The background arc and threshold zones are drawn as height-1 `fill_solid`
//! row spans. The needle strokes are thick `Line`s drawn through the gauge's
//! span wrapper, which writes each run of pixels along a row or column as one
//! `fill_solid`, so nothing uses `draw_iter`.

#![cfg(all(
    feature = "gauge",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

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

/// Pinned counts. The fixed-point and CORDIC backends round the needle and arc
/// geometry slightly differently, so each has its own table; floating-point,
/// libm-math and integer-math agree. The active backend follows the crate's
/// precedence (floating-point > libm-math > fixed-point > cordic-math).
/// (name, [draw_iter calls, draw_iter px, fill_contiguous calls, px, fill_solid calls, px])
#[cfg(all(
    feature = "fixed-point",
    not(feature = "floating-point"),
    not(feature = "libm-math")
))]
const PINNED: [(&str, [usize; 6]); 12] = [
    ("semi_min", [0, 0, 0, 0, 187, 1199]),
    ("semi_mid", [0, 0, 0, 0, 141, 1199]),
    ("semi_max", [0, 0, 0, 0, 145, 1199]),
    ("semi_mid_bg", [0, 0, 0, 0, 142, 13487]),
    ("semi_mid_extra_zone", [0, 0, 0, 0, 146, 1199]),
    ("semi_mid_line_needle", [0, 0, 0, 0, 109, 1167]),
    ("threeq_min", [0, 0, 0, 0, 186, 1678]),
    ("threeq_mid", [0, 0, 0, 0, 165, 1697]),
    ("threeq_max_bg_extra", [0, 0, 0, 0, 201, 13966]),
    ("full_min", [0, 0, 0, 0, 218, 2204]),
    ("full_mid", [0, 0, 0, 0, 264, 2204]),
    ("full_max_bg", [0, 0, 0, 0, 219, 14492]),
];

/// (name, [draw_iter calls, draw_iter px, fill_contiguous calls, px, fill_solid calls, px])
#[cfg(all(
    feature = "cordic-math",
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point")
))]
const PINNED: [(&str, [usize; 6]); 12] = [
    ("semi_min", [0, 0, 0, 0, 187, 1199]),
    ("semi_mid", [0, 0, 0, 0, 141, 1199]),
    ("semi_max", [0, 0, 0, 0, 141, 1199]),
    ("semi_mid_bg", [0, 0, 0, 0, 142, 13487]),
    ("semi_mid_extra_zone", [0, 0, 0, 0, 146, 1199]),
    ("semi_mid_line_needle", [0, 0, 0, 0, 109, 1167]),
    ("threeq_min", [0, 0, 0, 0, 188, 1678]),
    ("threeq_mid", [0, 0, 0, 0, 165, 1697]),
    ("threeq_max_bg_extra", [0, 0, 0, 0, 203, 13966]),
    ("full_min", [0, 0, 0, 0, 218, 2204]),
    ("full_mid", [0, 0, 0, 0, 264, 2204]),
    ("full_max_bg", [0, 0, 0, 0, 219, 14492]),
];

/// (name, [draw_iter calls, draw_iter px, fill_contiguous calls, px, fill_solid calls, px])
#[cfg(not(any(
    all(
        feature = "fixed-point",
        not(feature = "floating-point"),
        not(feature = "libm-math")
    ),
    all(
        feature = "cordic-math",
        not(feature = "floating-point"),
        not(feature = "libm-math"),
        not(feature = "fixed-point")
    )
)))]
const PINNED: [(&str, [usize; 6]); 12] = [
    ("semi_min", [0, 0, 0, 0, 189, 1201]),
    ("semi_mid", [0, 0, 0, 0, 141, 1201]),
    ("semi_max", [0, 0, 0, 0, 141, 1201]),
    ("semi_mid_bg", [0, 0, 0, 0, 142, 13489]),
    ("semi_mid_extra_zone", [0, 0, 0, 0, 146, 1201]),
    ("semi_mid_line_needle", [0, 0, 0, 0, 109, 1169]),
    ("threeq_min", [0, 0, 0, 0, 188, 1684]),
    ("threeq_mid", [0, 0, 0, 0, 165, 1705]),
    ("threeq_max_bg_extra", [0, 0, 0, 0, 203, 13972]),
    ("full_min", [0, 0, 0, 0, 218, 2206]),
    ("full_mid", [0, 0, 0, 0, 266, 2206]),
    ("full_max_bg", [0, 0, 0, 0, 219, 14494]),
];

/// Window set-ups (single-pixel `draw_iter` writes plus fill calls) before the
/// needle went through the span wrapper: the needle's pixels were one
/// `draw_iter` write each.
const BEFORE_NEEDLE_SPANS_WRITES: [(&str, usize); 12] = [
    ("semi_min", 98 + 107),
    ("semi_mid", 98 + 107),
    ("semi_max", 98 + 107),
    ("semi_mid_bg", 98 + 108),
    ("semi_mid_extra_zone", 98 + 112),
    ("semi_mid_line_needle", 66 + 107),
    ("threeq_min", 77 + 131),
    ("threeq_mid", 98 + 131),
    ("threeq_max_bg_extra", 77 + 136),
    ("full_min", 98 + 184),
    ("full_mid", 98 + 184),
    ("full_max_bg", 98 + 185),
];

#[test]
fn gauge_needle_spans_need_fewer_writes() {
    for (s, &(name, before)) in SCENARIOS.iter().zip(BEFORE_NEEDLE_SPANS_WRITES.iter()) {
        assert_eq!(s.name, name);
        let c = count(s);
        let writes = c.draw_iter_pixels + c.fill_contiguous_calls + c.fill_solid_calls;
        assert!(
            writes < before,
            "{name}: {writes} writes, not fewer than {before}"
        );
    }
}

#[test]
fn gauge_arcs_use_fill_solid_not_draw_iter() {
    for s in &SCENARIOS {
        let c = count(s);
        // The needle strokes go through the span wrapper too.
        assert_eq!(c.draw_iter_calls, 0, "{}", s.name);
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
    }
    assert!(!bad, "counts differ from pinned values");
}
