//! Compiles the Rust examples of `docs/MIGRATION.md`.
//!
//! Each module-level function below holds a copy of one block of the guide, and
//! `every_guide_block_is_compiled_here` fails when a block is changed or added
//! there without the copy here. Blocks directly under "Before:" show the 0.4.0
//! API and are not compiled.
//!
//! The copies are compared line by line, ignoring indentation, so rustfmt is
//! turned off for them. Lines that rustdoc hides (`# ...`) are not compared.

#![allow(dead_code, unused_imports, unused_variables)]

#[rustfmt::skip]
fn prelude_after() {
use embedded_charts::prelude::*;
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::legend::{LegendPosition, StandardLegend};

let axis = LinearAxis::<f32, Rgb565>::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
let legend = StandardLegend::<Rgb565>::new(LegendPosition::Right);
}

#[cfg(all(
    feature = "line",
    feature = "bar",
    feature = "pie",
    feature = "scatter",
    feature = "gauge",
    feature = "custom",
    feature = "animations",
    feature = "anti-aliasing"
))]
#[rustfmt::skip]
fn chart_types_to_import() {
// needs the `line`, `bar`, `pie`, `scatter`, `gauge`, `custom`, `animations` and `anti-aliasing` features
use embedded_charts::prelude::*;
use embedded_charts::animation::{ChartAnimator, EasingFunction, Progress, StreamingAnimator};
use embedded_charts::axes::LinearAxis;
use embedded_charts::chart::{AnimatedBarChart, AnimatedBarChartBuilder};
use embedded_charts::chart::{AnimatedLineChart, AnimatedLineChartBuilder};
use embedded_charts::chart::BorderStyle as ScatterBorderStyle;
use embedded_charts::chart::LinePattern as ScatterLinePattern;
use embedded_charts::chart::{ConnectionStyle, CustomChart, CustomChartBuilder};
use embedded_charts::chart::{LabelStyle, PieSlice, ValueDisplayPosition, ValueFormat};
use embedded_charts::grid::GridSystem;
use embedded_charts::render::aa::AntiAlias;
}

#[cfg(feature = "line")]
#[rustfmt::skip]
mod fluent_after {
use embedded_charts::prelude::*;
use embedded_charts::fluent::Chart as FluentChart;

fn draw_line<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    let data = data_points![(0.0, 10.0), (1.0, 20.0)];
    let chart = FluentChart::line().build()?;
    let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
    chart.draw(&data, chart.config(), viewport, display) // Chart
}

#[test]
fn draws() {
    use embedded_graphics::{mock_display::MockDisplay, prelude::*};

    let mut display = MockDisplay::<Rgb565>::new();
    display.set_allow_overdraw(true);
    draw_line(&mut display).unwrap();
    assert!(!display.affected_area().is_zero_sized());
}
}

#[rustfmt::skip]
fn traits_after() {
use embedded_charts::prelude::*;
use embedded_charts::legend::{Legend, LegendBuilder, LegendPosition, StandardLegendBuilder};
use embedded_charts::time::{ManualTimeProvider, TimeProvider};

let legend = StandardLegendBuilder::<Rgb565>::new()
    .position(LegendPosition::Right)
    .add_line_entry("Temp", Rgb565::RED)
    .unwrap()
    .build() // LegendBuilder
    .unwrap();
let size = legend.calculate_size(); // Legend
let now = ManualTimeProvider::new().current_time_ms(); // TimeProvider
}

#[rustfmt::skip]
mod wildcard_arm_after {
use embedded_charts::error::ChartError;

fn handle_data() {}
fn handle_render() {}
fn handle_other() {}

fn handle(err: ChartError) {
    match err {
        ChartError::InvalidData => handle_data(),
        ChartError::RenderingError => handle_render(),
        _ => handle_other(),
    }
}
}

#[rustfmt::skip]
mod removed_error_items_after {
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::error::{ChartError, DataError};

type Buf = StaticDataSeries<Point2D, 64>;

fn fill(buf: &mut Buf, p: Point2D) -> Result<(), DataError> {
    buf.push(p).map_err(|_| DataError::BufferFull)
}

fn check(err: ChartError) {
    if let ChartError::DataError(DataError::BufferFull) = err { /* ... */ }
}
}

#[rustfmt::skip]
mod enum_match_after {
use embedded_charts::data::ring_buffer::OverflowMode;

fn name(mode: OverflowMode) -> &'static str {
    match mode {
        OverflowMode::Overwrite => "overwrite",
        OverflowMode::Reject => "reject",
        _ => "other",
    }
}
}

#[rustfmt::skip]
fn axes() {
use embedded_charts::axes::{AxisConfig, AxisOrientation, AxisPosition, RangeCalculationConfig, ScaleConfig};

let axis = AxisConfig::<f32>::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
    .with_show_grid(true)
    .with_show_labels(false);
let range = RangeCalculationConfig::new().with_target_tick_count(6);
let scale = ScaleConfig::new(0.0, 100.0).with_include_zero(true).with_nice_bounds(false);
}

#[rustfmt::skip]
fn aggregation_and_ring_buffer() {
use embedded_charts::data::aggregation::{AggregationConfig, AggregationStrategy, DownsamplingConfig};
use embedded_charts::data::ring_buffer::{OverflowMode, RingBufferConfig};

let agg = AggregationConfig::new()
    .with_strategy(AggregationStrategy::MinMax)
    .with_target_points(50);
let down = DownsamplingConfig::new().with_max_points(50);
let ring = RingBufferConfig::new().with_overflow_mode(OverflowMode::Reject);
}

#[rustfmt::skip]
fn legend() -> embedded_charts::prelude::ChartResult<()> {
use embedded_charts::legend::types::{CompactLegendEntry, MarkerShape, MarkerStyle};
use embedded_charts::legend::{
    BackgroundStyle, DefaultLegend, DefaultLegendEntry, LegendEntryType, LegendPosition,
    LegendStyle, TextStyle,
};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;

let entry_type = LegendEntryType::Bar {
    color: Rgb565::RED,
    border_color: None,
    border_width: 0,
};
let entry = DefaultLegendEntry::new("Temp", entry_type.clone())?.with_visible(false);
let compact = CompactLegendEntry::new("T", entry_type)?;
let style = LegendStyle::<Rgb565>::new()
    .with_text(TextStyle::new().with_font_size(8).with_color(Rgb565::BLACK))
    .with_background(BackgroundStyle::new().with_opacity(200));
let marker = MarkerStyle::new(MarkerShape::Circle, Rgb565::RED, 6, true);

let legend = DefaultLegend::<Rgb565>::new(LegendPosition::TopRight);
let count = legend.entries().len();
Ok(())
}

#[test]
fn legend_example_runs() {
    legend().unwrap();
}

#[rustfmt::skip]
fn style_and_interpolation() {
use embedded_charts::math::interpolation::{InterpolationConfig, InterpolationType};
use embedded_charts::style::{BorderStyle, FontConfig, LineStyle, StrokeStyle, Theme};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;

let line = LineStyle::dashed(Rgb565::RED).width(2);
let border = BorderStyle::rounded(line, 4).visible(true);
let stroke = StrokeStyle::new(Rgb565::BLUE, 3);
let font = FontConfig::new(Rgb565::BLACK, 12);
let theme = Theme::new(Rgb565::WHITE, Rgb565::BLUE, Rgb565::GREEN, Rgb565::BLACK, Rgb565::CSS_GRAY)
    .with_accent(Rgb565::RED);
let interp = InterpolationConfig::new(InterpolationType::CatmullRom)
    .with_subdivisions(16)
    .with_tension(0.7)
    .with_closed(true);
}

#[rustfmt::skip]
fn grid() {
use embedded_charts::grid::style::{GridLineStyle, GridStyle, GridVisibility, MajorGridStyle};
use embedded_charts::style::LineStyle;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;

let major = MajorGridStyle::new(LineStyle::solid(Rgb565::CSS_GRAY)).with_enabled(true);
let style = GridStyle::<Rgb565>::new()
    .with_major(major)
    .with_visibility(GridVisibility::new(true, true, true, false));
let line = GridLineStyle::new(LineStyle::dotted(Rgb565::CSS_GRAY)).with_opacity(0.5);
}

#[cfg(feature = "animations")]
#[rustfmt::skip]
fn streaming() {
// needs the `animations` feature
use embedded_charts::data::streaming::{ErrorRecovery, PipelineConfig, StreamingConfig, SyncMode};

let streaming = StreamingConfig::new().with_buffer_capacity(150).with_auto_scale(true);
let pipeline = PipelineConfig::new()
    .with_max_sources(2)
    .with_sync_mode(SyncMode::Synchronized)
    .with_error_recovery(ErrorRecovery::ContinueOnError);
}

#[rustfmt::skip]
fn layout_and_dashboard() {
use embedded_charts::dashboard::{GridLayout, GridPosition};
use embedded_charts::layout::{ChartLayout, Viewport};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;

let area = Rectangle::new(Point::zero(), Size::new(320, 240));
let layout = ChartLayout::new(area).with_title(20).unwrap();
let view = Viewport::new(area).with_zoom(2.0).with_offset(Point::new(4, 4));
let grid = GridLayout::new(2, 3);
let pos = GridPosition::with_span(0, 0, 1, 2);
}

#[cfg(feature = "bar")]
#[rustfmt::skip]
fn chart_paths_after() {
use embedded_charts::chart::{BarChart, BarWidth};
}

/// The lines of `text` without indentation and blank lines, each ending in `\n`.
fn normalized<'a>(lines: impl Iterator<Item = &'a str>) -> String {
    lines
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .flat_map(|line| [line, "\n"])
        .collect()
}

#[test]
fn every_guide_block_is_compiled_here() {
    let this_file = normalized(include_str!("migration_examples.rs").lines());
    let mut lines = include_str!("../docs/MIGRATION.md").lines();
    let mut previous = "";
    let mut compiled = 0;

    while let Some(line) = lines.next() {
        if line.starts_with("```rust") {
            let block: Vec<&str> = lines.by_ref().take_while(|l| *l != "```").collect();
            if previous != "Before:" {
                let code = normalized(
                    block
                        .into_iter()
                        .filter(|l| *l != "#" && !l.starts_with("# ")),
                );
                assert!(
                    this_file.contains(&format!("\n{code}")),
                    "this block of docs/MIGRATION.md has no copy in tests/migration_examples.rs:\n{code}"
                );
                compiled += 1;
            }
        }
        if !line.is_empty() {
            previous = line;
        }
    }

    assert_eq!(compiled, 15, "number of Rust blocks outside 'Before:'");
}
