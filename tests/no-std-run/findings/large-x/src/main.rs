//! Where does a long-running stream stop being drawn correctly?
//!
//! `large-x chart` draws a line chart of a sliding window while the sample
//! number grows. `large-x wrap` runs the streaming buffer and source across the
//! wrap of their internal microsecond counter. Only the public API is used.

use core::convert::Infallible;
use embedded_charts::data::bounds::calculate_bounds;
use embedded_charts::data::streaming::{StreamingDataSource, UnifiedStreamingBuffer};
use embedded_charts::math::{Math, Number};
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const WIDTH: usize = 128;
const HEIGHT: usize = 64;
/// Samples in the sliding window.
const N: usize = 64;
/// The y shape repeats after this many samples.
const PERIOD: u64 = 16;
/// Stored x values are tick numbers modulo this; every integer below it is an
/// exact `f32`.
const MODULUS: u64 = 1 << 24;

#[derive(Clone, PartialEq)]
struct Frame(Box<[bool; WIDTH * HEIGHT]>);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, p: I) -> Result<(), Infallible> {
        for Pixel(at, color) in p {
            let (x, y) = (at.x as usize, at.y as usize);
            if x < WIDTH && y < HEIGHT {
                self.0[y * WIDTH + x] = color != Rgb565::BLACK;
            }
        }
        Ok(())
    }
}

impl Frame {
    fn new() -> Self {
        Self(Box::new([false; WIDTH * HEIGHT]))
    }

    /// Columns that have at least one lit pixel: first, last and how many.
    fn columns(&self) -> (usize, usize, usize) {
        let lit: Vec<usize> = (0..WIDTH)
            .filter(|&x| (0..HEIGHT).any(|y| self.0[y * WIDTH + x]))
            .collect();
        match (lit.first(), lit.last()) {
            (Some(&a), Some(&b)) => (a, b, lit.len()),
            _ => (0, 0, 0),
        }
    }

    fn differing(&self, other: &Self) -> usize {
        self.0
            .iter()
            .zip(other.0.iter())
            .filter(|(a, b)| a != b)
            .count()
    }

    fn shape(&self) -> String {
        let (first, last, count) = self.columns();
        format!("columns={count} from={first} to={last}")
    }

    /// Half-size picture: one character for 2x2 pixels.
    fn print(&self) {
        for y in (8..56).step_by(2) {
            let row: String = (0..WIDTH)
                .step_by(2)
                .map(|x| {
                    let on = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .any(|&(dx, dy)| self.0[(y + dy) * WIDTH + x + dx]);
                    if on {
                        '#'
                    } else {
                        '.'
                    }
                })
                .collect();
            println!("  |{row}|");
        }
    }
}

/// The y value of sample number `k`: a triangle wave.
fn y_of(k: u64) -> f32 {
    let p = (k % PERIOD) as i32;
    (if p <= 8 { p } else { 16 - p }) as f32
}

struct Painter {
    chart: LineChart<Rgb565>,
    config: ChartConfig<Rgb565>,
    series: StaticDataSeries<Point2D, 256>,
    frame: Frame,
}

impl Painter {
    fn new() -> Self {
        Self {
            chart: LineChart::new(),
            config: ChartConfig::default(),
            series: StaticDataSeries::new(),
            frame: Frame::new(),
        }
    }

    fn draw(&mut self, points: impl Iterator<Item = Point2D>) -> &Frame {
        self.series.clear();
        for p in points {
            self.series.push(p).unwrap();
        }
        self.frame.0.fill(false);
        let viewport = Rectangle::new(Point::zero(), self.frame.size());
        self.chart
            .draw(&self.series, &self.config, viewport, &mut self.frame)
            .unwrap();
        &self.frame
    }
}

/// The correct pictures, one per phase of the y shape, drawn with small x
/// values. `tick(k)` is the x position of sample `k`; its spacing must repeat
/// with `PERIOD`.
fn references(painter: &mut Painter, tick: impl Fn(u64) -> u64) -> Vec<Frame> {
    (0..PERIOD)
        .map(|phase| {
            // `end % PERIOD == phase`, and the window starts at 0 or later.
            let end = 4 * PERIOD + phase;
            let first = end + 1 - N as u64;
            let base = tick(first);
            painter
                .draw((first..=end).map(|k| Point2D::new((tick(k) - base) as f32, y_of(k))))
                .clone()
        })
        .collect()
}

/// The window whose newest sample is `end`, filled through the streaming
/// buffer. `x(k)` is what the device stores as x.
fn window(end: u64, x: impl Fn(u64) -> f32) -> UnifiedStreamingBuffer<N> {
    let mut buffer = UnifiedStreamingBuffer::<N>::new();
    for k in end + 1 - N as u64..=end {
        buffer.push(Point2D::new(x(k), y_of(k))).unwrap();
    }
    buffer
}

/// The way around the limits: x relative to the oldest sample of the window.
fn relative(buffer: &UnifiedStreamingBuffer<N>) -> impl Iterator<Item = Point2D> + '_ {
    let first = buffer.data().next().map_or(0.0, |p| p.x);
    buffer.data().map(move |p| {
        let mut x = p.x - first;
        if x < 0.0 {
            x += MODULUS as f32; // the stored tick wrapped inside the window
        }
        Point2D::new(x, p.y)
    })
}

/// Window ends on both sides of every limit, and far beyond.
fn probe_ends() -> Vec<u64> {
    let centres: [u64; 9] = [
        200,
        32_768,
        2_147_484,
        1 << 24,
        1 << 25,
        1 << 31,
        1 << 32,
        1 << 40,
        u64::MAX - 1000,
    ];
    centres.iter().flat_map(|&c| c - 100..=c + 100).collect()
}

fn chart() {
    println!(
        "BACKEND number={} provider={}",
        core::any::type_name::<Number>(),
        core::any::type_name_of_val(&Math::backend())
    );
    let mut painter = Painter::new();
    let refs = references(&mut painter, |k| k);
    let reference = |end: u64| &refs[(end % PERIOD) as usize];

    // 1. Absolute x = sample number: every window in order, up to the first
    //    wrong one.
    let mut buffer = UnifiedStreamingBuffer::<N>::new();
    let mut first_wrong = None;
    for k in 0..=(1u64 << 26) {
        buffer.push(Point2D::new(k as f32, y_of(k))).unwrap();
        if k + 1 < N as u64 {
            continue;
        }
        if painter.draw(buffer.data()) != reference(k) {
            first_wrong = Some(k);
            break;
        }
    }
    let wrong = first_wrong.expect("no wrong picture up to 2^26");
    println!(
        "ABSOLUTE last_correct={} first_wrong={wrong} windows_checked={}",
        wrong - 1,
        wrong - N as u64 + 2
    );
    let frame = painter.draw(window(wrong, |k| k as f32).data());
    println!(
        "FIRST_WRONG end={wrong} differing_pixels={} of_lit={}",
        frame.differing(reference(wrong)),
        reference(wrong).0.iter().filter(|&&p| p).count()
    );
    println!("PICTURE correct end={}", wrong - 1);
    painter.draw(window(wrong - 1, |k| k as f32).data()).print();

    // How it looks further on. `correct` counts the right pictures among 1000
    // consecutive windows starting there.
    let mut stages = vec![wrong, wrong + 31, wrong + 63, wrong + 1000];
    stages.extend([1 << 22, 1 << 24, 1 << 25, 1 << 28, 1 << 30, 1 << 32].map(|e: u64| e + 1000));
    // Around the point where `integer-math` saturates.
    stages.extend([1_000_000, 2_000_000, 2_147_483, 2_147_515, 2_147_547]);
    stages.retain(|&e| e >= wrong);
    stages.sort_unstable();
    stages.dedup();
    for &end in &stages {
        let (mut correct, mut worst) = (0, 0);
        for e in end..end + 1000 {
            let wrong_pixels = painter
                .draw(window(e, |k| k as f32).data())
                .differing(reference(e));
            correct += usize::from(wrong_pixels == 0);
            worst = worst.max(wrong_pixels);
        }
        let frame = painter.draw(window(end, |k| k as f32).data());
        println!(
            "STAGE end={end} {} differing_pixels={} correct={correct}/1000 worst_differing={worst}",
            frame.shape(),
            frame.differing(reference(end))
        );
        if [wrong + 31, 2_147_515, (1 << 24) + 1000, (1 << 28) + 1000].contains(&end) {
            frame.print();
        }
    }

    // 2. A device that counts x in an f32 (`x += 1.0`).
    let mut x = (MODULUS - 100) as f32;
    let mut buffer = UnifiedStreamingBuffer::<N>::new();
    for k in MODULUS - 100..MODULUS + 200 {
        buffer.push(Point2D::new(x, y_of(k))).unwrap();
        x += 1.0;
    }
    println!(
        "ACCUMULATOR x_after_300_increments={x} {}",
        painter.draw(buffer.data()).shape()
    );
    painter.frame.print();

    // 3. `x - oldest x` on a stored absolute sample number.
    let plain = |end: u64, painter: &mut Painter| {
        let buffer = window(end, |k| k as f32);
        let first = buffer.data().next().unwrap().x;
        painter.draw(buffer.data().map(|p| Point2D::new(p.x - first, p.y))) == reference(end)
    };
    let plain_wrong = (MODULUS - 2000..MODULUS + 2000)
        .find(|&e| !plain(e, &mut painter))
        .expect("plain subtraction never wrong near 2^24");
    for end in [32_769, 2_147_485] {
        assert!(plain(end, &mut painter), "plain subtraction wrong at {end}");
    }
    println!("PLAIN_SUBTRACTION first_wrong={plain_wrong}");

    // 4. The way around: store the sample number modulo 2^24, subtract the
    //    oldest when drawing.
    let store = |k: u64| (k % MODULUS) as f32;
    let ends = probe_ends();
    let mut same = 0;
    for &end in &ends {
        let buffer = window(end, store);
        assert!(
            painter.draw(relative(&buffer)) == reference(end),
            "RELATIVE differs at end={end}"
        );
        same += 1;
    }
    // One stream, sample by sample, across the point where the stored x wraps.
    let mut buffer = UnifiedStreamingBuffer::<N>::new();
    for k in MODULUS - 1000..MODULUS + 1000 {
        buffer.push(Point2D::new(store(k), y_of(k))).unwrap();
        if buffer.len() == N {
            assert!(
                painter.draw(relative(&buffer)) == reference(k),
                "RELATIVE differs in the stream at {k}"
            );
            same += 1;
        }
    }
    println!(
        "RELATIVE windows={same} all_same=true largest_end={}",
        ends.iter().max().unwrap()
    );
    println!("PICTURE relative end={}", u64::MAX - 900);
    let buffer = window(u64::MAX - 900, store);
    painter.draw(relative(&buffer)).print();

    // The same with uneven sample times (spacing 1, 3, 1, 3, ...), in ticks.
    let tick = |k: u64| 2 * k + (k & 1);
    let uneven = references(&mut painter, tick);
    for &end in ends.iter().filter(|&&e| e < u64::MAX / 4) {
        let buffer = window(end, |k| (tick(k) % MODULUS) as f32);
        assert!(
            painter.draw(relative(&buffer)) == &uneven[(end % PERIOD) as usize],
            "RELATIVE uneven differs at end={end}"
        );
    }
    println!("RELATIVE_UNEVEN all_same=true");

    // 5. What is left of the limit: the ticks inside one window. Every sample
    //    is `step` ticks after the one before.
    let good = |step: u64, painter: &mut Painter| {
        (1000..1000 + PERIOD).all(|end| {
            let buffer = window(end, |k| (k * step % MODULUS) as f32);
            painter.draw(relative(&buffer)) == reference(end)
        })
    };
    for step in [1, 100, 520, 521, 1000, 34_087, 34_100, 100_000, 266_305] {
        let ok = good(step, &mut painter);
        let shape = painter.frame.shape();
        println!(
            "SPAN step={step} span={} same={ok} {shape}",
            step * (N as u64 - 1)
        );
    }
}

/// The value of the library's private microsecond counter before sample number
/// `pushed` is stored, computed as src/data/streaming.rs does.
fn counter_us(pushed: u64) -> u32 {
    (pushed as u32).wrapping_mul(1000)
}

fn wrap() {
    /// First push count whose counter value no longer fits in `u32`.
    const WRAP: u64 = (1u64 << 32) / 1000 + 1;
    const PUSHES: u64 = WRAP + 100_000;

    let mut painter = Painter::new();
    let refs = references(&mut painter, |k| k);
    let store = |k: u64| (k % MODULUS) as f32;
    let mut buffer = UnifiedStreamingBuffer::<N>::new();
    let mut source = StreamingDataSource::<N>::new(1);
    let mut stamped = UnifiedStreamingBuffer::<N>::new();
    let mut checked = 0;
    let mut latency = (u32::MAX, 0);
    for k in 0..PUSHES {
        let point = Point2D::new(store(k), y_of(k));
        buffer.push(point).unwrap();
        source.update(point).unwrap();
        stamped.push_with_timestamp(point, k as u32).unwrap();
        for m in [buffer.metrics(), source.metrics(), stamped.metrics()] {
            assert_eq!(m.total_points, k + 1);
            assert_eq!(m.dropped_points, 0);
            latency = (
                latency.0.min(m.avg_latency_us),
                latency.1.max(m.avg_latency_us),
            );
        }
        if k + 1 < N as u64 || (k + 1).abs_diff(WRAP) > 2000 && k % 100_000 != 0 {
            continue;
        }
        // The window, the bounds and the picture, against a plain model.
        let model = || (k + 1 - N as u64..=k).map(|i| Point2D::new(store(i), y_of(i)));
        assert!(buffer.data().eq(model()), "buffer window at {k}");
        assert!(source.data().eq(model()), "source window at {k}");
        assert!(stamped.data().eq(model()), "stamped window at {k}");
        let bounds = calculate_bounds(model()).unwrap();
        assert_eq!(buffer.bounds(), Some(bounds), "bounds at {k}");
        assert_eq!(stamped.bounds(), Some(bounds), "stamped bounds at {k}");
        assert!(
            painter.draw(relative(&buffer)) == &refs[(k % PERIOD) as usize],
            "picture at {k}"
        );
        checked += 1;
        if (k + 1).abs_diff(WRAP) <= 2 {
            println!(
                "AT push={} counter_us={} total_points={} len={} avg_latency_us={}/{} x={}..{} {}",
                k + 1,
                counter_us(k),
                buffer.metrics().total_points,
                buffer.len(),
                buffer.metrics().avg_latency_us,
                source.metrics().avg_latency_us,
                bounds.min_x,
                bounds.max_x,
                painter.frame.shape()
            );
        }
    }
    println!(
        "WRAP pushes={PUSHES} wrap_at_push={WRAP} states_checked={checked} avg_latency_us_min={} max={} result_changed=false",
        latency.0, latency.1
    );
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("chart") => chart(),
        Some("wrap") => wrap(),
        _ => panic!("usage: large-x chart|wrap"),
    }
}
