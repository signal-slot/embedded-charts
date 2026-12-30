//! Draw-call counts of the chart types the board scenarios do not cover:
//! gauge, scatter, stacked bars/lines, curve, heatmap, box plot, error bars,
//! legend, line+axes+grid+legend and a two-panel dashboard layout.
//!
//! On a panel without a frame buffer every DrawTarget call costs a window
//! set-up, so the number of calls matters as much as the number of pixels.
//! `draw_iter` is the per-pixel path (the cost that made pie slow), so its
//! pixel count and its 1-pixel calls are reported separately. Run with
//! `--nocapture` for the table.
//!
//! Each test asserts only what is true today: an upper bound equal to the
//! current total calls and current `draw_iter` pixels, so later fixes can
//! lower the bounds. The bounds were measured with the floating-point backend,
//! so every test is gated on that feature.

#![cfg(feature = "floating-point")]
#![allow(dead_code, unused_imports)]

use embedded_charts::{
    chart::traits::{Chart, ChartBuilder, ChartConfig},
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

/// Counts calls; draws nothing.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    /// `draw_iter` calls that carried exactly one pixel.
    draw_iter_single_calls: usize,
    fill_contiguous_calls: usize,
    fill_contiguous_pixels: usize,
    fill_solid_calls: usize,
    fill_solid_pixels: usize,
}

impl Counts {
    fn total_calls(&self) -> usize {
        self.draw_iter_calls + self.fill_contiguous_calls + self.fill_solid_calls
    }
}

struct CountingTarget<C> {
    size: Size,
    counts: Counts,
    _c: core::marker::PhantomData<C>,
}

impl<C> CountingTarget<C> {
    fn new(w: u32, h: u32) -> Self {
        Self {
            size: Size::new(w, h),
            counts: Counts::default(),
            _c: core::marker::PhantomData,
        }
    }
}

impl<C> OriginDimensions for CountingTarget<C> {
    fn size(&self) -> Size {
        self.size
    }
}

impl<C: PixelColor> DrawTarget for CountingTarget<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        let n = pixels.into_iter().count();
        self.counts.draw_iter_calls += 1;
        self.counts.draw_iter_pixels += n;
        if n == 1 {
            self.counts.draw_iter_single_calls += 1;
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_contiguous_calls += 1;
        self.counts.fill_contiguous_pixels += colors
            .into_iter()
            .count()
            .min((area.size.width * area.size.height) as usize);
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: C) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_solid_calls += 1;
        self.counts.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

fn report(name: &str, c: &Counts) {
    eprintln!(
        "{name}: total_calls={} draw_iter(calls={}, pixels={}, single_px_calls={}) fill_contiguous(calls={}, pixels={}) fill_solid(calls={}, pixels={})",
        c.total_calls(),
        c.draw_iter_calls,
        c.draw_iter_pixels,
        c.draw_iter_single_calls,
        c.fill_contiguous_calls,
        c.fill_contiguous_pixels,
        c.fill_solid_calls,
        c.fill_solid_pixels,
    );
}

/// Report, require that something was drawn, and check the upper bounds
/// (today's total calls and today's `draw_iter` pixels).
fn check(name: &str, c: &Counts, max_calls: usize, max_iter_pixels: usize) {
    report(name, c);
    assert!(c.total_calls() > 0, "{name}: nothing drawn");
    assert!(
        c.draw_iter_pixels + c.fill_contiguous_pixels + c.fill_solid_pixels > 0,
        "{name}: no pixels"
    );
    assert!(
        c.total_calls() <= max_calls,
        "{name}: total calls {} above bound {max_calls}",
        c.total_calls()
    );
    assert!(
        c.draw_iter_pixels <= max_iter_pixels,
        "{name}: draw_iter pixels {} above bound {max_iter_pixels}",
        c.draw_iter_pixels
    );
}

fn full(w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(w, h))
}

fn series(values: &[f32]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (i, v) in values.iter().enumerate() {
        s.push(Point2D::new(i as f32, *v)).unwrap();
    }
    s
}

fn wave(n: usize) -> StaticDataSeries<Point2D, 256> {
    let v: Vec<f32> = (0..n)
        .map(|i| 20.0 + (i as f32 * 0.4).sin() * 15.0)
        .collect();
    series(&v)
}

// ---------------------------------------------------------------- gauge

#[cfg(feature = "gauge")]
fn gauge_counts(zones: bool) -> Counts {
    use embedded_charts::chart::GaugeChart;
    let mut b = GaugeChart::<Rgb565>::builder()
        .value_range(0.0, 100.0)
        .radius(100);
    if zones {
        b = b
            .add_threshold_zone(0.0, 40.0, Rgb565::GREEN)
            .add_threshold_zone(40.0, 70.0, Rgb565::YELLOW)
            .add_threshold_zone(70.0, 100.0, Rgb565::RED);
    }
    let chart = b.build().unwrap();
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart
        .draw(
            &{
                let mut s = StaticDataSeries::<Point2D, 1>::new();
                s.push(Point2D::new(0.0, 65.0)).unwrap();
                s
            },
            &ChartConfig::default(),
            full(320, 240),
            &mut t,
        )
        .unwrap();
    t.counts
}

// The arcs and zones are the thick line segments of 0.4.0, written as runs:
// `fill_solid` for a run of one colour, `fill_contiguous` for touching runs of
// several colours, one or more rows tall (equal rows across the span cache's
// band edges included). The needle is the pixels of its thick `Line`s, written
// as `fill_solid` rectangles (a run with the same columns on consecutive rows
// is one rectangle); the hub is one rectangle per row width of its upper half.
// Nothing goes through `draw_iter`.
//
// 0.4.0 (commit 83278e8) drew every segment and needle stroke as one
// `draw_iter` call: 133 and 193 calls carrying 6292 and 9352 `draw_iter`
// pixels. On a panel without a frame buffer every call and every `draw_iter`
// pixel is a transaction (a window set-up), so the cost is raw calls plus
// `draw_iter` pixels: 6425 and 9545 then.

/// A gauge fixture's 0.4.0 counts.
#[cfg(feature = "gauge")]
struct GaugeBaseline {
    raw_calls: usize,
    draw_iter_pixels: usize,
}

/// Print raw calls, `draw_iter` pixels and transactions next to the 0.4.0
/// `baseline`, and assert that nothing is drawn per pixel, that the
/// transactions are at most a tenth of the baseline's, and that the raw
/// calls are at most `max_raw_calls`.
#[cfg(feature = "gauge")]
fn check_gauge(name: &str, c: &Counts, baseline: GaugeBaseline, max_raw_calls: usize) {
    report(name, c);
    let transactions = c.total_calls() + c.draw_iter_pixels;
    let before = baseline.raw_calls + baseline.draw_iter_pixels;
    eprintln!(
        "{name}: raw calls {} (0.4.0: {}), draw_iter pixels {} (0.4.0: {}), \
         transactions {transactions} (0.4.0: {before})",
        c.total_calls(),
        baseline.raw_calls,
        c.draw_iter_pixels,
        baseline.draw_iter_pixels,
    );
    assert!(c.total_calls() > 0, "{name}: nothing drawn");
    assert_eq!(c.draw_iter_pixels, 0, "{name}: draw_iter pixels");
    assert!(
        transactions * 10 <= before,
        "{name}: {transactions} transactions, not a tenth of 0.4.0's {before}"
    );
    assert!(
        c.total_calls() <= max_raw_calls,
        "{name}: raw calls {} above bound {max_raw_calls}",
        c.total_calls()
    );
}

/// 188 raw calls today: 144 for the arcs, 41 for the needle, 3 for the hub.
#[cfg(feature = "gauge")]
#[test]
fn gauge_default_draw_calls() {
    check_gauge(
        "gauge default r100 320x240 Rgb565",
        &gauge_counts(false),
        GaugeBaseline {
            raw_calls: 133,
            draw_iter_pixels: 6292,
        },
        190,
    );
}

/// 188 raw calls today, as for the default gauge: the three zones lie over
/// the default ones, and the arcs are written as their final pixels.
#[cfg(feature = "gauge")]
#[test]
fn gauge_three_zones_draw_calls() {
    check_gauge(
        "gauge 3 threshold zones r100 320x240 Rgb565",
        &gauge_counts(true),
        GaugeBaseline {
            raw_calls: 193,
            draw_iter_pixels: 9352,
        },
        190,
    );
}

/// Counts the calls that carry the gauge's arc and zone colours apart from
/// the rest (needle and hub, both black).
#[cfg(feature = "gauge")]
#[derive(Default)]
struct ArcCountingTarget {
    arcs: Counts,
    rest: Counts,
    /// The arc counts again, split by colour (see `ARC_COLORS`).
    per: [Counts; 4],
}

/// Background arc and zone colours, in the order of `ArcCountingTarget::per`.
#[cfg(feature = "gauge")]
const ARC_COLORS: [(&str, Rgb565); 4] = [
    ("gray (background)", Rgb565::CSS_GRAY),
    ("green", Rgb565::GREEN),
    ("yellow", Rgb565::YELLOW),
    ("red", Rgb565::RED),
];

#[cfg(feature = "gauge")]
fn arc_index(c: Rgb565) -> Option<usize> {
    ARC_COLORS.iter().position(|&(_, k)| k == c)
}

#[cfg(feature = "gauge")]
fn is_arc_color(c: Rgb565) -> bool {
    // Background arc and the default and added zones of `gauge_arc_counts`.
    c == Rgb565::CSS_GRAY || c == Rgb565::GREEN || c == Rgb565::YELLOW || c == Rgb565::RED
}

#[cfg(feature = "gauge")]
impl OriginDimensions for ArcCountingTarget {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

#[cfg(feature = "gauge")]
impl DrawTarget for ArcCountingTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let (mut arc, mut rest) = (0, 0);
        let mut per = [0usize; 4];
        for Pixel(_, c) in pixels {
            if let Some(i) = arc_index(c) {
                per[i] += 1;
                arc += 1;
            } else {
                rest += 1;
            }
        }
        for (i, n) in per.into_iter().enumerate() {
            if n > 0 {
                self.per[i].draw_iter_calls += 1;
                self.per[i].draw_iter_pixels += n;
            }
        }
        if arc > 0 {
            self.arcs.draw_iter_calls += 1;
            self.arcs.draw_iter_pixels += arc;
        }
        if rest > 0 || arc == 0 {
            self.rest.draw_iter_calls += 1;
            self.rest.draw_iter_pixels += rest;
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        let area = area.intersection(&self.bounding_box());
        let pixels = (area.size.width * area.size.height) as usize;
        let idx = colors.into_iter().find_map(arc_index);
        if let Some(i) = idx {
            self.per[i].fill_contiguous_calls += 1;
            self.per[i].fill_contiguous_pixels += pixels;
        }
        let part = if idx.is_some() {
            &mut self.arcs
        } else {
            &mut self.rest
        };
        part.fill_contiguous_calls += 1;
        part.fill_contiguous_pixels += pixels;
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        if let Some(i) = arc_index(color) {
            self.per[i].fill_solid_calls += 1;
            self.per[i].fill_solid_pixels += (area.size.width * area.size.height) as usize;
        }
        let part = if is_arc_color(color) {
            &mut self.arcs
        } else {
            &mut self.rest
        };
        part.fill_solid_calls += 1;
        part.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

/// The gauge of `gauge_counts` (plus the gauge type), with the calls for the
/// arcs and zones counted apart from the needle's and the hub's.
#[cfg(feature = "gauge")]
fn gauge_arc_counts(
    gauge_type: embedded_charts::chart::GaugeType,
    zones: bool,
) -> (Counts, Counts, [Counts; 4]) {
    use embedded_charts::chart::GaugeChart;
    let mut b = GaugeChart::<Rgb565>::builder()
        .gauge_type(gauge_type)
        .value_range(0.0, 100.0)
        .radius(100);
    if zones {
        b = b
            .add_threshold_zone(0.0, 40.0, Rgb565::GREEN)
            .add_threshold_zone(40.0, 70.0, Rgb565::YELLOW)
            .add_threshold_zone(70.0, 100.0, Rgb565::RED);
    }
    let chart = b.build().unwrap();
    let mut t = ArcCountingTarget::default();
    let mut s = StaticDataSeries::<Point2D, 1>::new();
    s.push(Point2D::new(0.0, 65.0)).unwrap();
    chart
        .draw(&s, &ChartConfig::default(), full(320, 240), &mut t)
        .unwrap();
    (t.arcs, t.rest, t.per)
}

/// The background arc and the threshold zones alone, before and after they
/// were written as runs.
///
/// Before: 0.4.0 (commit 83278e8), measured with this target and these
/// gauges in a worktree of that commit: every arc segment was one `draw_iter`
/// call of a thick `Line`, each of its pixels a window set-up on a panel
/// without a frame buffer. After: the same pixels (`gauge_arc_identity.rs`)
/// as `fill_solid` and `fill_contiguous` runs, none through `draw_iter`.
///
/// Transactions (calls plus `draw_iter` pixels) fall to less than a
/// thirtieth. Raw calls fall only where zones lie over each other (180 to
/// 144 with three more zones); otherwise they rise (120 to 144 for the
/// default semicircle): a row of an arc is at least one run, and a gauge has
/// more rows than 0.4.0 had segments. They are bounded here by today's
/// values.
#[cfg(feature = "gauge")]
#[test]
fn gauge_arcs_zones_draw_calls() {
    use embedded_charts::chart::GaugeType::{FullCircle, Semicircle, ThreeQuarter};
    // (name, type, three more zones, 0.4.0 draw_iter calls and pixels of the
    // arc and zone colours, today's calls for them)
    let cases = [
        (
            "semicircle, default zones",
            Semicircle,
            false,
            120,
            6120,
            144,
        ),
        ("semicircle, 3 more zones", Semicircle, true, 180, 9180, 144),
        (
            "three-quarter, default zones",
            ThreeQuarter,
            false,
            150,
            8928,
            219,
        ),
        (
            "full circle, default zones",
            FullCircle,
            false,
            180,
            11772,
            275,
        ),
    ];
    for (name, gauge_type, zones, before_calls, before_pixels, max_calls) in cases {
        let (arcs, rest, per) = gauge_arc_counts(gauge_type, zones);
        let before = before_calls + before_pixels;
        let after = arcs.total_calls() + arcs.draw_iter_pixels;
        eprintln!(
            "gauge arcs and zones r100 320x240, {name}:\n  \
             before (0.4.0): draw_iter(calls={before_calls}, pixels={before_pixels}) \
             raw calls={before_calls} transactions={before}\n  \
             after: draw_iter(calls={}, pixels={}) fill_contiguous(calls={}, pixels={}) \
             fill_solid(calls={}, pixels={}) raw calls={} transactions={after}\n  \
             needle and hub after: raw calls={} draw_iter pixels={}",
            arcs.draw_iter_calls,
            arcs.draw_iter_pixels,
            arcs.fill_contiguous_calls,
            arcs.fill_contiguous_pixels,
            arcs.fill_solid_calls,
            arcs.fill_solid_pixels,
            arcs.total_calls(),
            rest.total_calls(),
            rest.draw_iter_pixels,
        );
        for (&(color, _), c) in ARC_COLORS.iter().zip(per.iter()) {
            eprintln!(
                "  {color:<18} fill_solid(calls={}, pixels={}) \
                 fill_contiguous(calls={}, pixels={}) draw_iter(calls={}, pixels={})",
                c.fill_solid_calls,
                c.fill_solid_pixels,
                c.fill_contiguous_calls,
                c.fill_contiguous_pixels,
                c.draw_iter_calls,
                c.draw_iter_pixels,
            );
        }
        let sum = |f: fn(&Counts) -> usize| per.iter().map(f).sum::<usize>();
        assert_eq!(sum(|c| c.fill_solid_calls), arcs.fill_solid_calls, "{name}");
        assert_eq!(
            sum(|c| c.fill_solid_pixels),
            arcs.fill_solid_pixels,
            "{name}"
        );
        assert_eq!(
            sum(|c| c.fill_contiguous_calls),
            arcs.fill_contiguous_calls,
            "{name}"
        );
        assert_eq!(
            sum(|c| c.fill_contiguous_pixels),
            arcs.fill_contiguous_pixels,
            "{name}"
        );
        assert_eq!(sum(|c| c.draw_iter_pixels), arcs.draw_iter_pixels, "{name}");
        assert_eq!(arcs.draw_iter_calls, 0, "{name}: draw_iter calls");
        assert_eq!(arcs.draw_iter_pixels, 0, "{name}: draw_iter pixels");
        assert!(arcs.total_calls() > 0, "{name}: nothing drawn");
        assert!(
            after * 30 <= before,
            "{name}: {after} transactions, not a thirtieth of {before}"
        );
        assert!(
            arcs.total_calls() <= max_calls,
            "{name}: {} raw calls above bound {max_calls}",
            arcs.total_calls()
        );
    }
}

// -------------------------------------------------------------- scatter

#[cfg(feature = "scatter")]
fn scatter_counts() -> Counts {
    use embedded_charts::chart::{PointShape, ScatterChart};
    let chart = ScatterChart::<Rgb565>::builder()
        .point_shape(PointShape::Circle)
        .point_size(5)
        .point_color(Rgb565::CYAN)
        .build()
        .unwrap();
    let mut s = StaticDataSeries::<Point2D, 256>::new();
    for i in 0..32 {
        let x = i as f32;
        s.push(Point2D::new(x, 20.0 + (x * 0.7).sin() * 15.0))
            .unwrap();
    }
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart
        .draw(&s, &ChartConfig::default(), full(320, 240), &mut t)
        .unwrap();
    t.counts
}

#[cfg(feature = "scatter")]
#[test]
fn scatter_draw_calls() {
    check(
        "scatter 32 circles size 5 320x240 Rgb565",
        &scatter_counts(),
        160,
        0,
    );
}

// -------------------------------------------------------------- stacked

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
fn stacked_data() -> embedded_charts::chart::StackedData<Point2D, 256> {
    use embedded_charts::chart::StackedData;
    let mut data = StackedData::<Point2D, 256>::new();
    let mk = |f: &dyn Fn(f32) -> f32| {
        let mut s = StaticDataSeries::<Point2D, 256>::new();
        for i in 0..6 {
            s.push(Point2D::new(i as f32, f(i as f32))).unwrap();
        }
        s
    };
    data.add_layer(mk(&|x| 10.0 + x * 2.0), "A", Rgb565::BLUE)
        .unwrap();
    data.add_layer(mk(&|x| 6.0 + (x * 0.9).sin() * 3.0), "B", Rgb565::RED)
        .unwrap();
    data.add_layer(mk(&|x| 4.0 + x), "C", Rgb565::GREEN)
        .unwrap();
    data
}

#[cfg(feature = "stacked-bars")]
#[test]
fn stacked_bars_draw_calls() {
    use embedded_charts::chart::AnimatedStackedBarChart;
    let chart = AnimatedStackedBarChart::<Rgb565>::new();
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart
        .draw(
            &stacked_data(),
            &ChartConfig::default(),
            full(320, 240),
            &mut t,
        )
        .unwrap();
    check("stacked bars 3 layers x 6 320x240 Rgb565", &t.counts, 18, 0);
}

#[cfg(feature = "stacked-lines")]
#[test]
fn stacked_lines_draw_calls() {
    use embedded_charts::chart::AnimatedStackedLineChart;
    let chart = AnimatedStackedLineChart::<Rgb565>::new();
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart
        .draw(
            &stacked_data(),
            &ChartConfig::default(),
            full(320, 240),
            &mut t,
        )
        .unwrap();
    check(
        "stacked lines 3 layers x 6 320x240 Rgb565",
        &t.counts,
        1984,
        1823,
    );
}

// ---------------------------------------------------------------- curve

#[cfg(feature = "line")]
#[test]
fn curve_draw_calls() {
    use embedded_charts::chart::CurveChart;
    let chart = CurveChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .build()
        .unwrap();
    let mut t = CountingTarget::<BinaryColor>::new(128, 64);
    chart
        .draw(&wave(8), &ChartConfig::default(), full(128, 64), &mut t)
        .unwrap();
    check("curve 8 points 128x64 BinaryColor", &t.counts, 56, 171);
}

// -------------------------------------------------------------- heatmap

#[cfg(feature = "heatmap")]
#[test]
fn heatmap_draw_calls() {
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
    let ramp =
        ColorRamp::<Rgb565, 8>::from_colors(&[Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED]).unwrap();
    let chart = HeatmapChart::<Rgb565, 8>::builder()
        .ramp(ramp)
        .build()
        .unwrap();
    let mut data = HeatmapData::<8, 4>::new();
    for r in 0..4 {
        for c in 0..8 {
            data.set(c, r, (c * 4 + r) as f32).unwrap();
        }
    }
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart.draw(&data, full(320, 240), &mut t).unwrap();
    check("heatmap 8x4 320x240 Rgb565", &t.counts, 32, 0);
}

// ------------------------------------------------------------- box plot

#[cfg(feature = "box-plot")]
#[test]
fn box_plot_draw_calls() {
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
    let chart = BoxPlotChart::<Rgb565>::builder().build().unwrap();
    let mut data = BoxPlotData::<8>::default();
    for i in 0..5 {
        let o = i as f32 * 2.0;
        data.push(BoxPlotStats::new(1.0 + o, 3.0 + o, 5.0 + o, 7.0 + o, 10.0 + o).unwrap())
            .unwrap();
    }
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart.draw(&data, full(320, 240), &mut t).unwrap();
    check("box plot 5 categories 320x240 Rgb565", &t.counts, 30, 0);
}

// ------------------------------------------------------------ error bars

#[cfg(feature = "error-bars")]
#[test]
fn error_bars_draw_calls() {
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
    let renderer = ErrorBarRenderer::<Rgb565>::builder()
        .color(Rgb565::WHITE)
        .build();
    let mut data = ErrorBarData::<8>::new();
    for i in 0..8 {
        let x = i as f32;
        data.push(ErrorPoint::new(
            Point2D::new(x, 20.0 + (x * 0.8).sin() * 10.0),
            ErrorValue::symmetric(3.0),
        ))
        .unwrap();
    }
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    renderer.draw(&data, full(320, 240), &mut t).unwrap();
    check("error bars 8 points 320x240 Rgb565", &t.counts, 24, 0);
}

// --------------------------------------------------------------- legend

fn legend_3() -> embedded_charts::legend::StandardLegend<Rgb565> {
    use embedded_charts::legend::{LegendBuilder, StandardLegendBuilder};
    StandardLegendBuilder::<Rgb565>::new()
        .add_line_entry("Temp", Rgb565::RED)
        .unwrap()
        .add_bar_entry("Load", Rgb565::GREEN)
        .unwrap()
        .add_pie_entry("Share", Rgb565::BLUE)
        .unwrap()
        .build()
        .unwrap()
}

#[test]
fn legend_draw_calls() {
    use embedded_charts::legend::{LegendRenderer, StandardLegendRenderer};
    let legend = legend_3();
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    StandardLegendRenderer::<Rgb565>::new()
        .render(&legend, full(120, 80), &mut t)
        .unwrap();
    check("legend 3 entries standard 320x240 Rgb565", &t.counts, 63, 0);
}

#[cfg(feature = "line")]
#[test]
fn line_axes_grid_legend_draw_calls() {
    use embedded_charts::{
        axes::{AxisOrientation, AxisPosition, LinearAxis},
        chart::LineChart,
        grid::GridSystem,
        legend::{LegendRenderer, StandardLegendRenderer},
    };
    let chart = LineChart::<Rgb565>::builder()
        .line_color(Rgb565::YELLOW)
        .with_x_axis(LinearAxis::new(
            0.0,
            32.0,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        ))
        .with_y_axis(LinearAxis::new(
            0.0,
            40.0,
            AxisOrientation::Vertical,
            AxisPosition::Left,
        ))
        .with_grid(
            GridSystem::<Rgb565>::builder()
                .horizontal_linear(embedded_charts::grid::GridSpacing::Pixels(30))
                .vertical_linear(embedded_charts::grid::GridSpacing::Pixels(40))
                .build(),
        )
        .build()
        .unwrap();
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart
        .draw(&wave(32), &ChartConfig::default(), full(320, 240), &mut t)
        .unwrap();
    let chart_only = t.counts;
    StandardLegendRenderer::<Rgb565>::new()
        .render(
            &legend_3(),
            Rectangle::new(Point::new(200, 20), Size::new(110, 70)),
            &mut t,
        )
        .unwrap();
    report("  (line+axes+grid without legend)", &chart_only);
    // Measured: 696 draw_iter pixels, all of the line, and 223 calls (labels
    // are one fill per rectangle), identical with default and all features.
    // The pixel bound is the measurement plus ~2% headroom.
    check("line+axes+grid+legend 320x240 Rgb565", &t.counts, 223, 710);
}

// ------------------------------------------------------------ dashboard

/// Two side-by-side panels from `SimpleDashboard`, a line chart in the left
/// one and a bar chart in the right one, drawn straight into the target.
///
/// Note: `src/dashboard/panel_simple.rs` (with `DrawTargetWrapper`) is not
/// declared in `src/dashboard/mod.rs`, so `ChartPanel` is not compiled and
/// cannot be measured; this scenario uses the public `SimpleDashboard`.
#[cfg(all(feature = "line", feature = "bar"))]
#[test]
fn dashboard_two_panels_draw_calls() {
    use embedded_charts::{
        chart::{BarChart, LineChart},
        dashboard::{GridPosition, SimpleDashboard},
    };
    let dash = SimpleDashboard::new(1, 2, 8);
    let total = full(320, 240);
    let left = dash.get_viewport(GridPosition::new(0, 0), total);
    let right = dash.get_viewport(GridPosition::new(0, 1), total);
    let line = LineChart::<Rgb565>::builder()
        .line_color(Rgb565::YELLOW)
        .build()
        .unwrap();
    let bar = BarChart::<Rgb565>::builder()
        .colors(&[Rgb565::GREEN])
        .build()
        .unwrap();
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    line.draw(&wave(24), &ChartConfig::default(), left, &mut t)
        .unwrap();
    bar.draw(
        &series(&[10.0, 25.0, 15.0, 30.0, 20.0, 5.0]),
        &ChartConfig::default(),
        right,
        &mut t,
    )
    .unwrap();
    check("dashboard 1x2 line+bar 320x240 Rgb565", &t.counts, 29, 659);
}

/// Line panels of a 2x2 `SimpleDashboard` on 320x240, drawn straight into the
/// target and through a `PanelTarget`. `LineChart` draws its line and area
/// fill through `draw_iter`; with `PanelTarget` they arrive as `fill_solid`.
#[cfg(feature = "line")]
#[test]
fn dashboard_line_panels_draw_calls() {
    use embedded_charts::{
        chart::LineChart,
        dashboard::{GridPosition, PanelTarget, SimpleDashboard},
    };
    let dash = SimpleDashboard::new(2, 2, 8);
    let panel = dash.get_viewport(GridPosition::new(0, 0), full(320, 240));
    let flat = series(&[5.0; 6]);
    let varying = wave(24);
    let config = ChartConfig::default();

    // Bounds: total calls through `PanelTarget`.
    for (name, data, width, area, max_calls) in [
        ("flat line w1", &flat, 1, false, 5),
        ("flat line w2", &flat, 2, false, 10),
        ("flat line w3", &flat, 3, false, 15),
        ("flat area", &flat, 1, true, 141),
        ("varying area", &varying, 1, true, 361),
    ] {
        let mut builder = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::YELLOW)
            .line_width(width);
        if area {
            builder = builder.fill_area(Rgb565::BLUE);
        }
        let chart = builder.build().unwrap();

        let mut direct = CountingTarget::<Rgb565>::new(320, 240);
        chart.draw(data, &config, panel, &mut direct).unwrap();
        report(&format!("dashboard {name} direct"), &direct.counts);

        let mut display = CountingTarget::<Rgb565>::new(320, 240);
        let mut target = PanelTarget::new(&mut display);
        chart.draw(data, &config, panel, &mut target).unwrap();
        target.finish().unwrap();
        check(
            &format!("dashboard {name} PanelTarget"),
            &display.counts,
            max_calls,
            0,
        );
    }
}

/// 2x2 `SimpleDashboard` on 320x240 with a bar chart, a gauge (radius 40,
/// three threshold zones, value 75), a heatmap and an error-bar chart drawn
/// into the panel viewports, as the examples do. Panels add no draw calls:
/// every total equals the sum of each chart drawn alone into a target of its
/// viewport size. Heatmap cells and bar fills reach `fill_solid`.
///
/// The error bars and the gauge zones already use `fill_solid` and are
/// asserted so.
#[cfg(all(
    feature = "bar",
    feature = "gauge",
    feature = "heatmap",
    feature = "error-bars"
))]
#[test]
fn dashboard_panels_add_no_draw_calls() {
    use embedded_charts::{
        chart::{
            BarChart, ColorRamp, ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue,
            GaugeChart, HeatmapChart, HeatmapData,
        },
        dashboard::{GridPosition, SimpleDashboard},
    };

    fn draw_panel<D: DrawTarget<Color = Rgb565>>(idx: usize, vp: Rectangle, t: &mut D)
    where
        D::Error: core::fmt::Debug,
    {
        match idx {
            0 => {
                let bar = BarChart::<Rgb565>::builder()
                    .colors(&[Rgb565::GREEN])
                    .build()
                    .unwrap();
                bar.draw(
                    &series(&[10.0, 25.0, 15.0, 30.0, 20.0, 5.0]),
                    &ChartConfig::default(),
                    vp,
                    t,
                )
                .unwrap();
            }
            1 => {
                let gauge = GaugeChart::<Rgb565>::builder()
                    .value_range(0.0, 100.0)
                    .radius(40)
                    .add_threshold_zone(0.0, 40.0, Rgb565::GREEN)
                    .add_threshold_zone(40.0, 70.0, Rgb565::YELLOW)
                    .add_threshold_zone(70.0, 100.0, Rgb565::RED)
                    .build()
                    .unwrap();
                let mut s = StaticDataSeries::<Point2D, 1>::new();
                s.push(Point2D::new(0.0, 75.0)).unwrap();
                gauge.draw(&s, &ChartConfig::default(), vp, t).unwrap();
            }
            2 => {
                let ramp = ColorRamp::<Rgb565, 8>::from_colors(&[
                    Rgb565::BLUE,
                    Rgb565::GREEN,
                    Rgb565::RED,
                ])
                .unwrap();
                let chart = HeatmapChart::<Rgb565, 8>::builder()
                    .ramp(ramp)
                    .build()
                    .unwrap();
                let mut data = HeatmapData::<8, 4>::new();
                for r in 0..4 {
                    for c in 0..8 {
                        data.set(c, r, (c * 4 + r) as f32).unwrap();
                    }
                }
                chart.draw(&data, vp, t).unwrap();
            }
            _ => {
                let renderer = ErrorBarRenderer::<Rgb565>::builder()
                    .color(Rgb565::WHITE)
                    .build();
                let mut data = ErrorBarData::<8>::new();
                for i in 0..8 {
                    let x = i as f32;
                    data.push(ErrorPoint::new(
                        Point2D::new(x, 20.0 + (x * 0.8).sin() * 10.0),
                        ErrorValue::symmetric(3.0),
                    ))
                    .unwrap();
                }
                renderer.draw(&data, vp, t).unwrap();
            }
        }
    }

    let dash = SimpleDashboard::new(2, 2, 8);
    let total = full(320, 240);
    let names = ["bar", "gauge r40 3 zones", "heatmap 8x4", "error bars"];
    let mut combined = CountingTarget::<Rgb565>::new(320, 240);
    let mut sum = Counts::default();
    let mut heat = Counts::default();
    let mut bar = Counts::default();
    let mut err = Counts::default();
    let mut gauge = Counts::default();
    #[allow(clippy::needless_range_loop)]
    for idx in 0..4usize {
        let vp = dash.get_viewport(GridPosition::new((idx / 2) as u8, (idx % 2) as u8), total);
        draw_panel(idx, vp, &mut combined);

        let mut alone = CountingTarget::<Rgb565>::new(vp.size.width, vp.size.height);
        draw_panel(idx, full(vp.size.width, vp.size.height), &mut alone);
        report(
            &format!("dashboard panel {} alone", names[idx]),
            &alone.counts,
        );
        let c = alone.counts;
        sum.draw_iter_calls += c.draw_iter_calls;
        sum.draw_iter_pixels += c.draw_iter_pixels;
        sum.draw_iter_single_calls += c.draw_iter_single_calls;
        sum.fill_contiguous_calls += c.fill_contiguous_calls;
        sum.fill_contiguous_pixels += c.fill_contiguous_pixels;
        sum.fill_solid_calls += c.fill_solid_calls;
        sum.fill_solid_pixels += c.fill_solid_pixels;
        match idx {
            0 => bar = c,
            1 => gauge = c,
            2 => heat = c,
            3 => err = c,
            _ => {}
        }
    }
    report("dashboard 2x2 combined", &combined.counts);
    report("dashboard 2x2 sum of panels alone", &sum);

    let c = combined.counts;
    assert_eq!(c.draw_iter_calls, sum.draw_iter_calls, "draw_iter calls");
    assert_eq!(c.draw_iter_pixels, sum.draw_iter_pixels, "draw_iter pixels");
    assert_eq!(
        c.fill_solid_calls + c.fill_contiguous_calls,
        sum.fill_solid_calls + sum.fill_contiguous_calls,
        "fill calls"
    );
    assert_eq!(c.total_calls(), sum.total_calls(), "total calls");

    // Heatmap cells and bar fills are solid fills that add no draw_iter pixels.
    assert!(heat.fill_solid_calls >= 32, "heatmap cells use fill_solid");
    assert_eq!(heat.draw_iter_pixels, 0, "heatmap cells add no draw_iter");
    assert!(bar.fill_solid_calls > 0, "bar fills use fill_solid");
    assert_eq!(bar.draw_iter_pixels, 0, "bar fills add no draw_iter");
    // Error bars are already drawn with fill_solid (21148e8).
    assert!(err.fill_solid_calls > 0, "error bar lines use fill_solid");
    assert_eq!(err.draw_iter_pixels, 0, "error bars add no draw_iter");
    assert!(bar.fill_solid_pixels > 0);
    // Gauge arcs, zones and needle are drawn as runs; nothing uses draw_iter.
    assert!(gauge.fill_solid_calls > 0, "gauge uses fill_solid");
    assert!(
        gauge.fill_solid_pixels > gauge.draw_iter_pixels,
        "gauge area is mostly fill_solid"
    );
}
