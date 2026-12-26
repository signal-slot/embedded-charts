//! The three charts with their options on: the patches move the code behind
//! the options, so it must still draw the same. This image has no size goal.
#![no_std]
#![no_main]

use core::hint::black_box;
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::chart::{
    CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy, ConnectionStyle,
    LineChartBuilder, LinePattern, MarkerShape, MarkerStyle, PointShape, ScatterChartBuilder,
    SizeMapping, SizeScaling,
};
use embedded_charts::grid::{GridSpacing, GridSystem};
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::{BinaryColor, Rgb565};

const ON: BinaryColor = BinaryColor::On;

fn data() -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for (x, y) in black_box([(0., 3.), (1., 9.), (2., 4.), (3., 12.), (4., 7.), (5., 10.)]) {
        let _ = data.push(Point2D::new(x, y));
    }
    data
}

fn axis(
    max: f32,
    orientation: AxisOrientation,
    side: AxisPosition,
) -> LinearAxis<f32, BinaryColor> {
    // Text is black, which a one-bit frame shows as `Off`: it cannot be seen
    // here, but the lines and ticks can.
    LinearAxis::new(-1.0, max, orientation, side)
}

fn x_axis() -> LinearAxis<f32, BinaryColor> {
    axis(7.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
}

fn y_axis() -> LinearAxis<f32, BinaryColor> {
    axis(15.0, AxisOrientation::Vertical, AxisPosition::Left)
}

fn grid() -> GridSystem<BinaryColor> {
    GridSystem::builder()
        .horizontal_linear(GridSpacing::Pixels(12))
        .vertical_linear(GridSpacing::Pixels(12))
        .build()
}

fn markers() -> MarkerStyle<BinaryColor> {
    MarkerStyle {
        shape: MarkerShape::Diamond,
        size: 5,
        color: ON,
        visible: true,
    }
}

#[inline(never)]
fn line(
    name: &str,
    change: impl FnOnce(LineChartBuilder<BinaryColor>) -> LineChartBuilder<BinaryColor>,
) {
    chart_size::show(name, |frame| {
        let Ok(chart) = change(LineChart::builder().line_color(ON)).build() else {
            return false;
        };
        chart
            .draw(&data(), chart.config(), chart_size::viewport(), frame)
            .is_ok()
    });
}

#[inline(never)]
fn scatter(
    name: &str,
    change: impl FnOnce(ScatterChartBuilder<BinaryColor>) -> ScatterChartBuilder<BinaryColor>,
) {
    chart_size::show(name, |frame| {
        let Ok(chart) = change(ScatterChart::builder().point_color(ON).point_size(3)).build()
        else {
            return false;
        };
        chart
            .draw(&data(), chart.config(), chart_size::viewport(), frame)
            .is_ok()
    });
}

fn sizes(max_size: u32, scaling: SizeScaling) -> SizeMapping {
    SizeMapping {
        min_size: 2,
        max_size,
        scaling,
    }
}

fn connections(pattern: LinePattern) -> ConnectionStyle<BinaryColor> {
    ConnectionStyle {
        color: ON,
        width: 1,
        pattern,
    }
}

/// Every second colour is `Off`, so a wrong colour changes the picture.
fn colors(strategy: ColorMappingStrategy) -> ColorMapping<BinaryColor> {
    let mut colors = heapless::Vec::new();
    for color in [ON, BinaryColor::Off, ON, BinaryColor::Off] {
        let _ = colors.push(color);
    }
    ColorMapping { colors, strategy }
}

#[inline(never)]
fn stacked<const L: usize>(name: &str, layers: [[f32; 5]; L], width: u32) {
    chart_size::show(name, |frame| {
        let Ok(chart) = AnimatedStackedLineChart::<BinaryColor>::builder()
            .line_width(width)
            .build()
        else {
            return false;
        };
        let mut data = StackedData::<Point2D, 256>::new();
        for (i, layer) in black_box(layers).into_iter().enumerate() {
            let mut series = StaticDataSeries::new();
            for (x, y) in [0., 1., 2., 3., 4.].into_iter().zip(layer) {
                let _ = series.push(Point2D::new(x, y));
            }
            // `On` and `Off` in turn, so that each layer's edge shows
            let color = Rgb565::new(31 * (1 - i as u8 % 2), 63 * (1 - i as u8 % 2), 31);
            if data.add_layer(series, "", color).is_err() {
                return false;
            }
        }
        let config = ChartConfig::default();
        chart
            .draw(&data, &config, chart_size::viewport(), frame)
            .is_ok()
    });
}

#[cortex_m_rt::entry]
fn main() -> ! {
    line("line-axes-grid", |b| {
        b.with_x_axis(x_axis())
            .with_y_axis(y_axis())
            .with_grid(grid())
    });
    line("line-smooth", |b| b.smooth(true));
    line("line-fill", |b| b.fill_area(ON));
    line("line-markers", |b| b.with_markers(markers()));
    line("line-all", |b| {
        b.with_x_axis(x_axis())
            .with_y_axis(y_axis())
            .margins(Margins::new(2, 5, 9, 11))
            .smooth(true)
            .fill_area(ON)
            .with_markers(markers())
    });
    scatter("scatter-axes-grid", |b| {
        b.with_x_axis(x_axis())
            .with_y_axis(y_axis())
            .with_grid(grid())
    });
    scatter("scatter-connections", |b| {
        b.with_connections(connections(LinePattern::Solid))
    });
    scatter("scatter-dashed", |b| {
        b.with_connections(connections(LinePattern::Dashed))
    });
    scatter("scatter-size-linear", |b| {
        b.with_size_mapping(sizes(11, SizeScaling::Linear))
    });
    scatter("scatter-size-log", |b| {
        b.with_size_mapping(sizes(30, SizeScaling::Logarithmic))
    });
    scatter("scatter-color-value", |b| {
        b.with_color_mapping(colors(ColorMappingStrategy::ValueBased))
    });
    scatter("scatter-color-index", |b| {
        b.with_color_mapping(colors(ColorMappingStrategy::IndexBased))
    });
    scatter("scatter-collisions", |b| {
        b.point_shape(PointShape::Square)
            .point_size(9)
            .with_connections(connections(LinePattern::Solid))
            .with_collision_detection(CollisionSettings {
                enabled: true,
                min_distance: 12,
                strategy: CollisionStrategy::Hide,
            })
    });
    stacked(
        "stacked-steep",
        [[1., 40., 1., 40., 1.], [9., 1., 30., 1., 9.]],
        1,
    );
    stacked("stacked-flat", [[5.; 5], [3.; 5], [4.; 5]], 2);
    stacked(
        "stacked-three",
        [
            [3., 9., 4., 8., 1.],
            [5., 2., 7., 0., 6.],
            [2., 6., 1., 9., 3.],
        ],
        1,
    );
    chart_size::done()
}
