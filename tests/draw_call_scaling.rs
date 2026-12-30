//! How the cost of a chart grows with the display size and with the data count.
//!
//! On a small display each `DrawTarget` call, and each pixel sent through
//! `draw_iter`, can be a bus transaction of its own. A **transaction** here is
//! therefore one `DrawTarget` method call (`draw_iter`, `fill_contiguous`,
//! `fill_solid` or `clear`) plus one for every pixel passed to `draw_iter`.
//!
//! * Size scaling: the same data is drawn at 120x80, 240x160 and 480x320. From
//!   one size to the next, a cost proportional to a length about doubles and a
//!   cost proportional to the area about quadruples, so each step must stay
//!   well below four times.
//! * Data scaling: at a fixed size, `2n` items may cost at most about twice as
//!   much as `n` items. That all items are drawn is read back from the frame.
//!
//! Area-filled line and curve charts are not covered. Run with `--nocapture`
//! for the measured numbers.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// The display sizes of the size-scaling tests; each doubles the one before.
const SIZES: [(u32, u32); 3] = [(120, 80), (240, 160), (480, 320)];

/// Counts transactions and keeps the frame they paint.
struct CountingTarget {
    size: Size,
    calls: usize,
    draw_iter_pixels: usize,
    frame: Vec<Option<Rgb565>>,
}

impl CountingTarget {
    fn new(w: u32, h: u32) -> Self {
        Self {
            size: Size::new(w, h),
            calls: 0,
            draw_iter_pixels: 0,
            frame: vec![None; (w * h) as usize],
        }
    }

    fn transactions(&self) -> usize {
        self.calls + self.draw_iter_pixels
    }

    fn paint(&mut self, p: Point, color: Rgb565) {
        if self.bounding_box().contains(p) {
            self.frame[p.y as usize * self.size.width as usize + p.x as usize] = Some(color);
        }
    }

    fn pixel(&self, x: u32, y: u32) -> Option<Rgb565> {
        self.frame[(y * self.size.width + x) as usize]
    }

    /// Something other than black was painted inside `area`.
    fn shows_something_in(&self, area: Rectangle) -> bool {
        area.points().any(|p| {
            self.bounding_box().contains(p)
                && self
                    .pixel(p.x as u32, p.y as u32)
                    .is_some_and(|c| c != Rgb565::BLACK)
        })
    }
}

impl OriginDimensions for CountingTarget {
    fn size(&self) -> Size {
        self.size
    }
}

impl DrawTarget for CountingTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.calls += 1;
        for Pixel(p, color) in pixels {
            self.draw_iter_pixels += 1;
            self.paint(p, color);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.calls += 1;
        for (p, color) in area.points().zip(colors) {
            self.paint(p, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.calls += 1;
        for p in area.intersection(&self.bounding_box()).points() {
            self.paint(p, color);
        }
        Ok(())
    }

    fn clear(&mut self, color: Rgb565) -> Result<(), Self::Error> {
        self.calls += 1;
        self.frame.fill(Some(color));
        Ok(())
    }
}

/// Draw one frame on a `w` x `h` display and require that it is not blank.
fn frame(w: u32, h: u32, draw: impl FnOnce(&mut CountingTarget, Rectangle)) -> CountingTarget {
    let mut target = CountingTarget::new(w, h);
    let full = Rectangle::new(Point::zero(), Size::new(w, h));
    draw(&mut target, full);
    assert!(target.shows_something_in(full), "{w}x{h}: blank frame");
    target
}

/// An upper bound `factor * smaller + slack` for the next size up.
#[derive(Clone, Copy)]
struct Bound {
    factor: f64,
    slack: usize,
}

/// The starting bound: cost proportional to a length gives a factor of 2.
const LENGTH_BOUND: Bound = Bound {
    factor: 2.5,
    slack: 8,
};

/// For charts that send the same calls at every size (measured x1.00): one
/// fill per cell, box, whisker or symbol, and labels in a fixed font. Far
/// below `LENGTH_BOUND`, so that even a cost that starts to follow a length,
/// such as a fill per row of a box, is noticed.
const CONSTANT_BOUND: Bound = Bound {
    factor: 1.25,
    slack: 8,
};

/// Check both doublings of `SIZES` against `bound`, which must itself be
/// stricter than the growth of the area.
fn size_scaling_check(transactions: [usize; 3], bound: Bound) -> Result<(), String> {
    for (step, pair) in transactions.windows(2).enumerate() {
        let (small, large) = (pair[0], pair[1]);
        let limit = bound.factor * small as f64 + bound.slack as f64;
        if limit >= 4.0 * small as f64 {
            return Err(format!("limit {limit} is not below 4 x {small}"));
        }
        if large as f64 > limit {
            return Err(format!(
                "{:?} -> {:?}: {small} -> {large} transactions, above {} x + {}",
                SIZES[step],
                SIZES[step + 1],
                bound.factor,
                bound.slack
            ));
        }
    }
    Ok(())
}

/// The transactions of `draw` at every size of `SIZES`, printed.
fn measure_sizes(name: &str, mut draw: impl FnMut(&mut CountingTarget, Rectangle)) -> [usize; 3] {
    let t = SIZES.map(|(w, h)| frame(w, h, &mut draw).transactions());
    eprintln!(
        "size | {name:<28} | 120x80 {:>5} | 240x160 {:>5} (x{:.2}) | 480x320 {:>5} (x{:.2})",
        t[0],
        t[1],
        t[1] as f64 / t[0] as f64,
        t[2],
        t[2] as f64 / t[1] as f64,
    );
    t
}

fn assert_size_scaling(name: &str, bound: Bound, draw: impl FnMut(&mut CountingTarget, Rectangle)) {
    if let Err(e) = size_scaling_check(measure_sizes(name, draw), bound) {
        panic!("{name}: {e}");
    }
}

/// `2n` items may cost at most this many times as much as `n`, plus a few
/// transactions; 2 is linear.
fn assert_data_scaling(name: &str, (n, t_n): (usize, usize), (m, t_m): (usize, usize)) {
    assert_eq!(m, 2 * n);
    eprintln!(
        "data | {name:<28} | n={n:>3} {t_n:>5} | n={m:>3} {t_m:>5} (x{:.2})",
        t_m as f64 / t_n as f64
    );
    let limit = 2.2 * t_n as f64 + 8.0;
    assert!(
        t_m as f64 <= limit,
        "{name}: {t_n} transactions for {n} items, {t_m} for {m}, above {limit}"
    );
}

/// Number of separate runs of the columns (or rows) of `t` that hold `color`.
fn runs(t: &CountingTarget, color: Rgb565, columns: bool) -> usize {
    let Size { width, height } = t.size;
    let (outer, inner) = if columns {
        (width, height)
    } else {
        (height, width)
    };
    let (mut count, mut inside) = (0, false);
    for i in 0..outer {
        let hit = (0..inner).any(|j| {
            let (x, y) = if columns { (i, j) } else { (j, i) };
            t.pixel(x, y) == Some(color)
        });
        count += usize::from(hit && !inside);
        inside = hit;
    }
    count
}

// ---------------------------------------------------------------- gauge

/// A gauge with three threshold zones whose radius follows the display.
#[cfg(feature = "gauge")]
fn draw_gauge(t: &mut CountingTarget, vp: Rectangle) {
    use embedded_charts::{
        chart::{
            traits::{Chart, ChartConfig},
            GaugeChart,
        },
        data::{point::Point2D, series::StaticDataSeries},
    };
    let chart = GaugeChart::<Rgb565>::builder()
        .value_range(0.0, 100.0)
        .radius(vp.size.width.min(vp.size.height) * 2 / 5)
        .add_threshold_zone(0.0, 40.0, Rgb565::GREEN)
        .add_threshold_zone(40.0, 70.0, Rgb565::YELLOW)
        .add_threshold_zone(70.0, 100.0, Rgb565::RED)
        .build()
        .unwrap();
    let mut s = StaticDataSeries::<Point2D, 1>::new();
    s.push(Point2D::new(0.0, 65.0)).unwrap();
    chart.draw(&s, &ChartConfig::default(), vp, t).unwrap();
}

/// Arcs and needle are runs of rows, so they grow with the radius. Measured
/// 96, 132, 236 transactions (x1.38, x1.79); a longer radius approaches x2,
/// which `LENGTH_BOUND` allows for.
#[cfg(feature = "gauge")]
#[test]
fn gauge_size_scaling() {
    assert_size_scaling("gauge, 3 zones", LENGTH_BOUND, draw_gauge);
}

// -------------------------------------------------------------- heatmap

/// A `COLS` x `ROWS` heatmap with a white border of 1 px and no gap. No cell
/// is white or black.
#[cfg(feature = "heatmap")]
fn draw_heatmap<const COLS: usize, const ROWS: usize>(t: &mut CountingTarget, vp: Rectangle) {
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
    let ramp =
        ColorRamp::<Rgb565, 8>::from_colors(&[Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED]).unwrap();
    let chart = HeatmapChart::<Rgb565, 8>::builder()
        .ramp(ramp)
        .cell_border(Rgb565::WHITE, 1)
        .build()
        .unwrap();
    let mut data = HeatmapData::<COLS, ROWS>::new();
    for r in 0..ROWS {
        for c in 0..COLS {
            data.set(c, r, (c * ROWS + r) as f32).unwrap();
        }
    }
    chart.draw(&data, vp, t).unwrap();
}

/// One fill per cell and per border line, whatever the size. Measured 46, 46,
/// 46 transactions.
#[cfg(feature = "heatmap")]
#[test]
fn heatmap_size_scaling() {
    assert_size_scaling("heatmap 8x4, borders", CONSTANT_BOUND, draw_heatmap::<8, 4>);
}

/// Areas of one cell colour that the borders separate from each other.
#[cfg(feature = "heatmap")]
fn cells_shown(t: &CountingTarget) -> usize {
    let is_cell = |p: Point| {
        t.bounding_box().contains(p)
            && t.pixel(p.x as u32, p.y as u32)
                .is_some_and(|c| c != Rgb565::WHITE)
    };
    let mut seen = vec![false; t.frame.len()];
    let index = |p: Point| (p.y as u32 * t.size.width + p.x as u32) as usize;
    let mut count = 0;
    for start in t.bounding_box().points() {
        if !is_cell(start) || seen[index(start)] {
            continue;
        }
        count += 1;
        let mut todo = vec![start];
        seen[index(start)] = true;
        while let Some(p) = todo.pop() {
            for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let q = p + Point::from(d);
                if is_cell(q) && !seen[index(q)] {
                    seen[index(q)] = true;
                    todo.push(q);
                }
            }
        }
    }
    count
}

#[cfg(feature = "heatmap")]
#[test]
fn heatmap_data_scaling() {
    fn measure<const COLS: usize, const ROWS: usize>() -> (usize, usize) {
        let t = frame(480, 320, draw_heatmap::<COLS, ROWS>);
        assert_eq!(cells_shown(&t), COLS * ROWS, "cells drawn");
        (COLS * ROWS, t.transactions())
    }
    let (a, b, c) = (measure::<8, 4>(), measure::<8, 8>(), measure::<16, 8>());
    assert_data_scaling("heatmap cells", a, b);
    assert_data_scaling("heatmap cells", b, c);
}

// ------------------------------------------------------------- box plot

#[cfg(feature = "box-plot")]
fn draw_box_plot<const N: usize>(t: &mut CountingTarget, vp: Rectangle) {
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
    let chart = BoxPlotChart::<Rgb565>::builder()
        .box_color(Rgb565::BLUE)
        .median_color(Rgb565::RED)
        .whisker_color(Rgb565::WHITE)
        .build()
        .unwrap();
    let mut data = BoxPlotData::<N>::default();
    for i in 0..N {
        let o = (i % 5) as f32 * 2.0;
        data.push(BoxPlotStats::new(1.0 + o, 3.0 + o, 5.0 + o, 7.0 + o, 10.0 + o).unwrap())
            .unwrap();
    }
    chart.draw(&data, vp, t).unwrap();
}

/// A fixed number of fills per box. Measured 30, 30, 30 transactions.
#[cfg(feature = "box-plot")]
#[test]
fn box_plot_size_scaling() {
    assert_size_scaling("box plot, 5 boxes", CONSTANT_BOUND, draw_box_plot::<5>);
}

#[cfg(feature = "box-plot")]
#[test]
fn box_plot_data_scaling() {
    fn measure<const N: usize>() -> (usize, usize) {
        let t = frame(480, 320, draw_box_plot::<N>);
        assert_eq!(runs(&t, Rgb565::BLUE, true), N, "boxes drawn");
        (N, t.transactions())
    }
    let (a, b, c) = (measure::<8>(), measure::<16>(), measure::<32>());
    assert_data_scaling("box plot boxes", a, b);
    assert_data_scaling("box plot boxes", b, c);
}

// ----------------------------------------------------------- error bars

/// `N` points with whiskers in y and x.
#[cfg(feature = "error-bars")]
fn draw_error_bars<const N: usize>(t: &mut CountingTarget, vp: Rectangle) {
    use embedded_charts::{
        chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue},
        data::point::Point2D,
    };
    let renderer = ErrorBarRenderer::<Rgb565>::builder()
        .color(Rgb565::WHITE)
        .build();
    let mut data = ErrorBarData::<N>::new();
    for i in 0..N {
        let y = 20.0 + [0.0, 7.0, 10.0, 4.0, -6.0, -10.0, -3.0, 5.0][i % 8];
        data.push(ErrorPoint::new(
            Point2D::new(i as f32, y),
            ErrorValue::symmetric(3.0).with_x(0.2),
        ))
        .unwrap();
    }
    renderer.draw(&data, vp, t).unwrap();
}

/// A fixed number of fills per point. Measured 48, 48, 48 transactions.
#[cfg(feature = "error-bars")]
#[test]
fn error_bars_size_scaling() {
    assert_size_scaling("error bars, 8 points", CONSTANT_BOUND, draw_error_bars::<8>);
}

#[cfg(feature = "error-bars")]
#[test]
fn error_bars_data_scaling() {
    fn measure<const N: usize>() -> (usize, usize) {
        let t = frame(480, 320, draw_error_bars::<N>);
        assert_eq!(runs(&t, Rgb565::WHITE, true), N, "points drawn");
        (N, t.transactions())
    }
    let (a, b, c) = (measure::<8>(), measure::<16>(), measure::<32>());
    assert_data_scaling("error bar points", a, b);
    assert_data_scaling("error bar points", b, c);
}

// ---------------------------------------------------------------- curve

/// A curve through 8 points without area fill. It is drawn through
/// `draw_iter`, so its transactions are mostly its pixels: they grow with its
/// length. Measured 228, 375, 667 transactions (x1.64, x1.78); long strokes
/// approach x2, which `LENGTH_BOUND` allows for.
#[cfg(feature = "line")]
#[test]
fn curve_size_scaling() {
    use embedded_charts::{
        chart::{
            traits::{Chart, ChartConfig},
            CurveChart,
        },
        data::{point::Point2D, series::StaticDataSeries},
    };
    let chart = CurveChart::<Rgb565>::builder()
        .line_color(Rgb565::YELLOW)
        .build()
        .unwrap();
    let mut s = StaticDataSeries::<Point2D, 256>::new();
    for (i, y) in [20.0, 26.0, 33.0, 35.0, 30.0, 18.0, 8.0, 5.0]
        .into_iter()
        .enumerate()
    {
        s.push(Point2D::new(i as f32, y)).unwrap();
    }
    assert_size_scaling("curve, 8 points, no area", LENGTH_BOUND, |t, vp| {
        chart.draw(&s, &ChartConfig::default(), vp, t).unwrap();
    });
}

// --------------------------------------------------------------- legend

/// A vertical standard legend of `n` line entries in red.
fn draw_legend(n: usize, t: &mut CountingTarget, vp: Rectangle) {
    use embedded_charts::legend::{
        LegendBuilder, LegendRenderer, StandardLegendBuilder, StandardLegendRenderer,
    };
    let mut builder = StandardLegendBuilder::<Rgb565>::new();
    for i in 0..n {
        builder = builder
            .add_line_entry(&format!("S{i:02}"), Rgb565::RED)
            .unwrap();
    }
    StandardLegendRenderer::<Rgb565>::new()
        .render(&builder.build().unwrap(), vp, t)
        .unwrap();
}

/// Entries have a fixed size, and the legend fills the display. Measured 133,
/// 133, 133 transactions.
#[test]
fn legend_size_scaling() {
    assert_size_scaling("legend, 3 entries", CONSTANT_BOUND, |t, vp| {
        draw_legend(3, t, vp)
    });
}

#[test]
fn legend_data_scaling() {
    let measure = |n: usize| {
        let t = frame(480, 320, |t, vp| draw_legend(n, t, vp));
        assert_eq!(runs(&t, Rgb565::RED, false), n, "entries drawn");
        (n, t.transactions())
    };
    let (a, b, c) = (measure(4), measure(8), measure(16));
    assert_data_scaling("legend entries", a, b);
    assert_data_scaling("legend entries", b, c);
}

// ------------------------------------------------------------ dashboard

/// A 2x2 `SimpleDashboard` with a gauge, a heatmap, a box plot and error bars.
/// Measured 164, 211, 253 transactions (x1.29, x1.20). The gauge is the one
/// panel that grows with the size, so the bound is that of a length.
#[cfg(all(
    feature = "gauge",
    feature = "heatmap",
    feature = "box-plot",
    feature = "error-bars"
))]
#[test]
fn dashboard_size_scaling() {
    use embedded_charts::dashboard::{GridPosition, SimpleDashboard};
    let dash = SimpleDashboard::new(2, 2, 4);
    assert_size_scaling("dashboard 2x2, 4 panels", LENGTH_BOUND, |t, vp| {
        let panels = [(0, 0), (0, 1), (1, 0), (1, 1)]
            .map(|(r, c)| dash.get_viewport(GridPosition::new(r, c), vp));
        draw_gauge(t, panels[0]);
        draw_heatmap::<8, 4>(t, panels[1]);
        draw_box_plot::<5>(t, panels[2]);
        draw_error_bars::<8>(t, panels[3]);
        for (i, panel) in panels.into_iter().enumerate() {
            assert!(t.shows_something_in(panel), "panel {i} is blank");
        }
    });
}

// ------------------------------------------------------------- can fail

/// A fill that sends every pixel through `draw_iter` must be rejected, or the
/// size-scaling tests above could not catch one.
#[test]
fn size_scaling_check_rejects_a_per_pixel_fill() {
    let t = measure_sizes("per-pixel fill (must fail)", |t, vp| {
        t.draw_iter(vp.points().map(|p| Pixel(p, Rgb565::RED)))
            .unwrap();
    });
    assert_eq!(t, SIZES.map(|(w, h)| (w * h) as usize + 1));
    let error = size_scaling_check(t, LENGTH_BOUND).unwrap_err();
    assert!(error.contains("transactions, above"), "{error}");
}
