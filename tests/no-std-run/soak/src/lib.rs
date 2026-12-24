//! A long streaming and animation run over one long-lived set of objects.
//!
//! [`run`] feeds [`STEPS`] samples of a seeded integer generator to the
//! streaming types, redraws two line charts every [`DRAW_EVERY`] steps, drives
//! the animation types with a millisecond clock that wraps several times, and
//! prints one `CHECK` line every [`CHECK_EVERY`] steps. The host program and
//! the emulated image call the same function, so their lines must be equal.
//!
//! A fault that both sides share would not show in that comparison (a wrong
//! clock wrap, for example). So the run also compares the objects with a simple
//! model whose clock is a `u64`, and prints a `FAULT` line where they differ.
#![no_std]

use core::cell::Cell;

use embedded_charts::{
    animation::{
        ChartAnimator, EasingFunction, MultiStateAnimator, StreamingAnimator, TimeBasedProgress,
    },
    chart::{
        AnimatedChart, AnimatedLineChart, Chart, ChartBuilder, ChartConfig, LineChart, Margins,
    },
    data::{
        bounds::{calculate_bounds, DataBounds},
        point::Point2D,
        series::{SlidingWindowSeries, StaticDataSeries},
        streaming::{
            ChartInstanceConfig, ChartType, SourceConfig, StreamingChartManager, StreamingConfig,
            StreamingDataPipeline, UnifiedStreamingBuffer,
        },
    },
    time::{ManualTimeProvider, MonotonicTimeProvider, TimeProvider},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

// The build stops when a feature does not select the backend of its name.
#[cfg(feature = "floating-point")]
const _: fn() -> embedded_charts::math::FloatingPointBackend = embedded_charts::math::Math::backend;
#[cfg(feature = "integer-math")]
const _: fn() -> embedded_charts::math::IntegerBackend = embedded_charts::math::Math::backend;

/// Samples fed in one run.
pub const STEPS: u32 = 40_000;
/// Steps between two redraws.
pub const DRAW_EVERY: u32 = 50;
/// Steps between two `CHECK` lines.
pub const CHECK_EVERY: u32 = 1_000;

/// Points in each sliding window.
const WINDOW: usize = 64;
/// Capacity of `StreamingAnimator`.
const ANIMATOR_WINDOW: usize = 100;
/// The clock starts this long before the `u32` wrap, so that the first
/// crossing is made in ordinary sample steps, in the third interval.
const BEFORE_WRAP_MS: u64 = 125_000;
/// From the fifth checkpoint on, the device sleeps this long after each
/// checkpoint: about three days, so the run covers some 100 days of uptime.
const SLEEP_MS: u32 = 3 * 24 * 3600 * 1000 + 12_345;
const LOOP_MS: u32 = 3_700;
const ONCE_MS: u32 = 90_000;
/// Rate of the tick counter behind the `from_ticks` provider.
const TICK_HZ: u32 = 32_768;

const WIDTH: usize = 128;
const HEIGHT: usize = 96;
const TOP: Rectangle = Rectangle::new(Point::zero(), Size::new(128, 48));
const BOTTOM: Rectangle = Rectangle::new(Point::new(0, 48), Size::new(128, 48));

/// The series type that the line charts draw.
type Series = StaticDataSeries<Point2D, 256>;

/// Which line is printed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// The first line: the parameters of the run.
    Start,
    /// Checkpoint `n`, counted from 1.
    Check(u32),
    /// An object differs from the model.
    Fault,
    /// The last line.
    End,
}

/// What the host program and the image do differently.
pub trait Probe {
    /// Print one line.
    fn line(&mut self, line: Line, text: core::fmt::Arguments);
    /// See, and possibly change, the raw sample of `step`.
    fn sample(&mut self, _step: u32, raw: i32) -> i32 {
        raw
    }
}

/// An in-memory display. Pixels outside it are dropped.
struct Frame([u16; WIDTH * HEIGHT]);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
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
            if let (Ok(x), Ok(y)) = (usize::try_from(p.x), usize::try_from(p.y)) {
                if x < WIDTH && y < HEIGHT {
                    self.0[y * WIDTH + x] = color.into_storage();
                }
            }
        }
        Ok(())
    }
}

/// 32-bit FNV-1a.
#[derive(Clone, Copy)]
struct Fnv(u32);

impl Fnv {
    const NEW: Self = Self(0x811c_9dc5);

    fn byte(&mut self, b: u8) {
        self.0 = (self.0 ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    fn u32(&mut self, v: u32) {
        v.to_le_bytes().iter().for_each(|b| self.byte(*b));
    }
    fn u64(&mut self, v: u64) {
        v.to_le_bytes().iter().for_each(|b| self.byte(*b));
    }
    fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }
    fn points(&mut self, points: impl Iterator<Item = Point2D>) {
        for p in points {
            self.f32(p.x);
            self.f32(p.y);
        }
    }
    fn bounds(&mut self, b: Option<DataBounds<f32, f32>>) {
        if let Some(b) = b {
            [b.min_x, b.max_x, b.min_y, b.max_y]
                .iter()
                .for_each(|v| self.f32(*v));
        }
    }
}

/// xorshift32 with a fixed seed.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
}

/// Every large object of the run; made once and never rebuilt.
pub struct Storage {
    buffer: UnifiedStreamingBuffer<WINDOW>,
    window: SlidingWindowSeries<Point2D, WINDOW>,
    pipeline: StreamingDataPipeline<Point2D, WINDOW>,
    manager: StreamingChartManager<2>,
    streamer: StreamingAnimator<Point2D>,
    morph: ChartAnimator<Series>,
    keys: MultiStateAnimator<f32, 4>,
    chart: LineChart<Rgb565>,
    animated: AnimatedLineChart<Rgb565>,
    config: ChartConfig<Rgb565>,
    scratch: Series,
    frame: Frame,
    /// The model: the last samples, in a plain array indexed by step.
    recent: [Point2D; ANIMATOR_WINDOW],
}

impl Storage {
    /// Build every object in its starting state.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let line = || {
            LineChart::builder()
                .line_color(Rgb565::YELLOW)
                .margins(Margins::all(2))
        };
        let Ok(chart) = line().build() else {
            panic!("line chart")
        };
        let mut animated = AnimatedLineChart::new();
        if let Ok(base) = line().line_width(2).fill_area(Rgb565::BLUE).build() {
            *animated.base_chart_mut() = base;
        }
        Self {
            // An age limit makes every push take the pruning path as well.
            buffer: UnifiedStreamingBuffer::with_config(
                StreamingConfig::new().with_max_data_age(5_000),
            ),
            window: SlidingWindowSeries::new(),
            pipeline: StreamingDataPipeline::new(20),
            manager: StreamingChartManager::new(),
            streamer: StreamingAnimator::new(),
            morph: ChartAnimator::new(Series::new(), Series::new(), EasingFunction::EaseInOut),
            keys: MultiStateAnimator::new(),
            chart,
            animated,
            config: ChartConfig {
                background_color: Some(Rgb565::BLACK),
                margins: Margins::all(2),
                ..Default::default()
            },
            scratch: Series::new(),
            frame: Frame([0; WIDTH * HEIGHT]),
            recent: [Point2D::new(0.0, 0.0); ANIMATOR_WINDOW],
        }
    }

    /// The model's last `n` samples, oldest first; `fed` have been fed.
    fn expected(&self, fed: u32, n: usize) -> impl Iterator<Item = Point2D> + '_ {
        let fed = fed as usize;
        (fed - n.min(fed)..fed).map(|i| self.recent[i % ANIMATOR_WINDOW])
    }
}

/// Counts and prints the differences from the model.
struct Faults<'a, P: Probe> {
    probe: &'a mut P,
    step: u32,
    count: u32,
}

impl<P: Probe> Faults<'_, P> {
    fn check(&mut self, ok: bool, what: &str) {
        if !ok {
            self.count += 1;
            // Enough to see what broke without filling the output.
            if self.count <= 20 {
                let step = self.step;
                self.probe
                    .line(Line::Fault, format_args!("FAULT step={step} {what}"));
            }
        }
    }
}

/// Replace the keyframes, as an application does when a new animation starts.
fn new_keys(keys: &mut MultiStateAnimator<f32, 4>, seed: u32) -> bool {
    keys.clear();
    let value = |shift: u32| ((seed >> shift) & 0xff) as f32 / 4.0;
    // Not in order, so that the animator has to sort them.
    keys.add_keyframe(100, value(0), EasingFunction::EaseIn)
        .and(keys.add_keyframe(0, value(8), EasingFunction::Linear))
        .and(keys.add_keyframe(70, value(16), EasingFunction::EaseInOut))
        .and(keys.add_keyframe(30, value(24), EasingFunction::EaseOut))
        .is_ok()
}

/// Do the whole run on `s` and print its lines through `probe`.
pub fn run<P: Probe>(s: &mut Storage, probe: &mut P) {
    let checkpoints = STEPS / CHECK_EVERY;
    probe.line(
        Line::Start,
        format_args!("SOAK samples={STEPS} every={CHECK_EVERY} checkpoints={checkpoints}"),
    );
    let mut faults = Faults {
        probe,
        step: 0,
        count: 0,
    };

    // The true time. The library sees it as a wrapping u32 of milliseconds.
    let start_ms = (1u64 << 32) - BEFORE_WRAP_MS;
    let mut now_ms = start_ms;
    let mut manual = ManualTimeProvider::with_start_time(start_ms * 1000);
    let ticks = Cell::new(start_ms * u64::from(TICK_HZ) / 1000);
    let mut ticker = MonotonicTimeProvider::<fn() -> u64>::from_ticks(|| ticks.get(), TICK_HZ);
    let mut ticker_ms = ticker.current_time_ms();
    let mut looping = TimeBasedProgress::new_looping(LOOP_MS);
    let mut once = TimeBasedProgress::new(ONCE_MS);
    let mut once_start = now_ms;
    let mut animations = 0u32;
    looping.progress_from_time(&manual);
    once.progress_from_time(&manual);

    let source = s.pipeline.add_source_with(7, SourceConfig::new());
    faults.check(source == Ok(0), "add_source_with");
    let chart = s
        .manager
        .add_chart(ChartType::Line, 0, ChartInstanceConfig::new());
    faults.check(chart == Ok(0), "add_chart");

    let mut rng = Rng(0x5eed_1234);
    faults.check(new_keys(&mut s.keys, rng.next()), "add_keyframe");
    let mut level = 0i32;
    let mut last_loop = 0;
    let mut cycles = 0u32;
    let mut state = Fnv::NEW;
    let mut frames = Fnv::NEW;

    for step in 1..=STEPS {
        faults.step = step;

        // Time: 20 to 83 ms per sample, and a long sleep after a checkpoint.
        let mut delta = 20 + (rng.next() >> 26);
        if step % CHECK_EVERY == 1 && step > 5 * CHECK_EVERY {
            delta += SLEEP_MS;
        }
        now_ms += u64::from(delta);
        manual.advance_ms(delta);
        ticks.set(now_ms * u64::from(TICK_HZ) / 1000);
        let clock = manual.current_time_ms();
        faults.check(clock == now_ms as u32, "current_time_ms");
        let elapsed = manual.elapsed_ms();
        faults.check(elapsed == delta, "ManualTimeProvider::elapsed_ms");
        faults.check(
            manual.elapsed_us() == u64::from(delta) * 1000,
            "ManualTimeProvider::elapsed_us",
        );
        let ticker_now = ticker.current_time_ms();
        faults.check(
            ticker.elapsed_ms() == ticker_now.wrapping_sub(ticker_ms),
            "MonotonicTimeProvider::elapsed_ms",
        );
        // The tick counter rounds down, so it may be one millisecond behind.
        faults.check(
            clock.wrapping_sub(ticker_now) <= 1,
            "MonotonicTimeProvider::current_time_ms",
        );
        ticker_ms = ticker_now;

        // Data: a bounded random walk in eighths, exact in f32.
        let raw = faults.probe.sample(step, (rng.next() >> 27) as i32);
        level = (level + raw - 15 - level / 64).clamp(-4000, 4000);
        let point = Point2D::new(step as f32, level as f32 / 8.0);
        s.recent[(step - 1) as usize % ANIMATOR_WINDOW] = point;
        faults.check(
            s.buffer.push_with_timestamp(point, clock).is_ok(),
            "push_with_timestamp",
        );
        s.window.push(point);
        s.streamer.push_data(point);
        let fed = s.pipeline.source_mut(0).map(|src| src.update(point));
        faults.check(fed == Some(Ok(())), "StreamingDataSource::update");
        faults.check(s.pipeline.update(elapsed).is_ok(), "pipeline update");
        faults.check(s.manager.update(elapsed).is_ok(), "manager update");
        faults.check(
            s.streamer.update_with_delta(elapsed).is_ok(),
            "update_with_delta",
        );

        // Animation progress against the 64-bit clock.
        let phase = looping.progress_from_time(&manual);
        let since_start = now_ms - start_ms;
        let in_cycle = (since_start % u64::from(LOOP_MS)) as u32;
        faults.check(
            phase == looping.progress_from_elapsed(in_cycle),
            "looping progress_from_time",
        );
        let once_elapsed = (now_ms - once_start).min(u64::from(ONCE_MS)) as u32;
        let shot = once.progress_from_time(&manual);
        faults.check(
            shot == once.progress_from_elapsed(once_elapsed),
            "one-shot progress_from_time",
        );
        faults.check(
            once.is_complete(&manual) == (once_elapsed == ONCE_MS),
            "is_complete",
        );
        // A finished animation rests for about a month before the next one
        // starts, longer than half the range of the u32 clock.
        if shot == 100 && step % (12 * CHECK_EVERY) == CHECK_EVERY / 2 {
            once.reset();
            once.progress_from_time(&manual);
            once_start = now_ms;
            animations += 1;
        }
        s.streamer.set_interpolation_progress(phase);
        state.u32(clock);
        state.u32(elapsed);
        state.f32(point.y);
        state.bounds(s.buffer.bounds());
        state.u32(u32::from(phase) << 8 | u32::from(shot));
        if let Some(value) = s.keys.value_at(phase) {
            state.f32(value);
        } else {
            faults.check(false, "MultiStateAnimator::value_at");
        }

        // A new cycle: morph from the old target to the current window.
        if phase < last_loop {
            cycles += 1;
            let mut target = Series::new();
            let copied = s.window.iter().all(|p| target.push(p).is_ok());
            faults.check(copied, "copy of the window");
            let from = s.morph.to_state();
            s.morph.set_states(from, target);
            faults.check(new_keys(&mut s.keys, rng.next()), "add_keyframe");
        }
        last_loop = phase;

        if step % DRAW_EVERY == 0 {
            draw(s, phase, step, &mut faults);
            s.frame.0.iter().for_each(|p| {
                frames.u32(u32::from(*p));
            });
        }

        if step % CHECK_EVERY == 0 {
            compare_with_model(s, step, &mut faults);
            hash_objects(s, &mut state);
            let mut frame = Fnv::NEW;
            s.frame.0.iter().for_each(|p| frame.u32(u32::from(*p)));
            let lit = s.frame.0.iter().filter(|p| **p != 0).count();
            let (n, wraps) = (step / CHECK_EVERY, now_ms >> 32);
            let (frame, frames, state, count) = (frame.0, frames.0, state.0, faults.count);
            faults.probe.line(
                Line::Check(n),
                format_args!(
                    "CHECK n={n} step={step} ms={clock} wraps={wraps} cycles={cycles} \
                     frame={frame:08x} lit={lit} frames={frames:08x} state={state:08x} \
                     faults={count}"
                ),
            );
        }
    }

    let (wraps, days, count) = (now_ms >> 32, (now_ms - start_ms) / 86_400_000, faults.count);
    faults.probe.line(
        Line::End,
        format_args!(
            "END samples={STEPS} checkpoints={checkpoints} wraps={wraps} days={days} \
             cycles={cycles} animations={animations} faults={count}"
        ),
    );
}

/// The streamed window in the upper half, the morphing series in the lower.
fn draw<P: Probe>(s: &mut Storage, phase: u8, step: u32, faults: &mut Faults<P>) {
    s.frame.0.fill(0);
    s.scratch.clear();
    for p in s.buffer.data() {
        faults.check(s.scratch.push(p).is_ok(), "StaticDataSeries::push");
    }
    let drawn = s.chart.draw(&s.scratch, &s.config, TOP, &mut s.frame);
    faults.check(drawn.is_ok(), "LineChart::draw");

    let morphed = s.morph.value_into(phase, &mut s.scratch);
    faults.check(morphed, "ChartAnimator::value_into");
    // Before the second cycle the starting state has no points to draw.
    if !s.scratch.as_slice().is_empty() {
        let drawn = s
            .animated
            .draw_animated(&s.scratch, &s.config, BOTTOM, &mut s.frame, phase);
        faults.check(drawn.is_ok(), "AnimatedLineChart::draw_animated");
    } else {
        faults.check(step < 1_000, "ChartAnimator stays empty");
    }
}

/// The long-lived objects must hold exactly the newest samples.
fn compare_with_model<P: Probe>(s: &Storage, step: u32, faults: &mut Faults<P>) {
    let same = |points: &mut dyn Iterator<Item = Point2D>, n| points.eq(s.expected(step, n));
    faults.check(same(&mut s.buffer.data(), WINDOW), "buffer data");
    faults.check(same(&mut s.window.iter(), WINDOW), "sliding window data");
    faults.check(
        same(&mut s.streamer.current_data(), ANIMATOR_WINDOW),
        "StreamingAnimator data",
    );
    let bounds = calculate_bounds(s.expected(step, WINDOW)).ok();
    faults.check(s.buffer.bounds() == bounds, "buffer bounds");
    faults.check(
        s.buffer.metrics().total_points == u64::from(step),
        "buffer total_points",
    );
    faults.check(
        s.manager.metrics().total_updates == u64::from(step),
        "manager total_updates",
    );
    faults.check(
        s.pipeline.source_count() == 1 && s.manager.active_chart_count() == 1,
        "source and chart count",
    );
}

/// Add everything readable from the objects to `h`.
fn hash_objects(s: &mut Storage, h: &mut Fnv) {
    h.points(s.buffer.data());
    h.points(s.window.iter());
    h.points(s.streamer.current_data());
    h.points(s.scratch.as_slice().iter().copied());
    h.bounds(s.buffer.bounds());
    h.u64(s.buffer.metrics().total_points);
    h.u32(s.buffer.metrics().avg_latency_us);
    h.u32(s.buffer.metrics().peak_memory_usage as u32);
    h.u32(s.pipeline.metrics().avg_pipeline_latency_us);
    h.u64(s.manager.metrics().total_updates);
    h.u32(s.manager.metrics().avg_update_latency_us);
    h.u32(s.manager.sync_state().last_sync_time());
    if let Some(source) = s.pipeline.source_mut(0) {
        h.points(source.data());
        h.u64(source.metrics().total_points);
        h.u32(source.metrics().avg_latency_us);
    }
}
