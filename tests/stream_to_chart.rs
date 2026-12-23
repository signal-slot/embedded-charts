//! Charts drawn from a `PointRingBuffer` or a `SlidingWindowSeries` show the
//! newest points in time order.
//!
//! Each picture from a buffer is compared pixel for pixel with the picture from
//! a `VecDeque` that models it. All data are small integers, exact under every
//! math backend, and pictures are only compared within one build.

#![cfg(feature = "line")]

use std::collections::VecDeque;

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::*,
    data::{
        point::Point2D,
        ring_buffer::{OverflowMode, PointRingBuffer, RingBufferConfig},
        series::StaticDataSeries,
    },
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

type Series = StaticDataSeries<Point2D, 256>;

const W: u32 = 128;
const H: u32 = 96;
const VIEWPORT: Rectangle = Rectangle::new(Point::zero(), Size::new(W, H));
/// Colour of the data. No background, axis or grid default uses it.
const DATA: Rgb565 = Rgb565::CSS_MAGENTA;

/// In-memory frame buffer; pixels outside it are dropped, as by a display.
#[derive(PartialEq)]
struct Frame(Vec<Rgb565>);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            if VIEWPORT.contains(p) {
                self.0[(p.y as u32 * W + p.x as u32) as usize] = color;
            }
        }
        Ok(())
    }
}

fn config() -> ChartConfig<Rgb565> {
    ChartConfig {
        background_color: Some(Rgb565::WHITE),
        ..Default::default()
    }
}

fn draw<T>(chart: &T, series: &Series) -> Frame
where
    T: Chart<Rgb565, Data = Series, Config = ChartConfig<Rgb565>>,
{
    let mut frame = Frame(vec![Rgb565::BLACK; (W * H) as usize]);
    chart.draw(series, &config(), VIEWPORT, &mut frame).unwrap();
    frame
}

/// [`draw`], and require that the data shows.
fn render<T>(chart: &T, series: &Series, what: &str) -> Frame
where
    T: Chart<Rgb565, Data = Series, Config = ChartConfig<Rgb565>>,
{
    let frame = draw(chart, series);
    // Bars cycle through their own colours; everything else uses `DATA`.
    let shows = |c: &Rgb565| {
        if what.starts_with("bar") {
            [Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN, Rgb565::YELLOW].contains(c)
        } else {
            *c == DATA
        }
    };
    assert!(frame.0.iter().any(shows), "{what}: no data pixels drawn");
    frame
}

fn assert_same(actual: &Frame, expected: &Frame, what: &str) {
    let differing = actual
        .0
        .iter()
        .zip(&expected.0)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differing, 0, "{what}: {differing} pixels differ");
}

fn line_chart() -> LineChart<Rgb565> {
    LineChart::builder().line_color(DATA).build().unwrap()
}

type Drawn = (&'static str, Frame, Frame);

/// Both series drawn by every chart whose feature is on. Markers aside, the
/// line, the bars (placed by index) and the scatter (by its connections) all
/// depend on the order of the points.
fn draw_all(a: &Series, b: &Series, what: &str) -> Vec<Drawn> {
    fn pair<T>(name: &'static str, chart: &T, a: &Series, b: &Series, what: &str) -> Drawn
    where
        T: Chart<Rgb565, Data = Series, Config = ChartConfig<Rgb565>>,
    {
        let what = format!("{name}, {what}");
        (name, render(chart, a, &what), render(chart, b, &what))
    }

    #[allow(unused_mut)]
    let mut drawn = vec![pair("line", &line_chart(), a, b, what)];

    #[cfg(feature = "bar")]
    drawn.push(pair("bar", &BarChart::<Rgb565>::new(), a, b, what));

    #[cfg(feature = "scatter")]
    {
        let scatter = ScatterChart::builder()
            .point_color(DATA)
            .with_connections(ConnectionStyle {
                color: DATA,
                width: 1,
                pattern: LinePattern::Solid,
            })
            .build()
            .unwrap();
        drawn.push(pair("scatter", &scatter, a, b, what));
    }

    drawn
}

fn check_charts(actual: &Series, expected: &Series, what: &str) {
    assert_eq!(actual.data(), expected.data(), "{what}: series differ");
    for (name, a, b) in draw_all(actual, expected, what) {
        assert_same(&a, &b, &format!("{name}, {what}"));
    }
}

fn series_from(points: impl IntoIterator<Item = Point2D>) -> Series {
    let mut series = Series::new();
    for p in points {
        series.push(p).unwrap();
    }
    series
}

/// The `i`-th sample: x rises, y jumps about so that a wrong order shows.
fn sample(i: u32) -> Point2D {
    Point2D::new(i as f32, ((i * 7) % 11) as f32)
}

const CAP: usize = 8;

/// A ring buffer and the queue that models it, driven together.
struct Stream {
    ring: PointRingBuffer<CAP>,
    model: VecDeque<Point2D>,
    mode: OverflowMode,
    next: u32,
}

impl Stream {
    fn new(mode: OverflowMode) -> Self {
        let config = RingBufferConfig::new().with_overflow_mode(mode);
        Self {
            ring: PointRingBuffer::with_config(config),
            model: VecDeque::new(),
            mode,
            next: 0,
        }
    }

    fn sample(&mut self) -> Point2D {
        self.next += 1;
        sample(self.next)
    }

    /// Add to the model; false if a full buffer in `Reject` mode refuses it.
    fn model_push(&mut self, p: Point2D) -> bool {
        if self.model.len() == CAP {
            if self.mode == OverflowMode::Reject {
                return false;
            }
            self.model.pop_front();
        }
        self.model.push_back(p);
        true
    }

    fn push(&mut self, n: usize) {
        for _ in 0..n {
            let p = self.sample();
            let accepted = self.model_push(p);
            assert_eq!(self.ring.push_point(p).is_ok(), accepted);
        }
    }

    fn extend(&mut self, n: usize) {
        let points: Vec<Point2D> = (0..n).map(|_| self.sample()).collect();
        let accepted = points.iter().filter(|&&p| self.model_push(p)).count();
        assert_eq!(self.ring.extend(points).unwrap(), accepted);
    }

    fn pop(&mut self, n: usize) {
        for _ in 0..n {
            assert_eq!(self.ring.pop(), self.model.pop_front());
        }
    }

    fn clear(&mut self) {
        self.ring.clear();
        self.model.clear();
    }

    fn check(&self, moment: &str) {
        let what = format!("{:?}, {moment}", self.mode);
        check_charts(
            &series_from(self.ring.iter_chronological().copied()),
            &series_from(self.model.iter().copied()),
            &what,
        );
    }
}

const MODES: [OverflowMode; 3] = [
    OverflowMode::Overwrite,
    OverflowMode::Reject,
    OverflowMode::Callback,
];

#[test]
fn ring_buffer_charts_follow_time_order() {
    for mode in MODES {
        let mut s = Stream::new(mode);
        s.push(5);
        s.check("before full");
        s.push(CAP - 5);
        s.check("exactly full");
        s.push(1);
        s.check("one past full");
        // Not a multiple of the capacity, so storage and time order differ.
        s.push(5 * CAP + 2);
        s.check("after several wraps");
    }
}

#[test]
fn ring_buffer_charts_follow_time_order_through_mixed_operations() {
    for mode in MODES {
        let mut s = Stream::new(mode);
        s.push(2 * CAP + 3);
        s.check("wrapped");
        s.pop(3);
        s.check("popped after wrap");
        s.push(2);
        s.check("pushed into the gap");
        s.push(4);
        s.check("wrapped again after pop");
        s.extend(CAP + 3);
        s.check("extended");
        s.pop(CAP - 2);
        s.check("popped down to two");
        s.extend(4);
        s.check("extended when not full");
        s.clear();
        assert!(s.ring.is_empty() && s.model.is_empty());
        s.push(3);
        s.check("pushed after clear");
        s.extend(CAP);
        s.check("extended past full after clear");
        s.pop(1);
        s.push(3);
        s.check("popped then pushed past full");
    }
}

/// The picture test above can only tell orders apart if the charts do.
#[test]
fn storage_order_draws_a_different_picture() {
    let mut s = Stream::new(OverflowMode::Overwrite);
    s.push(CAP + 3);
    let time = series_from(s.model.iter().copied());
    let storage = series_from(s.ring.iter().copied());
    for (name, a, b) in draw_all(&time, &storage, "time and storage order") {
        assert!(a != b, "{name} does not show the order");
    }
}

#[cfg(feature = "animations")]
#[test]
fn sliding_window_charts_follow_time_order() {
    use embedded_charts::data::series::{DataSeries, SlidingWindowSeries};

    let mut window: SlidingWindowSeries<Point2D, CAP> = SlidingWindowSeries::new();
    let mut model = VecDeque::new();
    let mut next = 0;
    // (pushes, moment); `None` clears.
    let script = [
        (Some(5), "before full"),
        (Some(CAP - 5), "exactly full"),
        (Some(1), "one past full"),
        (Some(5 * CAP + 2), "after several wraps"),
        (None, "cleared"),
        (Some(3), "pushed after clear"),
        (Some(CAP + 1), "wrapped after clear"),
    ];
    for (step, moment) in script {
        let Some(n) = step else {
            window.clear();
            model.clear();
            assert_eq!(window.current_len(), 0);
            continue;
        };
        for _ in 0..n {
            next += 1;
            window.push(sample(next));
            if model.len() == CAP {
                model.pop_front();
            }
            model.push_back(sample(next));
        }
        let expected = series_from(model.iter().copied());
        check_charts(&series_from(window.iter_chronological()), &expected, moment);
        check_charts(&series_from(window.iter()), &expected, moment);
        check_charts(&series_from(DataSeries::iter(&window)), &expected, moment);
    }
}

/// `(min_x, max_x, min_y, max_y)`.
type Range = (f32, f32, f32, f32);

fn model_range(model: &VecDeque<Point2D>) -> Range {
    let start = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    model.iter().fold(start, |(x0, x1, y0, y1), p| {
        (x0.min(p.x), x1.max(p.x), y0.min(p.y), y1.max(p.y))
    })
}

fn x_axis((min, max, ..): Range) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(min, max, AxisOrientation::Horizontal, AxisPosition::Bottom)
}

fn y_axis((.., min, max): Range) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(min, max, AxisOrientation::Vertical, AxisPosition::Left)
}

fn ranged_line(range: Range) -> LineChart<Rgb565> {
    LineChart::builder()
        .line_color(DATA)
        .with_x_axis(x_axis(range))
        .with_y_axis(y_axis(range))
        .build()
        .unwrap()
}

/// Whether the two ranges give different pictures of `model`, so that the
/// comparisons in [`check_bounds`] would notice a wrong one.
fn ranges_differ(a: Range, b: Range, model: &VecDeque<Point2D>) -> bool {
    let series = series_from(model.iter().copied());
    draw(&ranged_line(a), &series) != draw(&ranged_line(b), &series)
}

/// Charts ranged by the buffer's `bounds()` equal those ranged by the model.
fn check_bounds<const N: usize>(
    ring: &PointRingBuffer<N>,
    model: &VecDeque<Point2D>,
    moment: &str,
) {
    let b = ring.bounds().expect("bounds of a non-empty buffer");
    let actual = (b.min_x, b.max_x, b.min_y, b.max_y);
    let expected = model_range(model);
    let series = series_from(ring.iter_chronological().copied());
    let model_series = series_from(model.iter().copied());

    let what = format!("line, {moment}, bounds {actual:?}, model {expected:?}");
    assert_same(
        &render(&ranged_line(actual), &series, &what),
        &render(&ranged_line(expected), &model_series, &what),
        &what,
    );

    #[cfg(feature = "scatter")]
    {
        let scatter = |range, series: &Series| {
            let chart = ScatterChart::builder()
                .point_color(DATA)
                .with_x_axis(x_axis(range))
                .with_y_axis(y_axis(range))
                .build()
                .unwrap();
            render(&chart, series, "scatter with axes")
        };
        assert_same(
            &scatter(actual, &series),
            &scatter(expected, &model_series),
            &format!("scatter, {moment}, bounds {actual:?}, model {expected:?}"),
        );
    }
}

fn push_both<const N: usize>(
    ring: &mut PointRingBuffer<N>,
    model: &mut VecDeque<Point2D>,
    p: Point2D,
) {
    ring.push_point(p).unwrap();
    if model.len() == N {
        model.pop_front();
    }
    model.push_back(p);
}

#[test]
fn bounds_ranged_charts_follow_a_growing_x() {
    let mut ring: PointRingBuffer<32> = PointRingBuffer::new();
    let mut model = VecDeque::new();
    for i in 0..5000 {
        push_both(&mut ring, &mut model, sample(i));
        if i > 0 && (i % 97 == 0 || (31..=33).contains(&i) || i == 4999) {
            check_bounds(&ring, &model, &format!("sample {i}"));
        }
    }

    // A range that kept the first x would be seen.
    let range = model_range(&model);
    let stale = (0.0, range.1, range.2, range.3);
    assert!(ranges_differ(stale, range, &model));
}

#[test]
fn bounds_ranged_charts_follow_an_extreme_leaving_the_window() {
    for extreme in [1000.0, -1000.0] {
        let mut ring: PointRingBuffer<CAP> = PointRingBuffer::new();
        let mut model = VecDeque::new();
        let cap = CAP as u32;
        let spike = cap + 3;
        let mut stale = None;
        // Evicted by overwriting.
        for i in 0..3 * cap {
            let mut p = sample(i);
            if i == spike {
                p.y = extreme;
            }
            push_both(&mut ring, &mut model, p);
            if i > 0 {
                check_bounds(&ring, &model, &format!("extreme {extreme}, sample {i}"));
            }
            if i == spike + cap - 1 {
                stale = Some(model_range(&model));
            }
        }

        // The range from while the extreme was stored would be seen.
        let range = model_range(&model);
        let stale = stale.unwrap();
        let stale = (range.0, range.1, stale.2, stale.3);
        assert!(ranges_differ(stale, range, &model));

        // Removed by pop, from a buffer that has wrapped.
        push_both(&mut ring, &mut model, Point2D::new(100.0, extreme));
        for i in 101..101 + cap - 1 {
            push_both(&mut ring, &mut model, sample(i));
        }
        check_bounds(&ring, &model, "extreme is the oldest");
        assert_eq!(ring.pop(), model.pop_front());
        check_bounds(&ring, &model, "extreme popped");
    }
}
