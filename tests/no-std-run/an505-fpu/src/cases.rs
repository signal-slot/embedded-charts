//! The cases. All inputs are fixed and pass through `black_box`, so that the
//! compiler cannot compute a result itself.
//!
//! A case returns `None` if a call fails or a result cannot be right whatever
//! the backend (wrong length, nothing drawn). The exact values are compared
//! with the host through the checksum.

use crate::sum::{Frame, Sum};
use core::hint::black_box;
use embedded_charts::axes::range::{calculate_nice_range, RangeCalculationConfig};
use embedded_charts::axes::scale::{
    AxisScale, AxisScaleType, LinearScale, LogarithmicScale, ScaleConfig, ScaleTransform,
};
use embedded_charts::axes::ticks::{LinearTickGenerator, LogTickGenerator};
use embedded_charts::axes::traits::{Axis, TickGenerator};
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::chart::{
    BoxPlotChart, BoxPlotData, BoxPlotStats, ColorRamp, HeatmapChart, HeatmapData,
};
use embedded_charts::data::aggregation::{
    AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig,
};
use embedded_charts::data::bounds::{calculate_bounds, DataBounds};
use embedded_charts::data::ring_buffer::PointRingBuffer;
use embedded_charts::data::streaming::{
    PipelineConfig, SourceConfig, StreamingConfig, StreamingDataPipeline, UnifiedStreamingBuffer,
};
use embedded_charts::prelude::*;
use embedded_graphics::{
    geometry::{Dimensions, Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

/// Computes something and adds the results to the checksum.
pub type Case = fn(&mut Sum) -> Option<()>;

/// Name and code of every compared case, in the order they are printed.
pub const CASES: &[(&str, Case)] = &[
    ("ring_stats", ring_stats),
    ("ring_bounds", ring_bounds),
    ("ring_moving_average", ring_moving_average),
    ("ring_rate_of_change", ring_rate_of_change),
    ("ring_downsample", ring_downsample),
    ("agg_mean", |s| aggregate(s, AggregationStrategy::Mean)),
    ("agg_median", |s| aggregate(s, AggregationStrategy::Median)),
    ("agg_minmax", |s| aggregate(s, AggregationStrategy::MinMax)),
    ("agg_first", |s| aggregate(s, AggregationStrategy::First)),
    ("agg_last", |s| aggregate(s, AggregationStrategy::Last)),
    ("agg_max", |s| aggregate(s, AggregationStrategy::Max)),
    ("agg_min", |s| aggregate(s, AggregationStrategy::Min)),
    ("agg_group_stats", agg_group_stats),
    ("lttb", lttb),
    ("downsample_uniform", downsample_uniform),
    ("stream_buffer", stream_buffer),
    ("stream_pipeline", stream_pipeline),
    ("bounds_nice", bounds_nice),
    ("scale_linear", scale_linear),
    ("scale_log10", scale_log10),
    ("scale_ln", scale_ln),
    ("scale_log2", scale_log2),
    ("axis_linear", axis_linear),
    ("axis_nice_range", axis_nice_range),
    ("ticks_linear", ticks_linear),
    ("ticks_linear_minor", ticks_linear_minor),
    ("ticks_log", ticks_log),
    ("frame_scatter", frame_scatter),
    ("frame_gauge", frame_gauge),
    ("frame_heatmap", frame_heatmap),
    ("frame_box_plot", frame_box_plot),
    ("frame_curve", frame_curve),
];

/// Point `i` of a wavy ramp through zero. Hardly any value is exact in `f32`,
/// so every step rounds. x increases with `i`.
fn wave(i: u32) -> Point2D {
    let i = black_box(i);
    let x = i as f32 * 0.37 - 5.1;
    Point2D::new(x, ((i * 7) % 23) as f32 * 1.1 - 9.7 + x * 0.13)
}

// --- Ring buffer ------------------------------------------------------------

/// Capacity of the ring and streaming buffers.
const CAP: usize = 32;
/// Points pushed into them, so that they wrap.
const PUSHES: u32 = 48;

fn ring() -> Option<PointRingBuffer<CAP>> {
    let mut ring = PointRingBuffer::new();
    for i in 0..PUSHES {
        ring.push_point(wave(i)).ok()?;
    }
    Some(ring)
}

fn ring_stats(sum: &mut Sum) -> Option<()> {
    let ring = ring()?;
    let n = sum.points(ring.iter_chronological().copied());
    let stats = ring.stats();
    sum.usize(stats.total_writes as usize);
    sum.usize(stats.total_reads as usize);
    sum.usize(stats.overflow_count as usize);
    sum.usize(stats.peak_usage);
    (n == CAP).then_some(())
}

/// The bounds while the buffer fills, wraps and is emptied again, so that they
/// are extended as well as rescanned.
fn ring_bounds(sum: &mut Sum) -> Option<()> {
    fn add(sum: &mut Sum, ring: &PointRingBuffer<CAP>) -> Option<()> {
        let b = ring.bounds()?;
        sum.f32s(&[b.min_x, b.max_x, b.min_y, b.max_y]);
        (b.min_x <= b.max_x && b.min_y <= b.max_y).then_some(())
    }
    let mut ring = PointRingBuffer::<CAP>::new();
    for i in 0..PUSHES {
        ring.push_point(wave(i)).ok()?;
        add(sum, &ring)?;
    }
    while ring.len() > 1 {
        sum.point(ring.pop()?);
        add(sum, &ring)?;
    }
    Some(())
}

fn ring_moving_average(sum: &mut Sum) -> Option<()> {
    let ring = ring()?;
    // 100 is more than the buffer holds: the whole buffer.
    for window in [1, 3, 7, 24, CAP, 100] {
        sum.point(ring.moving_average(black_box(window))?);
    }
    Some(())
}

fn ring_rate_of_change(sum: &mut Sum) -> Option<()> {
    let mut ring = ring()?;
    for _ in 0..20 {
        sum.f32(ring.rate_of_change()?);
        ring.pop()?;
    }
    Some(())
}

fn ring_downsample(sum: &mut Sum) -> Option<()> {
    let ring = ring()?;
    for (factor, len) in [(1, CAP), (3, 11), (4, 8), (100, 1)] {
        let out = ring.downsample(black_box(factor));
        if sum.points(out.iter().copied()) != len {
            return None;
        }
    }
    Some(())
}

// --- Aggregation and downsampling -------------------------------------------

/// Not a multiple of the target sizes below, so groups have uneven lengths.
const INPUT: usize = 61;

type Series = StaticDataSeries<Point2D, 256>;

fn input() -> Option<Series> {
    let mut data = Series::new();
    for i in 0..INPUT as u32 {
        data.push(wave(i)).ok()?;
    }
    Some(data)
}

fn aggregate(sum: &mut Sum, strategy: AggregationStrategy) -> Option<()> {
    let data = input()?;
    for (target, endpoints) in [(16, true), (16, false), (7, true), (3, false), (1, false)] {
        let config = AggregationConfig::new()
            .with_strategy(strategy)
            .with_target_points(target)
            .with_preserve_endpoints(endpoints);
        let out: Series = data.aggregate(&black_box(config)).ok()?;
        let n = sum.points(out.iter());
        if n == 0 || n >= INPUT {
            return None;
        }
    }
    Some(())
}

fn agg_group_stats(sum: &mut Sum) -> Option<()> {
    let data = input()?;
    for group in data.as_slice().chunks(9) {
        let s = data.calculate_group_stats(group).ok()?;
        sum.f32s(&[s.min_x, s.max_x, s.min_y, s.max_y, s.mean_x, s.mean_y]);
        sum.usize(s.count);
    }
    Some(())
}

fn lttb(sum: &mut Sum) -> Option<()> {
    let data = input()?;
    for target in [3, 10, 16, 37] {
        let config = DownsamplingConfig::new().with_max_points(target);
        let out: Series = data.downsample_lttb(&black_box(config)).ok()?;
        if sum.points(out.iter()) != target {
            return None;
        }
    }
    Some(())
}

/// Without the end points the indices come from an `f32` step and `round`.
fn downsample_uniform(sum: &mut Sum) -> Option<()> {
    let data = input()?;
    for target in [5, 16, 37] {
        for endpoints in [true, false] {
            let config = DownsamplingConfig::new()
                .with_max_points(target)
                .with_preserve_endpoints(endpoints);
            let out: Series = data.downsample_uniform(&black_box(config)).ok()?;
            let n = sum.points(out.iter());
            if n == 0 || n > target {
                return None;
            }
        }
    }
    Some(())
}

// --- Streaming --------------------------------------------------------------

fn stream_buffer(sum: &mut Sum) -> Option<()> {
    let config = StreamingConfig::new().with_buffer_capacity(CAP);
    let mut buffer = UnifiedStreamingBuffer::<CAP>::with_config(black_box(config));
    for i in 0..PUSHES {
        buffer.push_with_timestamp(wave(i), i * 10).ok()?;
        let b = buffer.bounds()?;
        sum.f32s(&[b.min_x, b.max_x, b.min_y, b.max_y]);
    }
    let n = sum.points(buffer.data());
    sum.usize(buffer.metrics().total_points as usize);
    sum.f32(buffer.memory_stats().utilization_percent());
    (n == CAP).then_some(())
}

fn stream_pipeline(sum: &mut Sum) -> Option<()> {
    let config = PipelineConfig::new().with_max_sources(2);
    let mut pipeline =
        StreamingDataPipeline::<Point2D, CAP>::with_config(black_box(30), black_box(config));
    for id in 0..2u32 {
        let index = pipeline.add_source_with(id, SourceConfig::new()).ok()?;
        let source = pipeline.source_mut(index)?;
        for i in 0..PUSHES {
            source.update(wave(i + id * 5)).ok()?;
        }
        if sum.points(source.data()) != CAP {
            return None;
        }
    }
    for delta_ms in [33, 16, 50, 33] {
        sum.usize(usize::from(pipeline.update(black_box(delta_ms)).ok()?));
    }
    sum.points(pipeline.current_data());
    sum.usize(pipeline.source_count());
    sum.usize(pipeline.metrics().avg_pipeline_latency_us as usize);
    Some(())
}

// --- Bounds and scales ------------------------------------------------------

fn bounds_nice(sum: &mut Sum) -> Option<()> {
    let data = calculate_bounds(input()?.iter()).ok()?;
    let wide = DataBounds::new(-0.0123, 0.0456, -98_765.4, 1.5e6).ok()?;
    let tiny = DataBounds::new(3.0e-7, 9.1e-7, 1000.1, 1000.7).ok()?;
    for b in black_box([data, wide, tiny]) {
        for b in [b, b.nice_bounds(), b.with_padding(black_box(7.5))] {
            sum.f32s(&[b.min_x, b.max_x, b.min_y, b.max_y]);
        }
    }
    Some(())
}

/// Transform (clamped below and above the range too), inverse, ticks, labels.
fn scale(sum: &mut Sum, s: &impl ScaleTransform, inputs: &[f32]) -> Option<()> {
    for &v in inputs {
        sum.f32(s.transform(black_box(v)).ok()?);
    }
    for i in 0..=16u32 {
        sum.f32(s.inverse(black_box(i as f32 / 16.0)).ok()?);
    }
    for count in [1, 5, 8, 16] {
        let ticks = s.get_ticks(black_box(count)).ok()?;
        sum.usize(ticks.len());
        for &tick in &ticks {
            sum.f32(tick);
            sum.bytes(s.format_value(tick).as_bytes());
        }
    }
    Some(())
}

fn scale_linear(sum: &mut Sum) -> Option<()> {
    let config = black_box(ScaleConfig::new(-12.7, 88.9));
    let inputs = [-50.0, -12.7, -3.3, 0.1, 9.99, 42.42, 88.8, 88.9, 1.0e9];
    scale(sum, &LinearScale::new(config).ok()?, &inputs)
}

fn scale_log10(sum: &mut Sum) -> Option<()> {
    let config = black_box(ScaleConfig::new(0.3, 5000.0));
    let inputs = [0.01, 0.3, 1.0, 2.5, 10.0, 99.0, 777.7, 5000.0, 1.0e6];
    scale(sum, &LogarithmicScale::base10(config).ok()?, &inputs)?;
    // The same scale through the enum.
    let axis = AxisScale::new(black_box(AxisScaleType::Log10), config).ok()?;
    sum.f32(axis.transform(black_box(42.0)).ok()?);
    sum.f32(axis.inverse(black_box(0.42)).ok()?);
    Some(())
}

fn scale_ln(sum: &mut Sum) -> Option<()> {
    let config = black_box(ScaleConfig::new(0.5, 200.0));
    let inputs = [0.1, 0.5, 1.0, 2.0, 20.0, 150.0, 200.0, 300.0];
    scale(sum, &LogarithmicScale::natural(config).ok()?, &inputs)
}

fn scale_log2(sum: &mut Sum) -> Option<()> {
    let config = black_box(ScaleConfig::new(1.0, 256.0));
    let inputs = [0.5, 1.0, 3.0, 16.0, 100.0, 255.0, 256.0];
    let s = LogarithmicScale::new(config, black_box(2.0)).ok()?;
    scale(sum, &s, &inputs)
}

// --- Axis and ticks ---------------------------------------------------------

/// Value to pixel (`f32` to `i32`) and back, inside and outside the range.
fn axis_linear(sum: &mut Sum) -> Option<()> {
    let area = black_box(Rectangle::new(Point::new(3, 5), Size::new(121, 57)));
    for (orientation, position) in [
        (AxisOrientation::Horizontal, AxisPosition::Bottom),
        (AxisOrientation::Vertical, AxisPosition::Left),
    ] {
        let (min, max) = black_box((-7.3f32, 19.1));
        let axis = LinearAxis::<f32, Rgb565>::new(min, max, orientation, position);
        for i in 0..24 {
            let v = wave(i * 3).y;
            sum.i32(axis.transform_value(v, area));
        }
        for v in black_box([-1.0e9, -7.3, 19.1, 1.0e9]) {
            sum.i32(axis.transform_value(v, area));
        }
        for c in [0, 3, 5, 31, 62, 124, 200] {
            sum.f32(axis.inverse_transform(black_box(c), area));
        }
    }
    Some(())
}

fn axis_nice_range(sum: &mut Sum) -> Option<()> {
    let ranges = [
        (8.0, 35.0),
        (0.0, 9.0),
        (-3.7, 12.9),
        (951.0, 1013.5),
        (0.012, 0.034),
        (-88.1, -14.2),
    ];
    for (min, max) in black_box(ranges) {
        let (lo, hi) = calculate_nice_range(min, max, RangeCalculationConfig::default());
        sum.f32s(&[lo, hi]);
    }
    Some(())
}

/// Adds value, kind and label of every tick. Not every range has one: with a
/// span below 1 the step can be larger than the range.
fn ticks(sum: &mut Sum, generator: &impl TickGenerator<f32>, ranges: &[(f32, f32)]) -> Option<()> {
    let mut total = 0;
    for &(min, max) in ranges {
        let ticks = generator.generate_ticks(black_box(min), black_box(max), 32);
        sum.usize(ticks.len());
        for t in &ticks {
            sum.f32(t.value);
            sum.usize(usize::from(t.is_major));
            sum.bytes(t.label.as_ref().map_or("", |l| l.as_str()).as_bytes());
        }
        total += ticks.len();
    }
    (total > 0).then_some(())
}

/// All below 32767, the largest value of the fixed-point backends.
const TICK_RANGES: [(f32, f32); 5] = [
    (0.0, 100.0),
    (-7.3, 19.1),
    (0.013, 0.094),
    (951.0, 1013.5),
    (-12_345.6, 9_876.5),
];

fn ticks_linear(sum: &mut Sum) -> Option<()> {
    for count in [3, 5, 11] {
        ticks(
            sum,
            &LinearTickGenerator::new(black_box(count)),
            &TICK_RANGES,
        )?;
    }
    Some(())
}

fn ticks_linear_minor(sum: &mut Sum) -> Option<()> {
    let generator = LinearTickGenerator::new(black_box(5)).with_minor_ticks(black_box(3));
    ticks(sum, &generator, &TICK_RANGES)
}

fn ticks_log(sum: &mut Sum) -> Option<()> {
    let ranges = [(1.0, 1000.0), (0.3, 5000.0), (2.5, 80.0)];
    ticks(sum, &LogTickGenerator::new(), &ranges)?;
    ticks(sum, &LogTickGenerator::new().with_minor_ticks(), &ranges)?;
    ticks(sum, &LogTickGenerator::with_base(black_box(2.0)), &ranges)
}

// --- Frames -----------------------------------------------------------------

/// The frame `draw` made: all pixels and how many are lit.
fn frame(sum: &mut Sum, draw: impl FnOnce(&mut Frame, Rectangle) -> Option<()>) -> Option<()> {
    let mut fb = Frame::new();
    let area = black_box(fb.bounding_box());
    draw(&mut fb, area)?;
    fb.add_to(sum);
    sum.usize(fb.lit());
    (fb.lit() > 0).then_some(())
}

fn series(points: &[(f32, f32)]) -> Option<Series> {
    let mut data = Series::new();
    for &(x, y) in black_box(points) {
        data.push(Point2D::new(x, y)).ok()?;
    }
    Some(data)
}

/// Circles whose size grows with the logarithm of y.
fn frame_scatter(sum: &mut Sum) -> Option<()> {
    let data = series(&[
        (0.0, 2.0),
        (1.5, 9.0),
        (2.0, 4.5),
        (3.75, 14.0),
        (5.0, 7.25),
        (6.5, 18.0),
        (8.25, 3.0),
        (10.0, 16.5),
    ])?;
    let chart = ScatterChart::builder()
        .point_shape(PointShape::Circle)
        .point_color(Rgb565::YELLOW)
        .with_size_mapping(SizeMapping {
            min_size: black_box(2),
            max_size: black_box(14),
            scaling: SizeScaling::Logarithmic,
        })
        .build()
        .ok()?;
    frame(sum, |fb, area| {
        chart.draw(&data, chart.config(), area, fb).ok()
    })
}

fn frame_gauge(sum: &mut Sum) -> Option<()> {
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, black_box(57.3))).ok()?;
    let chart = GaugeChart::builder()
        .gauge_type(black_box(GaugeType::ThreeQuarter))
        .value_range(black_box(0.0), black_box(100.0))
        .radius(black_box(28))
        .needle_style(NeedleShape::Arrow, Rgb565::WHITE, black_box(0.8), 2)
        .build()
        .ok()?;
    frame(sum, |fb, area| {
        chart.draw(&data, chart.config(), area, fb).ok()
    })
}

fn frame_heatmap(sum: &mut Sum) -> Option<()> {
    let data = HeatmapData::from_rows(black_box([
        [0.0, 1.5, 3.1, 4.4, 6.2, 7.0],
        [2.3, 3.3, 5.0, 6.7, 8.1, 9.4],
        [-1.2, 0.4, 2.8, 7.7, 10.0, 11.6],
        [12.5, 9.9, 7.2, 5.8, 2.0, -3.0],
    ]));
    let colors = [Rgb565::BLUE, Rgb565::GREEN, Rgb565::YELLOW, Rgb565::RED];
    let chart = HeatmapChart::<Rgb565, 4>::builder()
        .ramp(ColorRamp::from_colors(&black_box(colors)).ok()?)
        .cell_gap(black_box(1))
        .build()
        .ok()?;
    frame(sum, |fb, area| chart.draw(&data, area, fb).ok())
}

/// Boxes from five numbers, from sorted and from unsorted samples.
fn frame_box_plot(sum: &mut Sum) -> Option<()> {
    let sorted = black_box([0.5, 2.0, 2.4, 3.9, 5.5, 6.0, 11.3, 12.0]);
    let mut samples = black_box([8.2, 2.9, 14.0, 5.1, 6.6, 3.7, 10.4]);
    let [min, q1, median, q3, max] = black_box([1.5, 3.2, 4.8, 7.1, 9.6]);
    let mut data = BoxPlotData::<3>::new();
    data.push(BoxPlotStats::new(min, q1, median, q3, max).ok()?)
        .ok()?;
    data.push(BoxPlotStats::from_sorted(&sorted).ok()?).ok()?;
    data.push(BoxPlotStats::from_samples(&mut samples).ok()?)
        .ok()?;
    let chart = BoxPlotChart::<Rgb565>::builder()
        .box_color(Rgb565::BLUE)
        .median_color(Rgb565::YELLOW)
        .whisker_color(Rgb565::WHITE)
        .build()
        .ok()?;
    frame(sum, |fb, area| chart.draw(&data, area, fb).ok())
}

fn frame_curve(sum: &mut Sum) -> Option<()> {
    let data = series(&[
        (0.0, 2.2),
        (1.3, 13.7),
        (2.1, 4.9),
        (4.8, 17.3),
        (5.5, 16.1),
        (7.9, 1.4),
        (10.0, 11.6),
    ])?;
    let chart = CurveChart::builder()
        .line_color(Rgb565::MAGENTA)
        .interpolation_type(black_box(InterpolationType::CatmullRom))
        .subdivisions(black_box(9))
        .tension(black_box(0.7))
        .build()
        .ok()?;
    frame(sum, |fb, area| {
        chart.draw(&data, chart.config(), area, fb).ok()
    })
}
