//! The measured operations. The caller owns the data, the outputs and the frame
//! ([`World`]), so a peak shows what the library uses, including the chart that
//! the operation builds. The charts and their inputs are those of the
//! `tests/stack-usage*` images.
//!
//! `prepare` and `result` run outside the measurement.
// Configs are built as `default()` plus assignments: they are `#[non_exhaustive]`.
#![allow(clippy::field_reassign_with_default)]

use crate::frame::{Frame, Sum, AREA};
use core::hint::black_box;
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::dashboard::{GridPosition, SimpleDashboard};
use embedded_charts::data::aggregation::{
    AggregationConfig, AggregationStrategy, DownsamplingConfig,
};
use embedded_charts::data::bounds::DataBounds;
use embedded_charts::data::ring_buffer::PointRingBuffer;
use embedded_charts::data::streaming::{StreamingConfig, UnifiedStreamingBuffer};
use embedded_charts::data::IntPoint;
use embedded_charts::grid::{GridSpacing, GridSystem};
use embedded_charts::legend::{
    DefaultLegend, DefaultLegendRenderer, LegendEntryType, LegendPosition, LegendRenderer,
};
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::BinaryColor;

/// Capacity of every series and buffer.
const N: usize = 256;
/// Output size of aggregation and downsampling.
const TARGET: usize = 64;

type Series = StaticDataSeries<Point2D, N>;

const STRATEGIES: [AggregationStrategy; 7] = [
    AggregationStrategy::Mean,
    AggregationStrategy::Median,
    AggregationStrategy::MinMax,
    AggregationStrategy::First,
    AggregationStrategy::Last,
    AggregationStrategy::Max,
    AggregationStrategy::Min,
];

/// Everything the operations read and write.
pub struct World {
    pub frame: Frame,
    series: Series,
    /// One value, for the gauges.
    single: StaticDataSeries<Point2D, 1>,
    stacked: StackedData<Point2D, N>,
    heat: HeatmapData<8, 4>,
    small_heat: HeatmapData<4, 2>,
    boxes: BoxPlotData<8>,
    errors: ErrorBarData<16>,
    ints: StaticDataSeries<IntPoint, N>,
    ring: PointRingBuffer<N>,
    stream: UnifiedStreamingBuffer<N>,
    /// One output per aggregation strategy; downsampling uses the first.
    outs: [Series; STRATEGIES.len()],
}

impl World {
    pub fn new() -> Self {
        // Any threshold of 100 % or more lets the full window wrap.
        let mut config = StreamingConfig::default();
        config.buffer_capacity = N;
        config.memory_threshold = 101.0;
        Self {
            frame: Frame::new(),
            series: Series::new(),
            single: StaticDataSeries::new(),
            stacked: StackedData::new(),
            heat: HeatmapData::new(),
            small_heat: HeatmapData::new(),
            boxes: BoxPlotData::new(),
            errors: ErrorBarData::new(),
            ints: StaticDataSeries::new(),
            ring: PointRingBuffer::new(),
            stream: UnifiedStreamingBuffer::with_config(config),
            outs: core::array::from_fn(|_| Series::new()),
        }
    }

    /// Replaces the series by the first `n` points of a wavy ramp.
    fn ramp(&mut self, n: u32) -> bool {
        self.series.clear();
        (0..n).all(|i| self.series.push(wave(i)).is_ok())
    }

    fn values(&mut self, values: &[f32]) -> bool {
        self.series.clear();
        let mut points = values.iter().enumerate();
        points.all(|(i, v)| self.series.push(Point2D::new(i as f32, *v)).is_ok())
    }

    fn single(&mut self, value: f32) -> bool {
        self.single.clear();
        self.single.push(Point2D::new(0.0, value)).is_ok()
    }

    /// Three layers of `n` points.
    fn layers(&mut self, n: u32) -> bool {
        self.stacked = StackedData::new();
        (0..3).all(|layer| {
            let mut s = Series::new();
            (0..n).all(|i| {
                let y = ((i * 5 + layer * 3) % 11) as f32 + 2.0;
                s.push(Point2D::new(i as f32, y)).is_ok()
            }) && self
                .stacked
                .add_layer(s, "s", Rgb565::new(31, 63, 31))
                .is_ok()
        })
    }
}

fn wave(i: u32) -> Point2D {
    let x = i as f32;
    Point2D::new(x, ((i * 7) % 23) as f32 + x * 0.5)
}

pub struct Op {
    pub name: &'static str,
    /// Sets up the inputs.
    pub prepare: fn(&mut World) -> bool,
    /// The measured call.
    pub run: fn(&mut World) -> bool,
    /// Checksum of what `run` left, and the lit pixels of a picture.
    pub result: fn(&World) -> (u32, Option<u32>),
}

const fn op(
    name: &'static str,
    prepare: fn(&mut World) -> bool,
    run: fn(&mut World) -> bool,
    result: fn(&World) -> (u32, Option<u32>),
) -> Op {
    Op {
        name,
        prepare,
        run,
        result,
    }
}

/// Every operation has a line in `budgets.txt`. The first one draws a picture;
/// the faults of the self-test rely on that.
pub static OPS: &[Op] = &[
    op("line", |w| w.ramp(32), |w| line(w, false), picture),
    op("line_smooth", |w| w.ramp(32), |w| line(w, true), picture),
    op("curve", |w| w.ramp(16), curve, picture),
    op(
        "bar",
        |w| w.values(&[30.0, 50.0, 20.0, 60.0, 40.0, 55.0]),
        bar,
        picture,
    ),
    op("pie", slices, |w| pie(w, false), picture),
    op("donut", slices, |w| pie(w, true), picture),
    op("scatter", |w| w.ramp(32), scatter, picture),
    op("gauge", |w| w.single(65.0), gauge, picture),
    op("stacked_bars", |w| w.layers(6), stacked_bars, picture),
    op("stacked_lines", |w| w.layers(16), stacked_lines, picture),
    op("heatmap", heat_cells, heatmap, picture),
    op("box_plot", box_stats, box_plot, picture),
    op("error_bars", error_points, error_bars, picture),
    op(
        "line_axes_grid_legend",
        |w| w.ramp(32),
        line_axes_grid_legend,
        picture,
    ),
    op("dashboard", dashboard_data, dashboard, picture),
    op("ring_push_full", fill_ring, ring_push, ring_data),
    op(
        "aggregate_into",
        |w| w.ramp(N as u32),
        aggregate,
        |w| points(w.outs.iter().flat_map(|s| s.iter())),
    ),
    op(
        "lttb_into",
        |w| w.ramp(N as u32),
        lttb,
        |w| points(w.outs[0].iter()),
    ),
    op("stream_push_full", fill_stream, stream_push, stream_data),
    op(
        "sort_by_x",
        descending,
        |w| {
            black_box(&mut w.ints).sort_by_x();
            true
        },
        |w| {
            let mut sum = Sum::new();
            for p in w.ints.iter() {
                sum.u32(p.x as u32);
                sum.u32(p.y as u32);
            }
            (sum.0, None)
        },
    ),
];

// --- Results ----------------------------------------------------------------

fn picture(w: &World) -> (u32, Option<u32>) {
    (w.frame.sum(), Some(w.frame.lit()))
}

fn points(points: impl Iterator<Item = Point2D>) -> (u32, Option<u32>) {
    points_and_bounds(points, None)
}

fn points_and_bounds(
    points: impl Iterator<Item = Point2D>,
    bounds: Option<DataBounds<f32, f32>>,
) -> (u32, Option<u32>) {
    let mut sum = Sum::new();
    for p in points {
        sum.f32(p.x);
        sum.f32(p.y);
    }
    if let Some(b) = bounds {
        for v in [b.min_x, b.max_x, b.min_y, b.max_y] {
            sum.f32(v);
        }
    }
    (sum.0, None)
}

// --- Charts -----------------------------------------------------------------

fn line(w: &mut World, smooth: bool) -> bool {
    let chart = LineChart::builder()
        .line_color(BinaryColor::On)
        .smooth(smooth)
        .build();
    chart.is_ok_and(|c| {
        c.draw(black_box(&w.series), c.config(), AREA, &mut w.frame)
            .is_ok()
    })
}

fn curve(w: &mut World) -> bool {
    let chart = CurveChart::builder().line_color(BinaryColor::On).build();
    chart.is_ok_and(|c| {
        c.draw(black_box(&w.series), c.config(), AREA, &mut w.frame)
            .is_ok()
    })
}

fn bar(w: &mut World) -> bool {
    let chart = BarChart::builder()
        .bar_width(BarWidth::Fixed(12))
        .colors(&[BinaryColor::On])
        .build();
    chart.is_ok_and(|c| {
        c.draw(black_box(&w.series), c.config(), AREA, &mut w.frame)
            .is_ok()
    })
}

fn slices(w: &mut World) -> bool {
    w.values(&[30.0, 25.0, 20.0, 15.0, 10.0])
}

fn pie(w: &mut World, donut: bool) -> bool {
    let mut builder = PieChart::builder()
        .radius(28)
        .colors(&[BinaryColor::On, BinaryColor::Off]);
    if donut {
        builder = builder.donut(14);
    }
    builder.build().is_ok_and(|c| {
        c.draw(black_box(&w.series), c.config(), AREA, &mut w.frame)
            .is_ok()
    })
}

fn scatter(w: &mut World) -> bool {
    let chart = ScatterChart::builder()
        .point_color(BinaryColor::On)
        .point_size(3)
        .build();
    chart.is_ok_and(|c| {
        c.draw(black_box(&w.series), c.config(), AREA, &mut w.frame)
            .is_ok()
    })
}

fn gauge(w: &mut World) -> bool {
    let chart = GaugeChart::builder()
        .gauge_type(GaugeType::Semicircle)
        .value_range(0.0, 100.0)
        // The default radius does not fit the frame.
        .radius(28)
        .add_threshold_zone(0.0, 50.0, BinaryColor::On)
        .add_threshold_zone(50.0, 80.0, BinaryColor::On)
        .add_threshold_zone(80.0, 100.0, BinaryColor::On)
        .build();
    chart.is_ok_and(|c| {
        c.draw(black_box(&w.single), c.config(), AREA, &mut w.frame)
            .is_ok()
    })
}

fn stacked_bars(w: &mut World) -> bool {
    let chart = AnimatedStackedBarChart::<BinaryColor>::builder()
        .bar_width(StackedBarWidth::Fixed(12))
        .spacing(4)
        .build();
    chart.is_ok_and(|c| {
        let config = ChartConfig::<BinaryColor>::default();
        c.draw(black_box(&w.stacked), &config, AREA, &mut w.frame)
            .is_ok()
    })
}

fn stacked_lines(w: &mut World) -> bool {
    let chart = AnimatedStackedLineChart::<BinaryColor>::builder().build();
    chart.is_ok_and(|c| {
        let config = ChartConfig::<BinaryColor>::default();
        c.draw(black_box(&w.stacked), &config, AREA, &mut w.frame)
            .is_ok()
    })
}

fn heat_cells(w: &mut World) -> bool {
    (0..4).all(|r| (0..8).all(|c| w.heat.set(c, r, (c * 4 + r * 3) as f32).is_ok()))
}

/// Draws cells of any size as a heatmap from off to on.
fn draw_heat<const X: usize, const Y: usize>(
    data: &HeatmapData<X, Y>,
    area: embedded_graphics::primitives::Rectangle,
    frame: &mut Frame,
) -> bool {
    ColorRamp::<BinaryColor, 8>::from_colors(&[BinaryColor::Off, BinaryColor::On])
        .and_then(|ramp| HeatmapChart::<BinaryColor>::builder().ramp(ramp).build())
        .is_ok_and(|c| c.draw(black_box(data), area, frame).is_ok())
}

fn heatmap(w: &mut World) -> bool {
    draw_heat(&w.heat, AREA, &mut w.frame)
}

fn box_stats(w: &mut World) -> bool {
    w.boxes = BoxPlotData::new();
    (0..5u8).all(|i| {
        let b = f32::from(i) * 3.0;
        BoxPlotStats::new(b, b + 4.0, b + 6.0, b + 9.0, b + 14.0)
            .is_ok_and(|s| w.boxes.push(s).is_ok())
    })
}

fn box_plot(w: &mut World) -> bool {
    BoxPlotChart::<BinaryColor>::builder()
        .box_color(BinaryColor::On)
        .median_color(BinaryColor::On)
        .whisker_color(BinaryColor::On)
        .build()
        .is_ok_and(|c| c.draw(black_box(&w.boxes), AREA, &mut w.frame).is_ok())
}

fn error_points(w: &mut World) -> bool {
    w.errors = ErrorBarData::new();
    (0..8).all(|i| {
        let point = ErrorPoint::new(wave(i), ErrorValue::symmetric(2.0));
        w.errors.push(point).is_ok()
    })
}

/// The error bars alone: a line under them would hide their own use.
fn error_bars(w: &mut World) -> bool {
    let renderer = ErrorBarRenderer::<BinaryColor>::builder()
        .color(BinaryColor::On)
        .build();
    black_box(&w.errors).bounds().is_ok_and(|bounds| {
        renderer
            .draw_with_bounds(&w.errors, AREA, &bounds, &mut w.frame)
            .is_ok()
    })
}

fn line_axes_grid_legend(w: &mut World) -> bool {
    // Blocks, so that builder temporaries are gone before the next part runs.
    let chart = {
        let grid = GridSystem::<BinaryColor>::builder()
            .horizontal_linear(GridSpacing::Pixels(16))
            .vertical_linear(GridSpacing::Pixels(16))
            .build();
        LineChart::builder()
            .line_color(BinaryColor::On)
            .with_grid(grid)
            .with_x_axis(LinearAxis::<f32, BinaryColor>::new(
                0.0,
                32.0,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            ))
            .with_y_axis(LinearAxis::<f32, BinaryColor>::new(
                0.0,
                40.0,
                AxisOrientation::Vertical,
                AxisPosition::Left,
            ))
            .build()
    };
    let drawn = chart.is_ok_and(|c| {
        c.draw(black_box(&w.series), c.config(), AREA, &mut w.frame)
            .is_ok()
    });
    let mut legend = DefaultLegend::<BinaryColor>::new(LegendPosition::TopRight);
    let entries = ["a", "b", "c"].iter().all(|label| {
        let entry = LegendEntryType::Line {
            color: BinaryColor::On,
            width: 1,
            pattern: LinePattern::Solid,
            marker: None,
        };
        legend.add_entry(label, entry).is_ok()
    });
    let renderer = DefaultLegendRenderer::<BinaryColor>::new();
    drawn && entries && renderer.render(&legend, AREA, &mut w.frame).is_ok()
}

fn dashboard_data(w: &mut World) -> bool {
    w.ramp(16)
        && w.single(40.0)
        && (0..4).all(|c| {
            w.small_heat.set(c, 0, c as f32).is_ok()
                && w.small_heat.set(c, 1, (3 - c) as f32).is_ok()
        })
}

/// Line, scatter, gauge and heatmap, one per quadrant.
fn dashboard(w: &mut World) -> bool {
    let cells = SimpleDashboard::new(2, 2, 2);
    let cell = |row, col| cells.get_viewport(GridPosition::new(row, col), AREA);
    let line = LineChart::builder()
        .line_color(BinaryColor::On)
        .build()
        .is_ok_and(|c| {
            c.draw(black_box(&w.series), c.config(), cell(0, 0), &mut w.frame)
                .is_ok()
        });
    let scatter = ScatterChart::builder()
        .point_color(BinaryColor::On)
        .build()
        .is_ok_and(|c| {
            c.draw(black_box(&w.series), c.config(), cell(0, 1), &mut w.frame)
                .is_ok()
        });
    let gauge = GaugeChart::builder()
        .value_range(0.0, 100.0)
        .radius(12)
        .build()
        .is_ok_and(|c| {
            c.draw(black_box(&w.single), c.config(), cell(1, 0), &mut w.frame)
                .is_ok()
        });
    line && scatter && gauge && draw_heat(&w.small_heat, cell(1, 1), &mut w.frame)
}

// --- Data paths -------------------------------------------------------------

/// x ascends, so the oldest point always lies on a bound and the measured push
/// takes the longest path: it drops that point and computes the bounds again.
fn fill_ring(w: &mut World) -> bool {
    w.ring = PointRingBuffer::new();
    (0..N as u32).all(|i| w.ring.push_point(wave(i)).is_ok()) && w.ring.len() == N
}

fn ring_push(w: &mut World) -> bool {
    w.ring.push_point(black_box(wave(N as u32))).is_ok()
}

fn ring_data(w: &World) -> (u32, Option<u32>) {
    points_and_bounds(w.ring.iter_chronological().copied(), w.ring.bounds())
}

fn fill_stream(w: &mut World) -> bool {
    (0..N as u32).all(|i| w.stream.push_with_timestamp(wave(i), i * 10).is_ok())
        && w.stream.len() == N
}

fn stream_push(w: &mut World) -> bool {
    let n = N as u32;
    w.stream
        .push_with_timestamp(black_box(wave(n)), n * 10)
        .is_ok()
}

fn stream_data(w: &World) -> (u32, Option<u32>) {
    points_and_bounds(w.stream.data(), w.stream.bounds())
}

fn aggregate(w: &mut World) -> bool {
    let mut config = AggregationConfig::default();
    config.target_points = TARGET;
    STRATEGIES.iter().zip(&mut w.outs).all(|(strategy, out)| {
        config.strategy = *black_box(strategy);
        black_box(&w.series).aggregate_into(&config, out).is_ok()
    })
}

fn lttb(w: &mut World) -> bool {
    let mut config = DownsamplingConfig::default();
    config.max_points = TARGET;
    black_box(&w.series)
        .downsample_lttb_into(black_box(&config), &mut w.outs[0])
        .is_ok()
}

fn descending(w: &mut World) -> bool {
    w.ints.clear();
    let n = N as i32;
    (0..n).all(|i| {
        let point = IntPoint::new((n - 1 - i) * 3, (i * 5) % 31);
        w.ints.push(point).is_ok()
    })
}
