//! Draw-time benchmark for the chart types the board scenarios do not cover.
//!
//! Times one draw of each chart into a 320x240 `Rgb565` target, twice:
//!
//! - `counting`: a target that counts calls and forwards nothing, so the time is
//!   the chart's own work plus the call overhead (one counter bump per call);
//! - `framebuffer`: a heap frame buffer that implements `draw_iter`,
//!   `fill_solid` and `fill_contiguous` natively.
//!
//! The times are host times and only indicative: use them to compare a chart
//! with itself before and after a change, not across machines.
//!
//! ```bash
//! cargo bench --bench chart_types_draw -- --quick
//! ```

use criterion::{criterion_group, criterion_main, Criterion};
use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        boxplot::{BoxPlotChart, BoxPlotData, BoxPlotStats},
        curve::CurveChart,
        error_bar::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue},
        gauge::GaugeChart,
        heatmap::{ColorRamp, HeatmapChart, HeatmapData},
        line::LineChart,
        scatter::ScatterChart,
        stacked::{AnimatedStackedBarChart, AnimatedStackedLineChart, StackedData},
        traits::{Chart, ChartBuilder},
    },
    dashboard::{GridPosition, SimpleDashboard},
    data::{point::Point2D, series::StaticDataSeries},
    grid::GridBuilder,
    legend::{
        Legend, LegendAlignment, LegendBuilder, LegendMargins, LegendPosition, LegendRenderer,
        PositionCalculator, StandardLegendBuilder, StandardLegendRenderer,
    },
};
use embedded_graphics::{
    pixelcolor::{Rgb565, RgbColor},
    prelude::*,
    primitives::Rectangle,
};
use std::{convert::Infallible, hint::black_box};

const W: u32 = 320;
const H: u32 = 240;

type Series = StaticDataSeries<Point2D, 256>;

/// Counts calls and pixels; draws nothing.
#[derive(Default)]
struct CountingTarget {
    calls: usize,
    pixels: usize,
}

impl OriginDimensions for CountingTarget {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for CountingTarget {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.calls += 1;
        self.pixels += pixels.into_iter().count();
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.calls += 1;
        self.pixels += colors
            .into_iter()
            .take(area.size.width as usize * area.size.height as usize)
            .count();
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Infallible> {
        self.calls += 1;
        self.pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

/// 320x240 frame buffer with native fills.
struct FrameBuffer {
    px: Vec<u16>,
}

impl FrameBuffer {
    fn new() -> Self {
        Self {
            px: vec![0; (W * H) as usize],
        }
    }
}

impl OriginDimensions for FrameBuffer {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for FrameBuffer {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < W && (p.y as u32) < H {
                self.px[(p.y as u32 * W + p.x as u32) as usize] = c.into_storage();
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        let area = area.intersection(&Rectangle::new(Point::zero(), Size::new(W, H)));
        if area.is_zero_sized() {
            return Ok(());
        }
        let c = color.into_storage();
        let x0 = area.top_left.x as usize;
        let x1 = x0 + area.size.width as usize;
        for y in area.rows() {
            let row = y as usize * W as usize;
            self.px[row + x0..row + x1].fill(c);
        }
        Ok(())
    }
}

/// Registers `counting` and `framebuffer` variants of one scene. `$setup`
/// runs once per variant and is not timed; `$body` is one draw into `$t`.
macro_rules! scene {
    ($c:expr, $name:expr, $setup:expr, |$s:ident, $t:ident| $body:expr) => {{
        let mut group = $c.benchmark_group($name);
        {
            let $s = $setup;
            let mut $t = CountingTarget::default();
            group.bench_function("counting", |b| {
                b.iter(|| {
                    $body;
                    black_box(&mut $t);
                })
            });
        }
        {
            let $s = $setup;
            let mut $t = FrameBuffer::new();
            group.bench_function("framebuffer", |b| {
                b.iter(|| {
                    $body;
                    black_box(&mut $t);
                })
            });
        }
        group.finish();
    }};
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(W, H))
}

fn series(n: usize, f: impl Fn(f32) -> f32) -> Series {
    let mut s = Series::new();
    for i in 0..n {
        let x = i as f32;
        let _ = s.push(Point2D::new(x, f(x)));
    }
    s
}

fn gauge(c: &mut Criterion) {
    let mut one = StaticDataSeries::<Point2D, 1>::new();
    let _ = one.push(Point2D::new(0.0, 65.0));
    scene!(
        c,
        "gauge_default",
        (
            GaugeChart::<Rgb565>::builder().build().unwrap(),
            one.clone()
        ),
        |s, t| s.0.draw(&s.1, s.0.config(), viewport(), &mut t).unwrap()
    );
    scene!(
        c,
        "gauge_3_zones",
        (
            GaugeChart::<Rgb565>::builder()
                .value_range(0.0, 100.0)
                .add_threshold_zone(0.0, 40.0, Rgb565::GREEN)
                .add_threshold_zone(40.0, 75.0, Rgb565::YELLOW)
                .add_threshold_zone(75.0, 100.0, Rgb565::RED)
                .build()
                .unwrap(),
            one.clone()
        ),
        |s, t| s.0.draw(&s.1, s.0.config(), viewport(), &mut t).unwrap()
    );
}

fn scatter(c: &mut Criterion) {
    scene!(
        c,
        "scatter_32",
        (
            ScatterChart::<Rgb565>::new(),
            series(32, |x| (x * 7.0) % 23.0 + x * 0.5)
        ),
        |s, t| s.0.draw(&s.1, s.0.config(), viewport(), &mut t).unwrap()
    );
}

fn stacked_data(layers: usize, points: usize) -> StackedData<Point2D, 256> {
    let mut d = StackedData::new();
    let colors = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE];
    for l in 0..layers {
        let s = series(points, |x| 5.0 + ((x as usize * 3 + l * 5) % 7) as f32);
        d.add_layer(s, "layer", colors[l % 3]).unwrap();
    }
    d
}

fn stacked(c: &mut Criterion) {
    scene!(
        c,
        "stacked_bars_3x6",
        (AnimatedStackedBarChart::<Rgb565>::new(), stacked_data(3, 6)),
        |s, t| s
            .0
            .draw(&s.1, &Default::default(), viewport(), &mut t)
            .unwrap()
    );
    scene!(
        c,
        "stacked_lines_3x16",
        (
            AnimatedStackedLineChart::<Rgb565>::new(),
            stacked_data(3, 16)
        ),
        |s, t| s
            .0
            .draw(&s.1, &Default::default(), viewport(), &mut t)
            .unwrap()
    );
}

fn curve(c: &mut Criterion) {
    scene!(
        c,
        "curve_16",
        (
            CurveChart::<Rgb565>::new(),
            series(16, |x| 10.0 + (x * 0.7).sin() * 5.0)
        ),
        |s, t| s
            .0
            .draw(&s.1, &Default::default(), viewport(), &mut t)
            .unwrap()
    );
}

fn heatmap(c: &mut Criterion) {
    let ramp = ColorRamp::<Rgb565, 4>::from_colors(&[
        Rgb565::BLUE,
        Rgb565::CYAN,
        Rgb565::YELLOW,
        Rgb565::RED,
    ])
    .unwrap();
    let mut data = HeatmapData::<8, 4>::new();
    for r in 0..4 {
        for col in 0..8 {
            data.set(col, r, (col * 4 + r) as f32).unwrap();
        }
    }
    scene!(
        c,
        "heatmap_8x4",
        (
            HeatmapChart::<Rgb565, 4>::builder()
                .ramp(ramp.clone())
                .value_range(0.0, 31.0)
                .build()
                .unwrap(),
            data
        ),
        |s, t| s.0.draw(&s.1, viewport(), &mut t).unwrap()
    );
}

fn box_plot(c: &mut Criterion) {
    let mut data = BoxPlotData::<8>::new();
    for i in 0..5 {
        let b = 10.0 + i as f32 * 3.0;
        data.push(BoxPlotStats::new(b, b + 4.0, b + 7.0, b + 11.0, b + 18.0).unwrap())
            .unwrap();
    }
    scene!(
        c,
        "boxplot_5",
        (BoxPlotChart::<Rgb565>::new(), data.clone()),
        |s, t| s.0.draw(&s.1, viewport(), &mut t).unwrap()
    );
}

fn error_bars(c: &mut Criterion) {
    let mut data = ErrorBarData::<16>::new();
    for i in 0..8 {
        let x = i as f32;
        data.push(ErrorPoint::new(
            Point2D::new(x, 10.0 + (x * 1.3) % 6.0),
            ErrorValue::symmetric(1.5),
        ))
        .unwrap();
    }
    scene!(
        c,
        "error_bars_8",
        (ErrorBarRenderer::<Rgb565>::new(), data.clone()),
        |s, t| s.0.draw(&s.1, viewport(), &mut t).unwrap()
    );
}

fn line_legend_axes_grid(c: &mut Criterion) {
    let chart_area = Rectangle::new(Point::new(0, 24), Size::new(W, H - 24));
    let mk = || {
        let x_axis: LinearAxis<f32, Rgb565> =
            LinearAxis::new(0.0, 31.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
        let y_axis: LinearAxis<f32, Rgb565> =
            LinearAxis::new(0.0, 40.0, AxisOrientation::Vertical, AxisPosition::Left);
        let chart = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::BLUE)
            .with_grid(GridBuilder::new().professional().build())
            .with_x_axis(x_axis)
            .with_y_axis(y_axis)
            .build()
            .unwrap();
        let legend = StandardLegendBuilder::<Rgb565>::new()
            .position(LegendPosition::Top)
            .add_line_entry("Temperature", Rgb565::BLUE)
            .unwrap()
            .add_line_entry("Humidity", Rgb565::GREEN)
            .unwrap()
            .professional_style()
            .build()
            .unwrap();
        let rect = PositionCalculator::new(viewport(), chart_area)
            .with_margins(LegendMargins::new(4, 4, 4, 4))
            .with_alignment(LegendAlignment::Center)
            .calculate_legend_rect(LegendPosition::Top, legend.calculate_size())
            .unwrap();
        (
            chart,
            series(32, |x| (x * 7.0) % 23.0 + x * 0.5),
            legend,
            rect,
        )
    };
    scene!(c, "line_legend_axes_grid", mk(), |s, t| {
        s.0.draw(&s.1, s.0.config(), chart_area, &mut t).unwrap();
        StandardLegendRenderer::new()
            .render(&s.2, s.3, &mut t)
            .unwrap();
    });
}

fn dashboard(c: &mut Criterion) {
    let dash = SimpleDashboard::new(1, 2, 4);
    let left = dash.get_viewport(GridPosition::new(0, 0), viewport());
    let right = dash.get_viewport(GridPosition::new(0, 1), viewport());
    let mk = || {
        let line = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::BLUE)
            .build()
            .unwrap();
        let mut one = StaticDataSeries::<Point2D, 1>::new();
        let _ = one.push(Point2D::new(0.0, 65.0));
        (
            line,
            GaugeChart::<Rgb565>::builder().build().unwrap(),
            series(32, |x| (x * 7.0) % 23.0 + x * 0.5),
            one,
        )
    };
    scene!(c, "dashboard_2_panels", mk(), |s, t| {
        s.0.draw(&s.2, s.0.config(), left, &mut t).unwrap();
        s.1.draw(&s.3, s.1.config(), right, &mut t).unwrap();
    });
}

criterion_group!(
    benches,
    gauge,
    scatter,
    stacked,
    curve,
    heatmap,
    box_plot,
    error_bars,
    line_legend_axes_grid,
    dashboard
);
criterion_main!(benches);
