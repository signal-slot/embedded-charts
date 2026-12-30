//! Repeated pixel writes of the gauge, heatmap, box plot, error bars, curve
//! and legend drawings.
//!
//! On a display without a frame buffer every repeated write of a pixel costs
//! bus time. `WriteCountingTarget` (320x240, `Rgb565`) counts, per pixel, the
//! writes through `draw_iter`, `fill_contiguous` and `fill_solid`, clipped to
//! the target. For each drawing:
//!
//! * `written`: all writes,
//! * `distinct`: pixels written at least once,
//! * `repeats`: `written - distinct`.
//!
//! Run with `--nocapture` for one row per drawing. Each drawing asserts an
//! upper bound on `repeats`, so a change that lowers them still passes. Where
//! the backends differ, the bound is the largest count of the five.
//!
//! The fixtures follow `chart_draw_call_counts.rs`, with variants added. The
//! curve is drawn on the 320x240 `Rgb565` target like the others.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;

/// Counts the writes of every pixel; keeps no colours.
struct WriteCountingTarget {
    writes: Vec<u32>,
}

impl WriteCountingTarget {
    fn new() -> Self {
        Self {
            writes: vec![0; (WIDTH * HEIGHT) as usize],
        }
    }

    fn write(&mut self, p: Point) {
        if p.x >= 0 && p.y >= 0 && (p.x as u32) < WIDTH && (p.y as u32) < HEIGHT {
            self.writes[(p.y as u32 * WIDTH + p.x as u32) as usize] += 1;
        }
    }
}

impl OriginDimensions for WriteCountingTarget {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

impl DrawTarget for WriteCountingTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, _) in pixels {
            self.write(p);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        // The colours cover the unclipped area row by row; `write` clips.
        for (p, _) in area.points().zip(colors) {
            self.write(p);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        for p in area.intersection(&self.bounding_box()).points() {
            self.write(p);
        }
        Ok(())
    }
}

/// Print the row of one drawing, require that something was drawn, and check
/// the upper bound on its repeated writes.
fn check(name: &str, t: &WriteCountingTarget, max_repeats: u64) {
    let written: u64 = t.writes.iter().map(|&n| u64::from(n)).sum();
    let distinct = t.writes.iter().filter(|&&n| n > 0).count() as u64;
    let repeats = written - distinct;
    eprintln!(
        "{name:<42} written={written:>6} distinct={distinct:>6} repeats={repeats:>6} \
         (bound {max_repeats})"
    );
    assert!(distinct > 0, "{name}: nothing drawn");
    assert!(
        repeats <= max_repeats,
        "{name}: {repeats} repeated writes, above bound {max_repeats}"
    );
}

fn full(w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(w, h))
}

#[cfg(any(feature = "gauge", feature = "line"))]
fn series<const N: usize>(
    values: impl IntoIterator<Item = f32>,
) -> embedded_charts::data::series::StaticDataSeries<embedded_charts::data::point::Point2D, N> {
    let mut s = embedded_charts::data::series::StaticDataSeries::new();
    for (i, v) in values.into_iter().enumerate() {
        s.push(embedded_charts::data::point::Point2D::new(i as f32, v))
            .unwrap();
    }
    s
}

// ---------------------------------------------------------------- gauge

/// Radius 100, value 65, range 0..100, over the default threshold zones or
/// with three more added.
#[cfg(feature = "gauge")]
#[test]
fn gauge_overdraw() {
    use embedded_charts::chart::{
        traits::{Chart, ChartConfig},
        GaugeChart,
        GaugeType::{self, Custom, FullCircle, Semicircle, ThreeQuarter},
    };

    let custom = Custom {
        start_angle: 150.0,
        end_angle: 390.0,
    };
    // (name, type, three more zones, bound on repeats)
    let cases: [(&str, GaugeType, bool, u64); 8] = [
        ("gauge semicircle", Semicircle, false, 72),
        ("gauge three-quarter", ThreeQuarter, false, 154),
        ("gauge full circle", FullCircle, false, 74),
        ("gauge custom 150..390", custom, false, 81),
        ("gauge semicircle, 3 more zones", Semicircle, true, 72),
        ("gauge three-quarter, 3 more zones", ThreeQuarter, true, 601),
        ("gauge full circle, 3 more zones", FullCircle, true, 216),
        ("gauge custom 150..390, 3 more zones", custom, true, 501),
    ];
    for (name, gauge_type, more_zones, max_repeats) in cases {
        let mut b = GaugeChart::<Rgb565>::builder()
            .gauge_type(gauge_type)
            .value_range(0.0, 100.0)
            .radius(100);
        if more_zones {
            b = b
                .add_threshold_zone(0.0, 40.0, Rgb565::GREEN)
                .add_threshold_zone(40.0, 70.0, Rgb565::YELLOW)
                .add_threshold_zone(70.0, 100.0, Rgb565::RED);
        }
        let mut t = WriteCountingTarget::new();
        b.build()
            .unwrap()
            .draw(
                &series::<1>([65.0]),
                &ChartConfig::default(),
                full(WIDTH, HEIGHT),
                &mut t,
            )
            .unwrap();
        check(name, &t, max_repeats);
    }
}

// -------------------------------------------------------------- heatmap

/// Repeats of a heatmap with a background and no gap: the background is not
/// painted where cells cover it. Here the cells cover the whole 320x240 area,
/// so no pixel is written twice.
#[cfg(feature = "heatmap")]
const HEATMAP_BACKGROUND_REPEATS: u64 = 0;

/// The same with a 2 px gap: the background is painted in the gaps as lines
/// across the grid, and the pixels where they cross are written twice: 7 x 3
/// crossings of 2x2 px.
#[cfg(feature = "heatmap")]
const HEATMAP_BACKGROUND_GAP_REPEATS: u64 = 84;

/// 8x4 heatmap over the full target.
#[cfg(feature = "heatmap")]
#[test]
fn heatmap_overdraw() {
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};

    let mut data = HeatmapData::<8, 4>::new();
    for r in 0..4 {
        for c in 0..8 {
            data.set(c, r, (c * 4 + r) as f32).unwrap();
        }
    }
    // (name, background, gap, bound on repeats)
    let cases = [
        ("heatmap 8x4", false, 0, 0),
        (
            "heatmap 8x4, background",
            true,
            0,
            HEATMAP_BACKGROUND_REPEATS,
        ),
        (
            "heatmap 8x4, background, gap 2",
            true,
            2,
            HEATMAP_BACKGROUND_GAP_REPEATS,
        ),
    ];
    for (name, background, gap, max_repeats) in cases {
        let ramp = ColorRamp::<Rgb565, 8>::from_colors(&[Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED])
            .unwrap();
        let mut b = HeatmapChart::<Rgb565, 8>::builder()
            .ramp(ramp)
            .cell_gap(gap);
        if background {
            b = b.background(Rgb565::WHITE);
        }
        let mut t = WriteCountingTarget::new();
        b.build()
            .unwrap()
            .draw(&data, full(WIDTH, HEIGHT), &mut t)
            .unwrap();
        check(name, &t, max_repeats);
    }
}

// ------------------------------------------------------------- box plot

#[cfg(feature = "box-plot")]
#[test]
fn box_plot_overdraw() {
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};

    let chart = BoxPlotChart::<Rgb565>::builder().build().unwrap();
    let mut data = BoxPlotData::<8>::default();
    for i in 0..5 {
        let o = i as f32 * 2.0;
        data.push(BoxPlotStats::new(1.0 + o, 3.0 + o, 5.0 + o, 7.0 + o, 10.0 + o).unwrap())
            .unwrap();
    }
    let mut t = WriteCountingTarget::new();
    chart.draw(&data, full(WIDTH, HEIGHT), &mut t).unwrap();
    check("box plot 5 boxes", &t, 190);
}

// ------------------------------------------------------------ error bars

/// 8 points with y errors, then with x errors too.
#[cfg(feature = "error-bars")]
#[test]
fn error_bars_overdraw() {
    use embedded_charts::{
        chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue},
        data::point::Point2D,
    };

    let renderer = ErrorBarRenderer::<Rgb565>::builder()
        .color(Rgb565::WHITE)
        .build();
    let y = ErrorValue::symmetric(3.0);
    for (name, error, max_repeats) in [
        ("error bars 8 points", y, 16),
        ("error bars 8 points, x errors", y.with_x(0.3), 40),
    ] {
        let mut data = ErrorBarData::<8>::new();
        for i in 0..8 {
            let x = i as f32;
            data.push(ErrorPoint::new(
                Point2D::new(x, 20.0 + (x * 0.8).sin() * 10.0),
                error,
            ))
            .unwrap();
        }
        let mut t = WriteCountingTarget::new();
        renderer.draw(&data, full(WIDTH, HEIGHT), &mut t).unwrap();
        check(name, &t, max_repeats);
    }
}

// ---------------------------------------------------------------- curve

/// 8 points, no area fill.
#[cfg(feature = "line")]
#[test]
fn curve_overdraw() {
    use embedded_charts::chart::{
        traits::{Chart, ChartConfig},
        CurveChart,
    };

    let chart = CurveChart::<Rgb565>::builder()
        .line_color(Rgb565::YELLOW)
        .build()
        .unwrap();
    let data = series::<256>((0..8).map(|i| 20.0 + (i as f32 * 0.4).sin() * 15.0));
    let mut t = WriteCountingTarget::new();
    chart
        .draw(&data, &ChartConfig::default(), full(WIDTH, HEIGHT), &mut t)
        .unwrap();
    check("curve 8 points", &t, 55);
}

// --------------------------------------------------------------- legend

/// Repeats of a legend with a background and a 1 px border: the text and
/// Repeats of a legend with a background and a 1 px border: the text and
/// symbols are drawn over the background, so each of their 575 pixels is
/// written twice, and the rectangles of a glyph can overlap (8, as in the
/// legend without a background). The background is not painted under the
/// border.
const LEGEND_BACKGROUND_REPEATS: u64 = 583;

/// Line, bar and pie entry in a 120x80 viewport.
#[test]
fn legend_overdraw() {
    use embedded_charts::legend::{
        LegendBuilder, LegendRenderer, LegendStyle, StandardLegendBuilder, StandardLegendRenderer,
    };

    for (name, background, max_repeats) in [
        // The rectangles of a glyph can overlap: 8 pixels of these labels.
        ("legend 3 entries", false, 8),
        (
            "legend 3 entries, background and border",
            true,
            LEGEND_BACKGROUND_REPEATS,
        ),
    ] {
        let mut style = LegendStyle::<Rgb565>::new();
        if background {
            style.background.color = Some(Rgb565::WHITE);
            style.background.border_color = Some(Rgb565::BLACK);
            style.background.border_width = 1;
        }
        let legend = StandardLegendBuilder::<Rgb565>::new()
            .style(style)
            .add_line_entry("Temp", Rgb565::RED)
            .unwrap()
            .add_bar_entry("Load", Rgb565::GREEN)
            .unwrap()
            .add_pie_entry("Share", Rgb565::BLUE)
            .unwrap()
            .build()
            .unwrap();
        let mut t = WriteCountingTarget::new();
        StandardLegendRenderer::<Rgb565>::new()
            .render(&legend, full(120, 80), &mut t)
            .unwrap();
        check(name, &t, max_repeats);
    }
}
