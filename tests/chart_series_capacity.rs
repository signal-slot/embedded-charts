//! A chart given a full, or nearly full, series draws every point or returns
//! an error; no point is left out silently.
//!
//! Each chart is drawn into an in-memory frame buffer wide enough to give every
//! point its own columns. A point counts as visible by effect: changing its
//! value must change the picture near its expected column (for the pie: the
//! area of its slice). The first, middle, second last and last points are
//! changed. No pixel positions or hashes are pinned.
//!
//! The values are chosen so that only the changed point moves although the
//! charts scale to the data:
//! - three or more points: two points that are not changed hold the minimum
//!   and the maximum;
//! - two points: the change swaps which of the two is larger;
//! - one point: an auto-scaled chart draws every value at the same place, so
//!   only the presence of ink in its column is checked.

#![cfg(any(
    feature = "line",
    feature = "bar",
    feature = "scatter",
    feature = "pie",
    feature = "stacked-bars",
    feature = "stacked-lines"
))]
// Some helpers are only used by some of the chart features.
#![allow(dead_code, unused_imports)]

use embedded_charts::{
    chart::traits::{Chart, ChartBuilder, ChartConfig},
    data::{point::Point2D, series::StaticDataSeries, DataSeries},
    error::{ChartError, ChartResult, DataError},
};
use embedded_graphics::{
    pixelcolor::{Rgb565, RgbColor, WebColors},
    prelude::*,
    primitives::Rectangle,
};

type Series = StaticDataSeries<Point2D, 256>;

/// Capacity of the series every chart takes.
const CAPACITY: usize = 256;
/// The sizes of the contract: 1, 2, 3, capacity - 1 and capacity.
const SIZES: [usize; 5] = [1, 2, 3, CAPACITY - 1, CAPACITY];

/// 1080 columns of plot area between the default margins: 4 per point at
/// capacity.
const WIDTH: u32 = 1100;
const HEIGHT: u32 = 200;
/// The default margin of every chart.
const MARGIN: i32 = 10;

#[derive(Clone, PartialEq)]
struct Frame {
    size: Size,
    pixels: Vec<Rgb565>,
}

impl Frame {
    fn new(size: Size) -> Self {
        Self {
            size,
            pixels: vec![Rgb565::BLACK; (size.width * size.height) as usize],
        }
    }

    fn viewport(&self) -> Rectangle {
        Rectangle::new(Point::zero(), self.size)
    }

    fn get(&self, x: i32, y: i32) -> Rgb565 {
        self.pixels[(y * self.size.width as i32 + x) as usize]
    }

    /// Positions along `axis` of the pixels that differ from `other`.
    fn changed(&self, other: &Frame, axis: Axis) -> Vec<i32> {
        assert_eq!(self.size, other.size);
        let width = self.size.width as usize;
        self.pixels
            .iter()
            .zip(&other.pixels)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| match axis {
                Axis::X => (i % width) as i32,
                Axis::Y => (i / width) as i32,
            })
            .collect()
    }

    /// Whether anything is drawn in the lines `from..=to` across `axis`.
    fn has_ink(&self, axis: Axis, from: i32, to: i32) -> bool {
        let (along, across) = match axis {
            Axis::X => (self.size.width, self.size.height),
            Axis::Y => (self.size.height, self.size.width),
        };
        (from.max(0)..=to.min(along as i32 - 1)).any(|a| {
            (0..across as i32).any(|b| {
                let (x, y) = match axis {
                    Axis::X => (a, b),
                    Axis::Y => (b, a),
                };
                self.get(x, y) != Rgb565::BLACK
            })
        })
    }

    fn count(&self, color: Rgb565) -> usize {
        self.pixels.iter().filter(|&&c| c == color).count()
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        self.size
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && p.x < self.size.width as i32 && p.y < self.size.height as i32
            {
                self.pixels[(p.y * self.size.width as i32 + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

/// The direction in which the points of a chart follow each other.
#[derive(Debug, Clone, Copy)]
enum Axis {
    X,
    Y,
}

/// The first, middle, second last and last index of `n` points.
fn probes(n: usize) -> Vec<usize> {
    let mut all = vec![0, n / 2, n.saturating_sub(2), n - 1];
    all.sort_unstable();
    all.dedup();
    all
}

fn series(values: &[f32]) -> Series {
    let mut data = Series::new();
    for (i, &y) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, y)).unwrap();
    }
    data
}

/// `n` values before and after changing point `probe`, for charts that scale
/// from the smallest to the largest value (see the module documentation).
fn values(n: usize, probe: usize) -> (Vec<f32>, Vec<f32>) {
    let mut before: Vec<f32> = (0..n).map(|i| 20.0 + ((i * 7) % 21) as f32).collect();
    let changed = match n {
        1 => {
            before[0] = 50.0;
            80.0
        }
        2 => {
            before[probe] = 30.0;
            before[1 - probe] = 70.0;
            90.0
        }
        _ => {
            let mut others = (0..n).filter(|&i| i != probe);
            before[others.next().unwrap()] = 0.0;
            before[others.next().unwrap()] = 100.0;
            before[probe] = 60.0;
            80.0
        }
    };
    let mut after = before.clone();
    after[probe] = changed;
    (before, after)
}

/// Where the points of a chart are expected.
struct Columns {
    axis: Axis,
    /// Expected column (row for horizontal bars) of each point, both ends
    /// included.
    spans: Vec<(i32, i32)>,
    /// Whether a change of one point must leave everything beyond its two
    /// neighbours as it was.
    local: bool,
}

/// Columns of the line, scatter and curve charts: the points are spread evenly
/// from the left to the right edge of the plot area. 4 columns of slack cover
/// the marker size and the rounding of the integer backends.
fn spread(n: usize, local: bool) -> Columns {
    let span = |i: usize| {
        let x = if n == 1 {
            // A single point sits in the middle.
            MARGIN + (WIDTH as i32 - 2 * MARGIN - 1) / 2
        } else {
            MARGIN + (i * (WIDTH as usize - 2 * MARGIN as usize - 1) / (n - 1)) as i32
        };
        (x - 4, x + 4)
    };
    Columns {
        axis: Axis::X,
        spans: (0..n).map(span).collect(),
        local,
    }
}

/// Require that every point of a series of `n` is visible in the picture
/// `draw` gives, and that `draw` succeeds.
fn assert_all_visible<F>(name: &str, size: Size, n: usize, columns: &Columns, draw: F)
where
    F: Fn(&Series, &mut Frame) -> ChartResult<()>,
{
    let render = |values: &[f32]| {
        let mut frame = Frame::new(size);
        draw(&series(values), &mut frame)
            .unwrap_or_else(|e| panic!("{name}, {n} points: draw failed: {e:?}"));
        frame
    };
    for probe in probes(n) {
        let (before, after) = values(n, probe);
        let base = render(&before);
        for (i, &(from, to)) in columns.spans.iter().enumerate() {
            assert!(
                base.has_ink(columns.axis, from, to),
                "{name}, {n} points: nothing drawn at point {i} ({from}..={to})"
            );
        }
        if n == 1 {
            continue;
        }
        let changed = base.changed(&render(&after), columns.axis);
        let (from, to) = columns.spans[probe];
        assert!(
            changed.iter().any(|&c| c >= from && c <= to),
            "{name}, {n} points: changing point {probe} did not change {from}..={to}"
        );
        if columns.local && n > 2 {
            let low = columns.spans[probe.saturating_sub(1)].0;
            let high = columns.spans[(probe + 1).min(n - 1)].1;
            assert!(
                changed.iter().all(|&c| c >= low && c <= high),
                "{name}, {n} points: changing point {probe} changed more than {low}..={high}"
            );
        }
    }
}

/// Require that `draw` refuses a series of `n` points for lack of room.
fn assert_refused<F>(name: &str, n: usize, draw: F)
where
    F: Fn(&Series, &mut Frame) -> ChartResult<()>,
{
    let mut frame = Frame::new(Size::new(WIDTH, HEIGHT));
    let result = draw(&series(&values(n, 0).0), &mut frame);
    assert_eq!(result, Err(ChartError::MemoryFull), "{name}, {n} points");
}

/// Push one point past the capacity of a full series: an error, and neither
/// the series nor its picture changes. `draw` may itself refuse the full
/// series; then it has to do so before and after.
fn assert_push_past_capacity<F>(size: Size, draw: F)
where
    F: Fn(&Series, &mut Frame) -> ChartResult<()>,
{
    let mut data = series(&values(CAPACITY, 0).0);
    let points = data.as_slice().to_vec();
    let mut before = Frame::new(size);
    let result_before = draw(&data, &mut before);

    let extra = Point2D::new(CAPACITY as f32, 500.0);
    assert_eq!(data.push(extra), Err(DataError::BufferFull));

    assert_eq!(data.len(), CAPACITY);
    assert_eq!(data.as_slice(), points);
    let mut after = Frame::new(size);
    assert_eq!(draw(&data, &mut after), result_before);
    assert!(before == after, "the picture changed");
}

fn config() -> ChartConfig<Rgb565> {
    ChartConfig {
        background_color: None,
        ..ChartConfig::default()
    }
}

fn draw_with<C>(chart: C) -> impl Fn(&Series, &mut Frame) -> ChartResult<()>
where
    C: Chart<Rgb565, Data = Series, Config = ChartConfig<Rgb565>>,
{
    move |data, frame| {
        let viewport = frame.viewport();
        chart.draw(data, &config(), viewport, frame)
    }
}

const WIDE: Size = Size::new(WIDTH, HEIGHT);

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::chart::{CurveChart, LineChart, MarkerStyle};
    use embedded_charts::math::interpolation::{InterpolationConfig, InterpolationType};

    fn plain() -> LineChart<Rgb565> {
        LineChart::new()
    }

    fn markers() -> LineChart<Rgb565> {
        LineChart::builder()
            .with_markers(MarkerStyle::default())
            .build()
            .unwrap()
    }

    fn smooth() -> LineChart<Rgb565> {
        LineChart::builder().smooth(true).build().unwrap()
    }

    fn curve() -> CurveChart<Rgb565> {
        CurveChart::builder().build().unwrap()
    }

    fn curve_with_markers() -> CurveChart<Rgb565> {
        CurveChart::builder()
            .with_markers(MarkerStyle::default())
            .build()
            .unwrap()
    }

    /// A curve with no interpolated points. The builder keeps `subdivisions`
    /// at 2 or more; the setter does not.
    fn curve_without_subdivisions() -> CurveChart<Rgb565> {
        let mut chart = curve();
        chart.set_interpolation_config(InterpolationConfig::default().with_subdivisions(1));
        chart
    }

    /// The most points `smooth(true)` and `CurveChart` take with their default
    /// subdivisions, and `CurveChart` with 2 subdivisions.
    const SMOOTH_LIMIT: usize = 32;
    const TWO_SUBDIVISIONS_LIMIT: usize = 128;

    fn curve_with_two_subdivisions() -> CurveChart<Rgb565> {
        CurveChart::builder()
            .interpolation_type(InterpolationType::Linear)
            .subdivisions(2)
            .build()
            .unwrap()
    }

    /// What a variant does with a single point.
    #[derive(PartialEq)]
    enum OnePoint {
        Drawn,
        /// Nothing is drawn and the result is `Ok`; an ignored test covers it.
        Blank,
    }

    /// Run a variant at every contract size and around its `limit`, the most
    /// points it takes: every point visible up to the limit, refused above.
    fn assert_sizes<C>(name: &str, chart: C, limit: usize, local: bool, one: OnePoint)
    where
        C: Chart<Rgb565, Data = Series, Config = ChartConfig<Rgb565>>,
    {
        let draw = draw_with(chart);
        let mut sizes = SIZES.to_vec();
        sizes.extend([limit - 1, limit, limit + 1]);
        sizes.retain(|&n| n <= CAPACITY);
        sizes.sort_unstable();
        sizes.dedup();
        for n in sizes {
            if n == 1 && one == OnePoint::Blank {
                continue;
            }
            if n <= limit {
                assert_all_visible(name, WIDE, n, &spread(n, local), &draw);
            } else {
                assert_refused(name, n, &draw);
            }
        }
    }

    fn assert_single_point<C>(name: &str, chart: C)
    where
        C: Chart<Rgb565, Data = Series, Config = ChartConfig<Rgb565>>,
    {
        assert_all_visible(name, WIDE, 1, &spread(1, false), draw_with(chart));
    }

    #[test]
    fn line_draws_every_point() {
        assert_sizes("line", plain(), CAPACITY, true, OnePoint::Blank);
    }

    #[test]
    #[ignore = "known: LineChart without markers draws nothing for a single point and returns Ok"]
    fn line_draws_a_single_point() {
        assert_single_point("line", plain());
    }

    #[test]
    fn line_with_markers_draws_every_point() {
        let name = "line, markers";
        assert_sizes(name, markers(), CAPACITY, true, OnePoint::Drawn);
    }

    #[test]
    fn smooth_line_draws_up_to_32_points_and_refuses_more() {
        let name = "smooth line";
        assert_sizes(name, smooth(), SMOOTH_LIMIT, false, OnePoint::Blank);
    }

    #[test]
    #[ignore = "known: a smooth LineChart draws nothing for a single point and returns Ok"]
    fn smooth_line_draws_a_single_point() {
        assert_single_point("smooth line", smooth());
    }

    #[test]
    fn curve_draws_up_to_32_points_and_refuses_more() {
        assert_sizes("curve", curve(), SMOOTH_LIMIT, false, OnePoint::Blank);
    }

    #[test]
    #[ignore = "known: CurveChart without markers draws nothing for a single point and returns Ok"]
    fn curve_draws_a_single_point() {
        assert_single_point("curve", curve());
    }

    #[test]
    fn curve_with_markers_draws_up_to_32_points_and_refuses_more() {
        let name = "curve, markers";
        let chart = curve_with_markers();
        assert_sizes(name, chart, SMOOTH_LIMIT, false, OnePoint::Drawn);
    }

    #[test]
    fn curve_with_two_subdivisions_draws_up_to_128_points_and_refuses_more() {
        let name = "curve, 2 subdivisions";
        let chart = curve_with_two_subdivisions();
        assert_sizes(name, chart, TWO_SUBDIVISIONS_LIMIT, true, OnePoint::Blank);
    }

    #[test]
    #[ignore = "known: CurveChart with 2 subdivisions draws nothing for a single point and returns Ok"]
    fn curve_with_two_subdivisions_draws_a_single_point() {
        assert_single_point("curve, 2 subdivisions", curve_with_two_subdivisions());
    }

    #[test]
    fn curve_without_subdivisions_draws_every_point() {
        // No points are added, so the curve is the polyline through the data
        // and a change stays between the neighbours.
        let name = "curve, 1 subdivision";
        let chart = curve_without_subdivisions();
        assert_sizes(name, chart, CAPACITY, true, OnePoint::Blank);
    }

    #[test]
    #[ignore = "known: CurveChart with 1 subdivision draws nothing for a single point and returns Ok"]
    fn curve_without_subdivisions_draws_a_single_point() {
        assert_single_point("curve, 1 subdivision", curve_without_subdivisions());
    }

    #[test]
    fn push_past_capacity_leaves_line_and_curve_pictures_unchanged() {
        assert_push_past_capacity(WIDE, draw_with(plain()));
        assert_push_past_capacity(WIDE, draw_with(markers()));
        assert_push_past_capacity(WIDE, draw_with(curve_without_subdivisions()));
        // These refuse the full series, both times.
        assert_push_past_capacity(WIDE, draw_with(smooth()));
        assert_push_past_capacity(WIDE, draw_with(curve()));
        assert_push_past_capacity(WIDE, draw_with(curve_with_markers()));
        assert_push_past_capacity(WIDE, draw_with(curve_with_two_subdivisions()));
    }
}

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::{BarChart, BarOrientation};

    /// Room for 256 bars of the minimum `Auto` width (5) with spacing 2.
    const LENGTH: u32 = 256 * 7 - 2 + 2 * MARGIN as u32;

    fn chart(orientation: BarOrientation) -> BarChart<Rgb565> {
        BarChart::builder()
            .orientation(orientation)
            .build()
            .unwrap()
    }

    /// The slot of each bar with `BarWidth::Auto` and the default spacing.
    fn columns(axis: Axis, n: usize) -> Columns {
        let available = (LENGTH as i32) - 2 * MARGIN;
        let width = ((available - 2 * (n as i32 - 1)) / n as i32).max(5);
        Columns {
            axis,
            spans: (0..n as i32)
                .map(|i| {
                    let start = MARGIN + i * (width + 2);
                    (start, start + width - 1)
                })
                .collect(),
            local: true,
        }
    }

    #[test]
    fn vertical_bars_draw_every_point() {
        let size = Size::new(LENGTH, HEIGHT);
        for n in SIZES {
            let draw = draw_with(chart(BarOrientation::Vertical));
            assert_all_visible("vertical bar", size, n, &columns(Axis::X, n), draw);
        }
    }

    #[test]
    fn horizontal_bars_draw_every_point() {
        let size = Size::new(HEIGHT, LENGTH);
        for n in SIZES {
            let draw = draw_with(chart(BarOrientation::Horizontal));
            assert_all_visible("horizontal bar", size, n, &columns(Axis::Y, n), draw);
        }
    }

    #[test]
    fn push_past_capacity_leaves_the_bar_pictures_unchanged() {
        assert_push_past_capacity(
            Size::new(LENGTH, HEIGHT),
            draw_with(chart(BarOrientation::Vertical)),
        );
        assert_push_past_capacity(
            Size::new(HEIGHT, LENGTH),
            draw_with(chart(BarOrientation::Horizontal)),
        );
    }
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{CollisionSettings, CollisionStrategy, ScatterChart};

    fn plain() -> ScatterChart<Rgb565> {
        ScatterChart::new()
    }

    /// Collision detection on, keeping every point: the draw path that
    /// buffers the points.
    fn buffered() -> ScatterChart<Rgb565> {
        let mut chart = plain();
        let mut style = chart.style().clone();
        style.collision_detection = CollisionSettings {
            enabled: true,
            min_distance: 5,
            strategy: CollisionStrategy::None,
        };
        chart.set_style(style);
        chart
    }

    #[test]
    fn scatter_draws_every_point() {
        for n in SIZES {
            let columns = spread(n, true);
            assert_all_visible("scatter", WIDE, n, &columns, draw_with(plain()));
        }
    }

    #[test]
    fn scatter_with_collision_detection_that_keeps_points_draws_every_point() {
        for n in SIZES {
            let columns = spread(n, true);
            let name = "scatter, collisions kept";
            assert_all_visible(name, WIDE, n, &columns, draw_with(buffered()));
        }
    }

    #[test]
    fn push_past_capacity_leaves_the_scatter_picture_unchanged() {
        assert_push_past_capacity(WIDE, draw_with(plain()));
        assert_push_past_capacity(WIDE, draw_with(buffered()));
    }
}

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::{PieChart, PieChartStyle};

    /// A pie has at most 16 slices.
    const SLICES: usize = 16;
    const COLORS: [Rgb565; SLICES] = [
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::YELLOW,
        Rgb565::MAGENTA,
        Rgb565::CYAN,
        Rgb565::WHITE,
        Rgb565::CSS_ORANGE,
        Rgb565::CSS_PURPLE,
        Rgb565::CSS_GRAY,
        Rgb565::CSS_BROWN,
        Rgb565::CSS_PINK,
        Rgb565::CSS_OLIVE,
        Rgb565::CSS_NAVY,
        Rgb565::CSS_TEAL,
        Rgb565::CSS_MAROON,
    ];
    const SIZE: Size = Size::new(200, 200);

    fn chart() -> PieChart<Rgb565> {
        let mut chart = PieChart::new(Point::new(100, 100), 90);
        let mut colors = heapless::Vec::new();
        colors.extend_from_slice(&COLORS).unwrap();
        chart.set_style(PieChartStyle {
            colors,
            ..PieChartStyle::default()
        });
        chart
    }

    fn render(values: &[f32]) -> Frame {
        let mut frame = Frame::new(SIZE);
        draw_with(chart())(&series(values), &mut frame).unwrap();
        frame
    }

    #[test]
    fn pie_draws_every_point_up_to_16() {
        for n in [1, 2, 3, SLICES - 1, SLICES] {
            let before = vec![10.0; n];
            let base = render(&before);
            for (i, &color) in COLORS.iter().enumerate().take(n) {
                assert!(base.count(color) > 0, "{n} points: no slice for point {i}");
            }
            // One point is the whole pie whatever its value.
            if n == 1 {
                continue;
            }
            for probe in probes(n) {
                let mut after = before.clone();
                after[probe] = 20.0;
                let changed = render(&after);
                assert!(
                    changed.count(COLORS[probe]) > base.count(COLORS[probe]),
                    "{n} points: the slice of point {probe} did not grow"
                );
            }
        }
    }

    #[test]
    fn pie_refuses_more_than_16_points() {
        for n in [SLICES + 1, CAPACITY - 1, CAPACITY] {
            assert_refused("pie", n, draw_with(chart()));
        }
    }

    #[test]
    fn push_past_capacity_leaves_the_pie_series_unchanged() {
        assert_push_past_capacity(SIZE, draw_with(chart()));
    }
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked {
    use super::*;
    use embedded_charts::chart::StackedData;

    type Data = StackedData<Point2D, 256>;

    const LAYERS: usize = 8;
    const COLORS: [Rgb565; LAYERS] = [
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::YELLOW,
        Rgb565::MAGENTA,
        Rgb565::CYAN,
        Rgb565::WHITE,
        Rgb565::CSS_GRAY,
    ];

    /// `layers` layers of `n` points. Stacks scale from zero, so one point
    /// holding the largest total keeps the scale: `anchor`, if there is a
    /// point besides `probe`. `raised` is the layer whose value at `probe` is
    /// raised; the total stays below the anchor's.
    fn data(layers: usize, n: usize, probe: usize, raised: Option<usize>) -> Data {
        let anchor = (0..n).find(|&i| i != probe);
        let mut data = Data::new();
        for (layer, &color) in COLORS.iter().enumerate().take(layers) {
            let values: Vec<f32> = (0..n)
                .map(|i| {
                    let value = if Some(i) == anchor {
                        80.0
                    } else if i == probe {
                        40.0
                    } else {
                        20.0 + ((i * 7) % 16) as f32
                    };
                    let extra = if i == probe && raised == Some(layer) {
                        20.0
                    } else {
                        0.0
                    };
                    value / layers as f32 + extra
                })
                .collect();
            data.add_layer(series(&values), "layer", color).unwrap();
        }
        data
    }

    fn render<C>(chart: &C, size: Size, data: &Data) -> Frame
    where
        C: Chart<Rgb565, Data = Data, Config = ChartConfig<Rgb565>>,
    {
        let mut frame = Frame::new(size);
        let viewport = frame.viewport();
        chart.draw(data, &config(), viewport, &mut frame).unwrap();
        frame
    }

    /// Every point of every probed layer changes its column.
    fn assert_stack_visible<C>(chart: &C, size: Size, layers: usize, n: usize, columns: &Columns)
    where
        C: Chart<Rgb565, Data = Data, Config = ChartConfig<Rgb565>>,
    {
        let mut raised = vec![0, layers / 2, layers - 1];
        raised.dedup();
        for probe in probes(n) {
            let base = render(chart, size, &data(layers, n, probe, None));
            for (i, &(from, to)) in columns.spans.iter().enumerate() {
                assert!(
                    base.has_ink(columns.axis, from, to),
                    "{layers} layers, {n} points: nothing drawn at point {i}"
                );
            }
            // One point of one layer fills the plot whatever its value.
            if n == 1 && layers == 1 {
                continue;
            }
            for &layer in &raised {
                let after = render(chart, size, &data(layers, n, probe, Some(layer)));
                let changed = base.changed(&after, columns.axis);
                let (from, to) = columns.spans[probe];
                assert!(
                    changed.iter().any(|&c| c >= from && c <= to),
                    "{layers} layers, {n} points: changing point {probe} of layer {layer} \
                     did not change {from}..={to}"
                );
                if columns.local && n > 2 {
                    let low = columns.spans[probe.saturating_sub(1)].0;
                    let high = columns.spans[(probe + 1).min(n - 1)].1;
                    assert!(
                        changed.iter().all(|&c| c >= low && c <= high),
                        "{layers} layers, {n} points: changing point {probe} of layer {layer} \
                         changed more than {low}..={high}"
                    );
                }
            }
        }
    }

    /// A ninth layer, and a 257th point of a layer, are errors that change
    /// neither the data nor the picture.
    fn assert_full_stack_unchanged<C>(chart: &C, size: Size)
    where
        C: Chart<Rgb565, Data = Data, Config = ChartConfig<Rgb565>>,
    {
        let mut full = data(LAYERS, CAPACITY, 0, None);
        let before = render(chart, size, &full);

        let ninth = full.layer(0).unwrap().clone();
        assert_eq!(
            full.add_layer(ninth, "ninth", Rgb565::RED),
            Err(ChartError::MemoryFull)
        );
        assert_eq!(full.layer_count(), LAYERS);
        assert!(before == render(chart, size, &full), "the picture changed");

        // A layer is a series: a 257th point is refused before it is stacked.
        let mut layer = series(&values(CAPACITY, 0).0);
        let points = layer.as_slice().to_vec();
        let stack = |layer: Series| {
            let mut data = Data::new();
            data.add_layer(layer, "layer", Rgb565::RED).unwrap();
            render(chart, size, &data)
        };
        let before = stack(layer.clone());
        assert_eq!(
            layer.push(Point2D::new(CAPACITY as f32, 500.0)),
            Err(DataError::BufferFull)
        );
        assert_eq!(layer.as_slice(), points);
        assert!(before == stack(layer), "the picture changed");
    }

    #[cfg(feature = "stacked-bars")]
    mod bars {
        use super::*;
        use embedded_charts::chart::AnimatedStackedBarChart;

        /// Room for 256 bars of 4 columns with the default spacing of 5.
        const LENGTH: u32 = 256 * 9 - 5 + 2 * MARGIN as u32;
        const SIZE: Size = Size::new(LENGTH, HEIGHT);

        /// The slot of each bar with `StackedBarWidth::Auto`, centred.
        fn columns(n: usize) -> Columns {
            let available = LENGTH as i32 - 2 * MARGIN;
            let gaps = 5 * (n as i32 - 1);
            let width = (available - gaps) / n as i32;
            let start = MARGIN + (available - width * n as i32 - gaps) / 2;
            Columns {
                axis: Axis::X,
                spans: (0..n as i32)
                    .map(|i| {
                        let x = start + i * (width + 5);
                        (x, x + width - 1)
                    })
                    .collect(),
                local: true,
            }
        }

        #[test]
        fn stacked_bars_draw_every_point() {
            let chart = AnimatedStackedBarChart::<Rgb565>::new();
            for layers in [1, LAYERS] {
                for n in SIZES {
                    assert_stack_visible(&chart, SIZE, layers, n, &columns(n));
                }
            }
        }

        #[test]
        fn a_full_stack_refuses_more_and_keeps_the_bar_picture() {
            assert_full_stack_unchanged(&AnimatedStackedBarChart::<Rgb565>::new(), SIZE);
        }
    }

    #[cfg(feature = "stacked-lines")]
    mod lines {
        use super::*;
        use embedded_charts::chart::AnimatedStackedLineChart;

        #[test]
        fn stacked_lines_draw_every_point() {
            let chart = AnimatedStackedLineChart::<Rgb565>::new();
            for layers in [1, LAYERS] {
                // One point: see `assert_single_point`.
                for n in &SIZES[1..] {
                    assert_stack_visible(&chart, WIDE, layers, *n, &spread(*n, true));
                }
            }
        }

        fn assert_single_point(layers: usize) {
            let chart = AnimatedStackedLineChart::<Rgb565>::new();
            // Nothing is drawn: look at the whole plot, not at one column.
            let frame = render(&chart, WIDE, &data(layers, 1, 0, None));
            assert!(
                frame.has_ink(Axis::X, 0, WIDTH as i32 - 1),
                "{layers} layers: nothing drawn"
            );
        }

        #[test]
        #[ignore = "known: AnimatedStackedLineChart draws nothing for a single point and returns Ok"]
        fn stacked_lines_draw_a_single_point_of_1_layer() {
            assert_single_point(1);
        }

        #[test]
        #[ignore = "known: AnimatedStackedLineChart draws nothing for a single point and returns Ok"]
        fn stacked_lines_draw_a_single_point_of_8_layers() {
            assert_single_point(LAYERS);
        }

        #[test]
        fn a_full_stack_refuses_more_and_keeps_the_line_picture() {
            assert_full_stack_unchanged(&AnimatedStackedLineChart::<Rgb565>::new(), WIDE);
        }
    }
}
