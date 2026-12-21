//! Gauge draw-call counts under every math backend.
//!
//! This file runs the gauge fixtures of `gauge_draw_calls.rs` — at two radii,
//! with and without threshold zones and a background fill — under whichever
//! backend is active and checks two things:
//!
//!   * nothing reaches `draw_iter`; the background arc, threshold zones and
//!     needle all go through `fill_solid` and `fill_contiguous` runs;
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
    ("semi_min_r40", [0, 0, 10, 110, 185, 1139]),
    ("semi_mid_bg_r40", [0, 0, 10, 110, 138, 13427]),
    ("semi_mid_zone_r40", [0, 0, 15, 229, 133, 1020]),
    ("threeq_max_bg_zone_r40", [0, 0, 51, 852, 180, 13561]),
    ("full_mid_r40", [0, 0, 54, 984, 225, 1599]),
    ("full_max_bg_r40", [0, 0, 54, 984, 178, 13887]),
    ("semi_min_r24", [0, 0, 10, 89, 109, 635]),
    ("semi_mid_bg_r24", [0, 0, 10, 89, 88, 12923]),
    ("semi_mid_zone_r24", [0, 0, 13, 151, 86, 579]),
    ("threeq_max_bg_zone_r24", [0, 0, 49, 688, 120, 12878]),
    ("full_mid_r24", [0, 0, 61, 893, 132, 679]),
    ("full_max_bg_r24", [0, 0, 61, 893, 111, 12967]),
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
    ("semi_min_r40", [0, 0, 9, 95, 187, 1153]),
    ("semi_mid_bg_r40", [0, 0, 9, 95, 140, 13441]),
    ("semi_mid_zone_r40", [0, 0, 15, 223, 134, 1025]),
    ("threeq_max_bg_zone_r40", [0, 0, 44, 746, 185, 13614]),
    ("full_mid_r40", [0, 0, 56, 955, 227, 1641]),
    ("full_max_bg_r40", [0, 0, 56, 955, 180, 13929]),
    ("semi_min_r24", [0, 0, 12, 117, 112, 614]),
    ("semi_mid_bg_r24", [0, 0, 12, 117, 91, 12902]),
    ("semi_mid_zone_r24", [0, 0, 14, 161, 90, 576]),
    ("threeq_max_bg_zone_r24", [0, 0, 48, 679, 121, 12887]),
    ("full_mid_r24", [0, 0, 63, 902, 134, 698]),
    ("full_max_bg_r24", [0, 0, 63, 902, 113, 12986]),
];

#[cfg(all(
    not(any(feature = "floating-point", feature = "libm-math")),
    feature = "fixed-point"
))]
const FIXED: Table = [
    ("semi_min_r40", [0, 0, 8, 84, 172, 1155]),
    ("semi_mid_bg_r40", [0, 0, 8, 84, 127, 13443]),
    ("semi_mid_zone_r40", [0, 0, 13, 202, 122, 1037]),
    ("threeq_max_bg_zone_r40", [0, 0, 37, 655, 167, 13592]),
    ("full_mid_r40", [0, 0, 42, 920, 198, 1500]),
    ("full_max_bg_r40", [0, 0, 42, 920, 153, 13788]),
    ("semi_min_r24", [0, 0, 10, 98, 108, 643]),
    ("semi_mid_bg_r24", [0, 0, 10, 98, 89, 12931]),
    ("semi_mid_zone_r24", [0, 0, 12, 162, 88, 586]),
    ("threeq_max_bg_zone_r24", [0, 0, 45, 754, 111, 12897]),
    ("full_mid_r24", [0, 0, 54, 878, 112, 653]),
    ("full_max_bg_r24", [0, 0, 54, 878, 93, 12941]),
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
    ("semi_min_r40", [0, 0, 8, 82, 177, 1156]),
    ("semi_mid_bg_r40", [0, 0, 8, 82, 132, 13444]),
    ("semi_mid_zone_r40", [0, 0, 13, 200, 127, 1038]),
    ("threeq_max_bg_zone_r40", [0, 0, 38, 760, 173, 13570]),
    ("full_mid_r40", [0, 0, 43, 948, 207, 1582]),
    ("full_max_bg_r40", [0, 0, 43, 948, 162, 13870]),
    ("semi_min_r24", [0, 0, 10, 91, 107, 641]),
    ("semi_mid_bg_r24", [0, 0, 10, 91, 88, 12929]),
    ("semi_mid_zone_r24", [0, 0, 12, 155, 87, 584]),
    ("threeq_max_bg_zone_r24", [0, 0, 42, 730, 108, 12855]),
    ("full_mid_r24", [0, 0, 48, 792, 122, 717]),
    ("full_max_bg_r24", [0, 0, 48, 792, 103, 13005]),
];

/// `integer-math`. Not an outlier, and not an accident either: `gauge.rs`
/// deliberately bypasses [`crate::math::Math`]'s `sin`/`cos` under that backend
/// (the arc end points come from a correctly rounded `f32` sine and cosine and
/// the needle from `direction`, because `Number` is an `i32` scaled by 1000
/// there), so the arcs and the zones are those of `libm-math`, pixel for
/// pixel, and so are the counts.
#[cfg(all(
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    )),
    feature = "integer-math"
))]
const INTEGER: Table = [
    ("semi_min_r40", [0, 0, 9, 95, 187, 1153]),
    ("semi_mid_bg_r40", [0, 0, 9, 95, 140, 13441]),
    ("semi_mid_zone_r40", [0, 0, 15, 223, 134, 1025]),
    ("threeq_max_bg_zone_r40", [0, 0, 44, 746, 185, 13614]),
    ("full_mid_r40", [0, 0, 56, 955, 227, 1641]),
    ("full_max_bg_r40", [0, 0, 56, 955, 180, 13929]),
    ("semi_min_r24", [0, 0, 12, 117, 112, 614]),
    ("semi_mid_bg_r24", [0, 0, 12, 117, 91, 12902]),
    ("semi_mid_zone_r24", [0, 0, 14, 161, 90, 576]),
    ("threeq_max_bg_zone_r24", [0, 0, 48, 679, 121, 12887]),
    ("full_mid_r24", [0, 0, 63, 902, 134, 698]),
    ("full_max_bg_r24", [0, 0, 63, 902, 113, 12986]),
];

/// No math backend at all: `Number` is `f32` on the fallback math path, whose
/// sine and cosine are constants. The arcs are then the exact ring in
/// `fill_solid` row spans (the line segments of 0.4.0 all collapsed onto one
/// point there). Still spans, never per-pixel.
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
/// before the test calls it an outlier. The backends round the arc end points
/// differently, which moves the edges of the line segments and with them the
/// number of runs: observed worst cases are 5 calls under `libm-math` and
/// `integer-math`, 29 under `cordic-math`, 39 under `fixed-point` and 57
/// without a backend (which draws the exact ring instead), out of 98..283.
/// A per-pixel fallback would be thousands of calls.
const MAX_CALL_DRIFT: usize = 64;

/// The radius-40 scenarios' counts as published in `gauge_draw_calls.rs`'s
/// `PINNED` table, keyed by that file's names. Kept here as literals rather
/// than imported (integration tests cannot share code) so the two files cannot
/// drift apart unnoticed.
#[cfg(feature = "floating-point")]
const GAUGE_DRAW_CALLS: [(&str, &str, [usize; 6]); 5] = [
    ("semi_min", "semi_min_r40", [0, 0, 10, 110, 185, 1139]),
    (
        "semi_mid_bg",
        "semi_mid_bg_r40",
        [0, 0, 10, 110, 138, 13427],
    ),
    (
        "semi_mid_extra_zone",
        "semi_mid_zone_r40",
        [0, 0, 15, 229, 133, 1020],
    ),
    (
        "threeq_max_bg_extra",
        "threeq_max_bg_zone_r40",
        [0, 0, 51, 852, 180, 13561],
    ),
    ("full_mid", "full_mid_r40", [0, 0, 54, 984, 225, 1599]),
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
        // Runs, not single pixels: about one call per arc row (fewer where
        // equal runs on consecutive rows are one rectangle), and several
        // pixels per call on average.
        let fills = c.fill_solid_calls + c.fill_contiguous_calls;
        assert!(fills > s.radius as usize, "{}", s.name);
        assert!(
            c.fill_solid_pixels + c.fill_contiguous_pixels > 3 * fills,
            "{}",
            s.name
        );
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
