//! Draw-call counts for gauge charts, for the same scenarios as
//! `gauge_render_baseline.rs`. Run with `--nocapture` to print them.
//!
//! The background arc and threshold zones are the thick line segments of
//! 0.4.0, written as runs: `fill_solid` for a run of one colour,
//! `fill_contiguous` for touching runs of several colours, either one or
//! more rows tall. The needle strokes are the pixels of thick `Line`s,
//! written as `fill_solid` rectangles (a run with the same columns on
//! consecutive rows is one rectangle), and the hub's rows as one rectangle
//! per row width, so nothing uses `draw_iter`.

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

/// Pinned counts. The backends round the arc and needle geometry slightly
/// differently, so each has its own table; libm-math and integer-math agree.
/// The active backend follows the crate's precedence (floating-point >
/// libm-math > fixed-point > cordic-math > integer-math).
/// (name, [draw_iter calls, draw_iter px, fill_contiguous calls, px, fill_solid calls, px])
#[cfg(feature = "floating-point")]
const PINNED: [(&str, [usize; 6]); 12] = [
    ("semi_min", [0, 0, 10, 110, 102, 1191]),
    ("semi_mid", [0, 0, 10, 110, 106, 1191]),
    ("semi_max", [0, 0, 10, 110, 102, 1191]),
    ("semi_mid_bg", [0, 0, 10, 110, 107, 13479]),
    ("semi_mid_extra_zone", [0, 0, 15, 229, 102, 1072]),
    ("semi_mid_line_needle", [0, 0, 10, 110, 97, 1171]),
    ("threeq_min", [0, 0, 47, 753, 116, 1274]),
    ("threeq_mid", [0, 0, 47, 753, 100, 1291]),
    ("threeq_max_bg_extra", [0, 0, 51, 852, 131, 13617]),
    ("full_min", [0, 0, 54, 984, 143, 1651]),
    ("full_mid", [0, 0, 54, 984, 140, 1651]),
    ("full_max_bg", [0, 0, 54, 984, 144, 13939]),
];

/// (name, [draw_iter calls, draw_iter px, fill_contiguous calls, px, fill_solid calls, px])
#[cfg(all(
    not(feature = "floating-point"),
    any(
        feature = "libm-math",
        not(any(feature = "fixed-point", feature = "cordic-math"))
    )
))]
const PINNED: [(&str, [usize; 6]); 12] = [
    ("semi_min", [0, 0, 9, 95, 104, 1205]),
    ("semi_mid", [0, 0, 9, 95, 108, 1205]),
    ("semi_max", [0, 0, 9, 95, 104, 1205]),
    ("semi_mid_bg", [0, 0, 9, 95, 109, 13493]),
    ("semi_mid_extra_zone", [0, 0, 15, 223, 103, 1077]),
    ("semi_mid_line_needle", [0, 0, 9, 95, 99, 1185]),
    ("threeq_min", [0, 0, 42, 673, 122, 1315]),
    ("threeq_mid", [0, 0, 42, 673, 106, 1332]),
    ("threeq_max_bg_extra", [0, 0, 44, 746, 136, 13670]),
    ("full_min", [0, 0, 56, 955, 145, 1693]),
    ("full_mid", [0, 0, 56, 955, 142, 1693]),
    ("full_max_bg", [0, 0, 56, 955, 146, 13981]),
];

/// (name, [draw_iter calls, draw_iter px, fill_contiguous calls, px, fill_solid calls, px])
#[cfg(all(
    feature = "fixed-point",
    not(feature = "floating-point"),
    not(feature = "libm-math")
))]
const PINNED: [(&str, [usize; 6]); 12] = [
    ("semi_min", [0, 0, 8, 82, 105, 1216]),
    ("semi_mid", [0, 0, 8, 82, 109, 1216]),
    ("semi_max", [0, 0, 8, 82, 105, 1216]),
    ("semi_mid_bg", [0, 0, 8, 82, 110, 13504]),
    ("semi_mid_extra_zone", [0, 0, 13, 202, 105, 1096]),
    ("semi_mid_line_needle", [0, 0, 8, 82, 100, 1196]),
    ("threeq_min", [0, 0, 39, 539, 124, 1407]),
    ("threeq_mid", [0, 0, 39, 539, 108, 1424]),
    ("threeq_max_bg_extra", [0, 0, 43, 700, 135, 13644]),
    ("full_min", [0, 0, 55, 944, 147, 1703]),
    ("full_mid", [0, 0, 55, 944, 144, 1703]),
    ("full_max_bg", [0, 0, 55, 944, 148, 13991]),
];

/// (name, [draw_iter calls, draw_iter px, fill_contiguous calls, px, fill_solid calls, px])
#[cfg(all(
    feature = "cordic-math",
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point")
))]
const PINNED: [(&str, [usize; 6]); 12] = [
    ("semi_min", [0, 0, 8, 82, 95, 1208]),
    ("semi_mid", [0, 0, 8, 82, 96, 1208]),
    ("semi_max", [0, 0, 8, 82, 95, 1208]),
    ("semi_mid_bg", [0, 0, 8, 82, 97, 13496]),
    ("semi_mid_extra_zone", [0, 0, 13, 200, 92, 1090]),
    ("semi_mid_line_needle", [0, 0, 8, 82, 90, 1188]),
    ("threeq_min", [0, 0, 35, 628, 114, 1394]),
    ("threeq_mid", [0, 0, 35, 628, 95, 1409]),
    ("threeq_max_bg_extra", [0, 0, 38, 760, 123, 13626]),
    ("full_min", [0, 0, 43, 948, 125, 1634]),
    ("full_mid", [0, 0, 43, 948, 125, 1634]),
    ("full_max_bg", [0, 0, 43, 948, 126, 13922]),
];

/// The counts of 0.4.0 (pinned in 967579d under `floating-point`), when every
/// arc segment and needle stroke was one `draw_iter` call of a thick `Line`:
/// (name, draw_iter calls, draw_iter pixels, fill_solid calls). The other
/// backends differ by a few pixels.
const BEFORE_SPANS: [(&str, usize, usize, usize); 12] = [
    ("semi_min", 123, 3226, 10),
    ("semi_mid", 123, 3226, 10),
    ("semi_max", 123, 3226, 10),
    ("semi_mid_bg", 123, 3226, 11),
    ("semi_mid_extra_zone", 141, 3706, 10),
    ("semi_mid_line_needle", 121, 3194, 10),
    ("threeq_min", 153, 4385, 10),
    ("threeq_mid", 153, 4406, 10),
    ("threeq_max_bg_extra", 180, 5085, 11),
    ("full_min", 183, 5706, 10),
    ("full_mid", 183, 5706, 10),
    ("full_max_bg", 183, 5706, 11),
];

/// Window set-ups (single-pixel `draw_iter` writes plus fill calls) are at
/// most a tenth of those of 0.4.0.
#[test]
fn gauge_spans_need_fewer_writes() {
    for (s, &(name, calls, pixels, fills)) in SCENARIOS.iter().zip(BEFORE_SPANS.iter()) {
        assert_eq!(s.name, name);
        let c = count(s);
        let writes = c.draw_iter_pixels + c.fill_contiguous_calls + c.fill_solid_calls;
        let before = pixels + fills;
        eprintln!(
            "{name}: before {} calls, {before} writes; after {} calls, {writes} writes",
            calls + fills,
            c.total_calls()
        );
        assert!(
            writes * 10 <= before,
            "{name}: {writes} writes, not a tenth of {before}"
        );
    }
}

#[test]
fn gauge_arcs_use_fills_not_draw_iter() {
    for s in &SCENARIOS {
        let c = count(s);
        // The needle strokes and the hub are rectangles too.
        assert_eq!(c.draw_iter_calls, 0, "{}", s.name);
        // Arcs are runs along a row, some of them several rows tall: on
        // average well more than one pixel per call.
        let fills = c.fill_solid_calls + c.fill_contiguous_calls;
        assert!(fills > 44, "{}", s.name);
        assert!(
            c.fill_solid_pixels + c.fill_contiguous_pixels > 5 * fills,
            "{}",
            s.name
        );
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
