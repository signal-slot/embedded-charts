//! Data path scenarios: buffers, aggregation, streaming, axis scales, fills and
//! builders.
//!
//! A data scenario fails only for a result that cannot be right whatever maths
//! backend computed it: a wrong length, a value outside its bounds or a wrong
//! order. The exact values are compared with the host through the checksum.

use crate::{DataSum, FrameBuffer, Scenario};
use core::fmt::Write as _;
use core::hint::black_box;
use embedded_charts::axes::scale::{
    AxisScale, AxisScaleType, CustomScale, LogarithmicScale, ScaleConfig, ScaleTransform,
};
use embedded_charts::data::aggregation::{
    AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig,
};
use embedded_charts::data::ring_buffer::{OverflowMode, PointRingBuffer, RingBufferConfig};
use embedded_charts::data::streaming::{
    ChartInstanceConfig, ChartType, PipelineConfig, SourceConfig, SourceState,
    StreamingChartManager, StreamingConfig, StreamingDataPipeline, StreamingDataSource,
    UnifiedStreamingBuffer,
};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::error::{ChartError, DataError, LayoutError, RenderError};
use embedded_charts::fluent::{Chart as Fluent, ChartPreset};
use embedded_charts::prelude::Chart as _;
use embedded_charts::render::ChartRenderer;
use embedded_charts::style::{
    FillStyle, GradientDirection, LinearGradient, PatternFill, PatternType, RadialGradient,
};
use embedded_graphics::{
    geometry::{Dimensions, Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

/// The scenarios of this family.
pub static SCENARIOS: &[Scenario] = &[
    Scenario::data("ring_push", ring_push),
    Scenario::data("ring_reject", ring_reject),
    Scenario::data("ring_pop", ring_pop),
    Scenario::data("ring_moving_average", ring_moving_average),
    Scenario::data("ring_rate_of_change", ring_rate_of_change),
    Scenario::data("ring_downsample", ring_downsample),
    Scenario::data("agg_mean", agg_mean),
    Scenario::data("agg_mean_no_endpoints", agg_mean_no_endpoints),
    Scenario::data("agg_median", agg_median),
    Scenario::data("agg_minmax", agg_minmax),
    Scenario::data("agg_first", agg_first),
    Scenario::data("agg_last", agg_last),
    Scenario::data("agg_max", agg_max),
    Scenario::data("agg_min", agg_min),
    Scenario::data("downsample_lttb", downsample_lttb),
    Scenario::data("downsample_uniform", downsample_uniform),
    Scenario::data("downsample_uniform_step", downsample_uniform_step),
    Scenario::data("stream_buffer", stream_buffer),
    Scenario::data("stream_source", stream_source),
    Scenario::data("stream_pipeline", stream_pipeline),
    Scenario::data("stream_manager", stream_manager),
    Scenario::data("scale_log10", scale_log10),
    Scenario::data("scale_ln", scale_ln),
    Scenario::data("scale_log2", scale_log2),
    Scenario::data("scale_custom", scale_custom),
    Scenario::data("error_text", error_text),
    Scenario::draw("fill_linear", fill_linear),
    Scenario::draw("fill_linear_blend", fill_linear_blend),
    Scenario::draw("fill_radial", fill_radial),
    Scenario::draw("fill_radial_blend", fill_radial_blend),
    Scenario::draw("fill_pattern", fill_pattern),
    Scenario::draw("fluent_line", fluent_line),
    Scenario::draw("fluent_bar", fluent_bar),
];

/// Capacity of the ring and streaming buffers.
const CAP: usize = 32;
/// Points pushed into them, so that they wrap.
const PUSHES: u32 = 48;
/// Input length of aggregation and downsampling.
const INPUT: usize = 64;
/// Output length asked of them.
const TARGET: usize = 16;

/// Point `i` of a wavy ramp. Every value is exact in `f32`.
fn wave(i: u32) -> Point2D {
    let x = i as f32;
    Point2D::new(x, ((i * 7) % 23) as f32 + x * 0.25)
}

fn point(sum: &mut DataSum, p: Point2D) {
    sum.f32(p.x);
    sum.f32(p.y);
}

/// Adds the points and returns how many there were, or `None` if their x
/// values do not increase.
fn ascending(sum: &mut DataSum, points: impl Iterator<Item = Point2D>) -> Option<usize> {
    let mut last = f32::NEG_INFINITY;
    let mut n = 0;
    let mut ordered = true;
    for p in points {
        point(sum, p);
        ordered &= p.x > last;
        last = p.x;
        n += 1;
    }
    ordered.then_some(n)
}

// --- Ring buffer ------------------------------------------------------------

/// A wrapped buffer: it holds points 16..48.
fn wrapped() -> Option<PointRingBuffer<CAP>> {
    let mut ring = PointRingBuffer::<CAP>::new();
    for i in 0..black_box(PUSHES) {
        ring.push_point(black_box(wave(i))).ok()?;
    }
    Some(ring)
}

#[inline(never)]
fn ring_push(sum: &mut DataSum) -> bool {
    let Some(ring) = wrapped() else {
        return false;
    };
    let order = ascending(sum, ring.iter_chronological().copied());
    let Some(bounds) = ring.bounds() else {
        return false;
    };
    for v in [bounds.min_x, bounds.max_x, bounds.min_y, bounds.max_y] {
        sum.f32(v);
    }
    let stats = ring.stats();
    sum.u32(stats.total_writes as u32);
    sum.u32(stats.overflow_count as u32);
    sum.usize(stats.peak_usage);
    order == Some(CAP)
        && ring.len() == CAP
        && bounds.min_x == 16.0
        && bounds.max_x == 47.0
        && bounds.min_y <= bounds.max_y
}

#[inline(never)]
fn ring_reject(sum: &mut DataSum) -> bool {
    let config = RingBufferConfig::new().with_overflow_mode(OverflowMode::Reject);
    let mut ring = PointRingBuffer::<CAP>::with_config(black_box(config));
    let mut accepted = 0u32;
    for i in 0..black_box(PUSHES) {
        accepted += u32::from(ring.push(black_box(wave(i))).is_ok());
    }
    sum.u32(accepted);
    let order = ascending(sum, ring.iter_chronological().copied());
    accepted == CAP as u32 && order == Some(CAP) && ring.peek().is_some_and(|p| p.x == 0.0)
}

#[inline(never)]
fn ring_pop(sum: &mut DataSum) -> bool {
    let Some(mut ring) = wrapped() else {
        return false;
    };
    let mut expected_x = 16.0;
    let mut ok = true;
    while let Some(p) = ring.pop() {
        point(sum, p);
        ok &= p.x == expected_x;
        expected_x += 1.0;
        sum.usize(ring.len());
        if let Some(b) = ring.bounds() {
            sum.f32(b.min_x);
            sum.f32(b.min_y);
            sum.f32(b.max_y);
            ok &= b.min_x == expected_x && b.min_y <= b.max_y;
        }
    }
    ok && expected_x == 48.0 && ring.is_empty() && ring.bounds().is_none()
}

#[inline(never)]
fn ring_moving_average(sum: &mut DataSum) -> bool {
    let Some(ring) = wrapped() else {
        return false;
    };
    let mut ok = ring.moving_average(black_box(0)).is_none();
    // 100 is more than the buffer holds: the whole buffer.
    for window in [1, 3, 7, CAP, 100] {
        let Some(p) = ring.moving_average(black_box(window)) else {
            return false;
        };
        point(sum, p);
        ok &= p.x >= 16.0 && p.x <= 47.0 && p.y >= 0.0 && p.y <= 34.0;
    }
    ok
}

#[inline(never)]
fn ring_rate_of_change(sum: &mut DataSum) -> bool {
    let Some(mut ring) = wrapped() else {
        return false;
    };
    let mut ok = true;
    for _ in 0..black_box(8) {
        let Some(rate) = ring.rate_of_change() else {
            return false;
        };
        sum.f32(rate);
        // y spans less than 34 over an x span of at least 24.
        ok &= rate > -2.0 && rate < 2.0;
        ok &= ring.pop().is_some();
    }
    ok
}

#[inline(never)]
fn ring_downsample(sum: &mut DataSum) -> bool {
    let Some(ring) = wrapped() else {
        return false;
    };
    let mut ok = true;
    for (factor, len) in [(1, CAP), (3, 11), (4, 8), (100, 1)] {
        let down = ring.downsample(black_box(factor));
        for p in &down {
            point(sum, *p);
        }
        ok &= down.len() == len && down.iter().all(|p| p.x >= 16.0 && p.x <= 47.0);
    }
    ok
}

// --- Aggregation and downsampling -------------------------------------------

type Input = StaticDataSeries<Point2D, INPUT>;

fn input() -> Option<Input> {
    let mut data = Input::new();
    for i in 0..black_box(INPUT as u32) {
        data.push(black_box(wave(i))).ok()?;
    }
    Some(data)
}

/// Adds the output and checks its order and that no y leaves the input's range.
fn reduced(sum: &mut DataSum, out: &Input) -> Option<usize> {
    let n = ascending(sum, out.iter())?;
    out.iter()
        .all(|p| p.x >= 0.0 && p.x <= 63.0 && p.y >= 0.0 && p.y <= 38.0)
        .then_some(n)
}

/// True if `out` starts and ends with the input's first and last point.
fn keeps_ends(out: &Input) -> bool {
    out.as_slice().first() == Some(&wave(0)) && out.as_slice().last() == Some(&wave(63))
}

fn aggregate(sum: &mut DataSum, strategy: AggregationStrategy, endpoints: bool) -> bool {
    let Some(data) = input() else {
        return false;
    };
    let config = AggregationConfig::new()
        .with_strategy(strategy)
        .with_target_points(TARGET)
        .with_preserve_endpoints(endpoints);
    let Ok(out) = data.aggregate::<INPUT>(&black_box(config)) else {
        return false;
    };
    // 64 points in groups of 4; with the end points, 62 inner ones in 16 groups.
    let len = if endpoints { TARGET + 2 } else { TARGET };
    reduced(sum, &out) == Some(len) && (!endpoints || keeps_ends(&out))
}

#[inline(never)]
fn agg_mean(sum: &mut DataSum) -> bool {
    aggregate(sum, AggregationStrategy::Mean, true)
}

#[inline(never)]
fn agg_mean_no_endpoints(sum: &mut DataSum) -> bool {
    aggregate(sum, AggregationStrategy::Mean, false)
}

#[inline(never)]
fn agg_median(sum: &mut DataSum) -> bool {
    aggregate(sum, AggregationStrategy::Median, true)
}

#[inline(never)]
fn agg_minmax(sum: &mut DataSum) -> bool {
    aggregate(sum, AggregationStrategy::MinMax, true)
}

#[inline(never)]
fn agg_first(sum: &mut DataSum) -> bool {
    aggregate(sum, AggregationStrategy::First, true)
}

#[inline(never)]
fn agg_last(sum: &mut DataSum) -> bool {
    aggregate(sum, AggregationStrategy::Last, true)
}

#[inline(never)]
fn agg_max(sum: &mut DataSum) -> bool {
    aggregate(sum, AggregationStrategy::Max, true)
}

#[inline(never)]
fn agg_min(sum: &mut DataSum) -> bool {
    aggregate(sum, AggregationStrategy::Min, true)
}

/// Every output point is one of the input points.
fn selected(out: &Input) -> bool {
    out.iter().all(|p| p == wave(p.x as u32))
}

#[inline(never)]
fn downsample_lttb(sum: &mut DataSum) -> bool {
    let Some(data) = input() else {
        return false;
    };
    let config = DownsamplingConfig::new().with_max_points(TARGET);
    let Ok(out) = data.downsample_lttb::<INPUT>(&black_box(config)) else {
        return false;
    };
    reduced(sum, &out) == Some(TARGET) && keeps_ends(&out) && selected(&out)
}

fn uniform(sum: &mut DataSum, endpoints: bool) -> bool {
    let Some(data) = input() else {
        return false;
    };
    let config = DownsamplingConfig::new()
        .with_max_points(TARGET - 1)
        .with_preserve_endpoints(endpoints);
    let Ok(out) = data.downsample_uniform::<INPUT>(&black_box(config)) else {
        return false;
    };
    reduced(sum, &out) == Some(TARGET - 1) && selected(&out) && (!endpoints || keeps_ends(&out))
}

#[inline(never)]
fn downsample_uniform(sum: &mut DataSum) -> bool {
    uniform(sum, true)
}

/// Without the end points the indices come from an `f32` step and `round`.
#[inline(never)]
fn downsample_uniform_step(sum: &mut DataSum) -> bool {
    uniform(sum, false)
}

// --- Streaming --------------------------------------------------------------

#[inline(never)]
fn stream_buffer(sum: &mut DataSum) -> bool {
    let config = StreamingConfig::new().with_buffer_capacity(CAP);
    let mut buffer = UnifiedStreamingBuffer::<CAP>::with_config(black_box(config));
    for i in 0..black_box(PUSHES) {
        if buffer
            .push_with_timestamp(black_box(wave(i)), i * 10)
            .is_err()
        {
            return false;
        }
    }
    let order = ascending(sum, buffer.data());
    let Some(b) = buffer.bounds() else {
        return false;
    };
    for v in [b.min_x, b.max_x, b.min_y, b.max_y] {
        sum.f32(v);
    }
    sum.u32(buffer.metrics().total_points as u32);
    sum.u32(buffer.metrics().avg_latency_us);
    sum.usize(buffer.memory_stats().used);
    sum.f32(buffer.memory_stats().utilization_percent());
    let ok = order == Some(CAP)
        && buffer.len() == CAP
        && b.min_x == 16.0
        && b.max_x == 47.0
        && buffer.data().all(|p| p.y >= b.min_y && p.y <= b.max_y);
    buffer.clear();
    ok && buffer.is_empty() && buffer.bounds().is_none()
}

#[inline(never)]
fn stream_source(sum: &mut DataSum) -> bool {
    let mut source = StreamingDataSource::<CAP>::new(black_box(7));
    for i in 0..black_box(PUSHES) {
        if source.update(black_box(wave(i))).is_err() {
            return false;
        }
    }
    let mut ok = source
        .update(black_box(Point2D::new(f32::NAN, 0.0)))
        .is_err();
    source.set_state(SourceState::Paused);
    ok &= source.update(black_box(wave(PUSHES))).is_err();
    let order = ascending(sum, source.data());
    sum.u32(source.id());
    sum.u32(source.metrics().total_points as u32);
    ok && order == Some(CAP) && source.data().next().is_some_and(|p| p.x == 16.0)
}

/// The pipeline has no way to move a source's points into `current_data`, so
/// the source is read back through `source_mut`.
#[inline(never)]
fn stream_pipeline(sum: &mut DataSum) -> bool {
    let config = PipelineConfig::new().with_max_sources(2);
    let mut pipeline =
        StreamingDataPipeline::<Point2D, CAP>::with_config(black_box(30), black_box(config));
    for id in 0..2u32 {
        if pipeline.add_source_with(id, SourceConfig::new()) != Ok(id as usize) {
            return false;
        }
        let Some(source) = pipeline.source_mut(id as usize) else {
            return false;
        };
        for i in 0..black_box(PUSHES) {
            if source.update(black_box(wave(i + id))).is_err() {
                return false;
            }
        }
        if ascending(sum, source.data()) != Some(CAP) {
            return false;
        }
    }
    let full = pipeline.add_source_with(2, SourceConfig::new()).is_err();
    for _ in 0..4 {
        let Ok(updated) = pipeline.update(black_box(33)) else {
            return false;
        };
        sum.bool(updated);
    }
    let current = pipeline.current_data().count();
    sum.usize(current);
    sum.usize(pipeline.source_count());
    sum.u32(pipeline.metrics().avg_pipeline_latency_us);
    full && current <= CAP && pipeline.source_count() == 2
}

#[inline(never)]
fn stream_manager(sum: &mut DataSum) -> bool {
    let mut manager = StreamingChartManager::<4>::new();
    let types = [
        ChartType::Line,
        ChartType::Bar,
        ChartType::Scatter,
        ChartType::Gauge,
    ];
    for (i, chart_type) in (0u32..).zip(types) {
        let Ok(id) = manager.add_chart(black_box(chart_type), i, ChartInstanceConfig::new()) else {
            return false;
        };
        sum.u32(id);
        if id != i {
            return false;
        }
    }
    let full = manager
        .add_chart(ChartType::Custom, 4, ChartInstanceConfig::new())
        .is_err();
    for _ in 0..3 {
        if manager.update(black_box(33)).is_err() {
            return false;
        }
    }
    let metrics = manager.metrics();
    sum.u32(metrics.total_charts);
    sum.u32(metrics.active_charts);
    sum.u32(metrics.total_updates as u32);
    sum.u32(metrics.avg_update_latency_us);
    sum.u32(manager.sync_state().last_sync_time());
    full && manager.active_chart_count() == 4 && metrics.total_updates == 3
}

// --- Axis scales ------------------------------------------------------------

/// Transform, inverse, ticks and labels of a scale over `min..=max`. The inputs
/// ascend, so their positions and the ticks must too.
fn scale<S: ScaleTransform>(sum: &mut DataSum, s: &S, min: f32, max: f32, inputs: &[f32]) -> bool {
    let mut ok = true;
    let mut last = 0.0;
    for &v in inputs {
        let Ok(t) = s.transform(black_box(v)) else {
            return false;
        };
        sum.f32(t);
        ok &= t >= last && t <= 1.0;
        last = t;
    }
    let mut last = f32::NEG_INFINITY;
    for n in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let Ok(v) = s.inverse(black_box(n)) else {
            return false;
        };
        sum.f32(v);
        ok &= v.is_finite() && v > last;
        last = v;
    }
    ok &= s.inverse(black_box(1.5)).is_err();
    let Ok(ticks) = s.get_ticks(black_box(5)) else {
        return false;
    };
    sum.usize(ticks.len());
    let mut last = f32::NEG_INFINITY;
    for &tick in &ticks {
        sum.f32(tick);
        sum.bytes(s.format_value(tick).as_bytes());
        ok &= tick >= min && tick <= max && tick > last;
        last = tick;
    }
    ok && !ticks.is_empty()
}

#[inline(never)]
fn scale_log10(sum: &mut DataSum) -> bool {
    let config = black_box(ScaleConfig::new(1.0, 1000.0));
    let Ok(s) = LogarithmicScale::base10(config) else {
        return false;
    };
    let mut ok = scale(sum, &s, 1.0, 1000.0, &[1.0, 2.5, 10.0, 99.0, 500.0, 1000.0]);
    ok &= s.transform(black_box(0.0)).is_err();
    // The same scale through the enum.
    let Ok(axis) = AxisScale::new(black_box(AxisScaleType::Log10), config) else {
        return false;
    };
    let Ok(t) = axis.transform(black_box(42.0)) else {
        return false;
    };
    sum.f32(t);
    sum.bytes(axis.format_value(black_box(100.0)).as_bytes());
    ok && (0.0..=1.0).contains(&t)
}

#[inline(never)]
fn scale_ln(sum: &mut DataSum) -> bool {
    let Ok(s) = LogarithmicScale::natural(black_box(ScaleConfig::new(0.5, 200.0))) else {
        return false;
    };
    scale(sum, &s, 0.5, 200.0, &[0.5, 1.0, 2.0, 20.0, 150.0, 200.0])
}

#[inline(never)]
fn scale_log2(sum: &mut DataSum) -> bool {
    let Ok(s) = LogarithmicScale::new(black_box(ScaleConfig::new(1.0, 256.0)), black_box(2.0))
    else {
        return false;
    };
    scale(sum, &s, 1.0, 256.0, &[1.0, 3.0, 16.0, 100.0, 255.0, 256.0])
}

#[inline(never)]
fn scale_custom(sum: &mut DataSum) -> bool {
    // Position t / (2 - t) with t = value / 100, so that the inverse needs no
    // maths function.
    let s = CustomScale::new(
        black_box(ScaleConfig::new(0.0, 100.0)),
        |v: f32| {
            let t = v / 100.0;
            Ok(t / (2.0 - t))
        },
        |n: f32| {
            if (0.0..=1.0).contains(&n) {
                Ok(200.0 * n / (1.0 + n))
            } else {
                Err(ChartError::InvalidRange)
            }
        },
    );
    scale(sum, &s, 0.0, 100.0, &[0.0, 1.0, 12.5, 50.0, 87.5, 100.0])
}

// --- Error text -------------------------------------------------------------

/// A fixed buffer to format into; a text that does not fit is an error.
struct Text {
    bytes: [u8; 64],
    len: usize,
}

impl core::fmt::Write for Text {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.len + s.len();
        let room = self.bytes.get_mut(self.len..end).ok_or(core::fmt::Error)?;
        room.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[inline(never)]
fn error_text(sum: &mut DataSum) -> bool {
    fn text(sum: &mut DataSum, value: impl core::fmt::Display) -> bool {
        let mut s = Text {
            bytes: [0; 64],
            len: 0,
        };
        let written = write!(s, "{value}").is_ok();
        sum.bytes(&s.bytes[..s.len]);
        written && s.len > 0
    }
    let mut ok = true;
    for e in [
        ChartError::InsufficientData,
        ChartError::InvalidRange,
        ChartError::InvalidData,
        ChartError::MemoryFull,
        ChartError::RenderingError,
        ChartError::InvalidConfiguration,
        ChartError::DataError(DataError::InvalidDataPoint),
        ChartError::DataError(DataError::BufferFull),
        ChartError::DataError(DataError::InsufficientData),
    ] {
        ok &= text(sum, black_box(e));
    }
    for e in [
        DataError::InvalidDataPoint,
        DataError::BufferFull,
        DataError::InsufficientData,
    ] {
        ok &= text(sum, black_box(e));
    }
    ok &= text(sum, black_box(LayoutError::InsufficientSpace));
    ok &= text(sum, black_box(RenderError::DrawingFailed));
    ok &= text(sum, black_box(RenderError::TextRenderingFailed));
    ok
}

// --- Fills ------------------------------------------------------------------

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    black_box(Rectangle::new(Point::new(x, y), Size::new(width, height)))
}

const DIRECTIONS: [GradientDirection; 4] = [
    GradientDirection::Horizontal,
    GradientDirection::Vertical,
    GradientDirection::Diagonal,
    GradientDirection::ReverseDiagonal,
];

/// Three stops, so that the search between stops runs.
fn linear(direction: GradientDirection) -> Option<LinearGradient<Rgb565>> {
    let mut g = LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, black_box(direction)).ok()?;
    g.add_stop(black_box(0.3), Rgb565::GREEN).ok()?;
    Some(g)
}

fn radial(center: Point) -> Option<RadialGradient<Rgb565>> {
    let mut g = RadialGradient::simple(Rgb565::WHITE, Rgb565::BLUE, black_box(center)).ok()?;
    g.add_stop(black_box(0.4), Rgb565::MAGENTA).ok()?;
    Some(g)
}

#[inline(never)]
fn fill_linear(fb: &mut FrameBuffer) -> bool {
    let mut ok = true;
    for (x, direction) in (0..).step_by(32).zip(DIRECTIONS) {
        let Some(g) = linear(direction) else {
            return false;
        };
        let style = FillStyle::linear_gradient(g);
        ok &= ChartRenderer::draw_filled_rectangle(rect(x, 0, 31, 63), &style, fb).is_ok();
    }
    ok
}

/// The `color-support` path, which blends between the stops.
#[inline(never)]
fn fill_linear_blend(fb: &mut FrameBuffer) -> bool {
    let mut ok = true;
    for (x, direction) in (0..).step_by(32).zip(DIRECTIONS) {
        let Some(g) = linear(direction) else {
            return false;
        };
        ok &= ChartRenderer::draw_linear_gradient_rect_rgb565(rect(x, 0, 31, 63), &g, fb).is_ok();
    }
    ok
}

#[inline(never)]
fn fill_radial(fb: &mut FrameBuffer) -> bool {
    let mut ok = true;
    // The centre is in percent of the rectangle.
    for (x, center) in [(0, Point::new(50, 50)), (64, Point::new(20, 80))] {
        let Some(g) = radial(center) else {
            return false;
        };
        let style = FillStyle::radial_gradient(g);
        ok &= ChartRenderer::draw_filled_rectangle(rect(x, 0, 63, 63), &style, fb).is_ok();
    }
    ok
}

#[inline(never)]
fn fill_radial_blend(fb: &mut FrameBuffer) -> bool {
    let mut ok = true;
    for (x, center) in [(0, Point::new(50, 50)), (64, Point::new(20, 80))] {
        let Some(g) = radial(center) else {
            return false;
        };
        ok &= ChartRenderer::draw_radial_gradient_rect_rgb565(rect(x, 0, 63, 63), &g, fb).is_ok();
    }
    ok
}

#[inline(never)]
fn fill_pattern(fb: &mut FrameBuffer) -> bool {
    let patterns = [
        PatternType::HorizontalLines {
            spacing: 5,
            width: 2,
        },
        PatternType::VerticalLines {
            spacing: 4,
            width: 1,
        },
        PatternType::DiagonalLines {
            spacing: 6,
            width: 2,
        },
        PatternType::Dots {
            spacing: 7,
            radius: 2,
        },
        PatternType::Checkerboard { size: 3 },
        PatternType::CrossHatch {
            spacing: 8,
            width: 1,
        },
    ];
    let mut ok = true;
    for (i, pattern) in (0i32..).zip(patterns) {
        let fill = PatternFill::new(Rgb565::YELLOW, Rgb565::BLUE, black_box(pattern));
        let area = rect(i % 3 * 43, i / 3 * 32, 41, 30);
        let style = FillStyle::pattern(fill);
        ok &= ChartRenderer::draw_filled_rectangle(area, &style, fb).is_ok();
    }
    ok
}

// --- Fluent builders --------------------------------------------------------

/// The charts' data type has a capacity of 256.
fn chart_data() -> Option<StaticDataSeries<Point2D, 256>> {
    let mut data = StaticDataSeries::new();
    for i in 0..black_box(16) {
        data.push(black_box(wave(i))).ok()?;
    }
    Some(data)
}

#[inline(never)]
fn fluent_line(fb: &mut FrameBuffer) -> bool {
    let Some(data) = chart_data() else {
        return false;
    };
    let built = Fluent::line::<Rgb565>()
        .preset(black_box(ChartPreset::Professional))
        .color(black_box(Rgb565::GREEN))
        .line_width(black_box(2))
        .marker_size(black_box(5))
        .build();
    let Ok(chart) = built else {
        return false;
    };
    let viewport = black_box(fb.bounding_box());
    chart.draw(&data, chart.config(), viewport, fb).is_ok()
}

#[inline(never)]
fn fluent_bar(fb: &mut FrameBuffer) -> bool {
    let Some(data) = chart_data() else {
        return false;
    };
    let built = Fluent::bar::<Rgb565>()
        .preset(black_box(ChartPreset::Vibrant))
        .bar_width(black_box(5))
        .build();
    let Ok(chart) = built else {
        return false;
    };
    let viewport = black_box(fb.bounding_box());
    chart.draw(&data, chart.config(), viewport, fb).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Body;

    #[test]
    fn has_every_listed_scenario() {
        let names: Vec<&str> = SCENARIOS.iter().map(|s| s.name).collect();
        assert_eq!(
            names.join(" "),
            "ring_push ring_reject ring_pop ring_moving_average ring_rate_of_change \
             ring_downsample agg_mean agg_mean_no_endpoints agg_median agg_minmax \
             agg_first agg_last agg_max agg_min downsample_lttb downsample_uniform \
             downsample_uniform_step stream_buffer stream_source stream_pipeline \
             stream_manager scale_log10 scale_ln scale_log2 scale_custom error_text \
             fill_linear fill_linear_blend fill_radial fill_radial_blend fill_pattern \
             fluent_line fluent_bar"
        );
    }

    #[test]
    fn every_scenario_is_ok() {
        let mut failed = Vec::new();
        for s in SCENARIOS {
            let ok = match s.body {
                Body::Draw(f) => {
                    let mut fb = FrameBuffer::new();
                    f(&mut fb) && fb.lit() > 0
                }
                Body::Data(f) => {
                    let mut sum = DataSum::new();
                    f(&mut sum) && sum.count() > 0
                }
            };
            if !ok {
                failed.push(s.name);
            }
        }
        assert_eq!(failed, Vec::<&str>::new());
    }
}
