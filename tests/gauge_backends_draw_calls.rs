//! Gauge draw-call counts under every math backend.
//!
//! `gauge_draw_calls.rs` is gated on `feature = "floating-point"`, so it says
//! nothing about the other four backends. This file runs the same gauge
//! fixtures — at two radii, with and without threshold zones and a background
//! fill — under whichever backend is active and checks two things:
//!
//!   * nothing reaches `draw_iter` or `fill_contiguous`; the background arc,
//!     threshold zones and needle all go through `fill_solid` row spans;
//!   * the per-call and per-pixel counts match a table pinned for that
//!     backend, and stay close to the `floating-point` counts, so a backend
//!     cannot quietly fall back to per-pixel drawing.
//!
//! Exactly one backend is active at a time, chosen by cfg with the precedence
//! `floating-point > libm-math > fixed-point > cordic-math > integer-math`
//! (the same precedence as `gauge_backends_baseline.rs`). Run with
//! `--nocapture` to print the observed table.

#![cfg(feature = "gauge")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig},
        GaugeChart, GaugeType, NeedleShape,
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

/// The radius-40 half of these is exactly the fixture set `gauge_draw_calls.rs`
/// pins (same builder arguments: `NeedleShape::Arrow`, width 0.8, thickness 2,
/// `add_threshold_zone(10.0, 40.0, CYAN)`), under new names; the radius-24 half
/// repeats them small so the per-row span counts scale with the arc.
/// `radius40_matches_gauge_draw_calls` checks the overlap.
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

// ---- Observed counts, one table per active math backend ----

/// `floating-point` (micromath) counts. Always compiled in: it is also the
/// reference the other backends are bounded against.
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
#[cfg(all(
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    )),
    feature = "integer-math"
))]
const PINNED: Table = INTEGER;
#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
const PINNED: Table = NO_BACKEND;

#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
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

#[cfg(all(
    not(any(feature = "floating-point", feature = "libm-math")),
    feature = "fixed-point"
))]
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

#[cfg(all(
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    )),
    feature = "cordic-math"
))]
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

/// `integer-math`. Not an outlier, and not an accident either: `gauge.rs`
/// deliberately bypasses [`crate::math::Math`]'s `sin`/`cos` under that backend
/// (`octant_cos_sin` uses an `f32` Taylor polynomial and `polar` goes through
/// `direction`, because `Number` is an `i32` scaled by 1000 there), so the arc
/// and the zones land on exactly the same whole rows as `floating-point` does.
#[cfg(all(
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    )),
    feature = "integer-math"
))]
const INTEGER: Table = FP;

/// No math backend at all: `Number` is `f32` on the fallback math path, which
/// draws the arcs with noticeably fewer spans than `floating-point` (up to 51
/// calls fewer per scenario) and a few more pixels. Still spans, never
/// per-pixel.
#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
const NO_BACKEND: Table = [
    ("semi_min_r40", [0, 0, 0, 0, 138, 1214]),
    ("semi_mid_bg_r40", [0, 0, 0, 0, 139, 13502]),
    ("semi_mid_zone_r40", [0, 0, 0, 0, 138, 1214]),
    ("threeq_max_bg_zone_r40", [0, 0, 0, 0, 190, 14000]),
    ("full_mid_r40", [0, 0, 0, 0, 224, 2210]),
    ("full_max_bg_r40", [0, 0, 0, 0, 225, 14498]),
    ("semi_min_r24", [0, 0, 0, 0, 106, 778]),
    ("semi_mid_bg_r24", [0, 0, 0, 0, 107, 13066]),
    ("semi_mid_zone_r24", [0, 0, 0, 0, 106, 778]),
    ("threeq_max_bg_zone_r24", [0, 0, 0, 0, 142, 13359]),
    ("full_mid_r24", [0, 0, 0, 0, 160, 1364]),
    ("full_max_bg_r24", [0, 0, 0, 0, 161, 13652]),
];

/// How far a backend's per-scenario call count may drift from `floating-point`
/// before the test calls it an outlier. Observed spread is a handful of spans
/// out of 110..270, so a few per cent is generous without admitting a
/// per-pixel fallback (which would be thousands of calls).
///
/// The no-backend fallback is coarser (observed worst case 51 calls), so it
/// gets a wider bound; still far below a per-pixel fallback.
#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
const MAX_CALL_DRIFT: usize = 64;
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
const MAX_CALL_DRIFT: usize = 16;

/// The radius-40 scenarios' counts as published in `gauge_draw_calls.rs`'s
/// `PINNED` table, keyed by that file's names. Kept here as literals rather
/// than imported (integration tests cannot share code) so the two files cannot
/// drift apart unnoticed.
#[cfg(feature = "floating-point")]
const GAUGE_DRAW_CALLS: [(&str, &str, [usize; 6]); 5] = [
    ("semi_min", "semi_min_r40", [0, 0, 0, 0, 189, 1201]),
    ("semi_mid_bg", "semi_mid_bg_r40", [0, 0, 0, 0, 142, 13489]),
    (
        "semi_mid_extra_zone",
        "semi_mid_zone_r40",
        [0, 0, 0, 0, 146, 1201],
    ),
    (
        "threeq_max_bg_extra",
        "threeq_max_bg_zone_r40",
        [0, 0, 0, 0, 203, 13972],
    ),
    ("full_mid", "full_mid_r40", [0, 0, 0, 0, 266, 2206]),
];

/// The five shared fixtures must give the counts `gauge_draw_calls.rs` records,
/// so this file's `floating-point` column stays the same measurement.
#[cfg(feature = "floating-point")]
#[test]
fn radius40_matches_gauge_draw_calls() {
    for &(theirs, mine, want) in &GAUGE_DRAW_CALLS {
        let s = SCENARIOS
            .iter()
            .find(|s| s.name == mine)
            .unwrap_or_else(|| panic!("no scenario named {mine}"));
        let got = count(s).tuple();
        assert_eq!(got, want, "{theirs} / {mine}");
    }
}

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

/// Guards against a backend that the pinned table above would have to record
/// as a per-pixel fallback. The pins are the exact numbers; this states *why*
/// they are acceptable, and fails loudly if a future change makes one backend
/// diverge far from `floating-point` without anyone updating the table.
#[test]
fn no_backend_diverges_from_floating_point() {
    for (s, &(_, fp)) in SCENARIOS.iter().zip(FP.iter()) {
        let c = count(s);
        let want = fp[0] + fp[2] + fp[4];
        let drift = c.total_calls().abs_diff(want);
        assert!(
            drift <= MAX_CALL_DRIFT,
            "{}: {} calls, floating-point has {}",
            s.name,
            c.total_calls(),
            want
        );
    }
}
