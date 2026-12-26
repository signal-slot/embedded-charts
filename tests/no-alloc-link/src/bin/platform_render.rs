//! No-alloc link guard (issue #50): platform kernels, the display renderers of
//! `render::optimized` and the public renderers of `render` (charts, clipping,
//! primitives, text, animation frames).
//!
//! Gradient and pattern fills belong to another binary.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use common::{FrameBuffer, NullTarget, H, W};
use core::hint::black_box;
use embedded_charts::animation::{ChartAnimator, EasingFunction, Progress};
use embedded_charts::chart::{
    traits::{AnimatedChart, AnimationRenderer, Chart, ChartBuilder},
    AnimatedBarChart, BarChart,
};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_charts::error::ChartResult;
use embedded_charts::platform::{get_platform, GenericPlatform, PlatformOptimized};
use embedded_charts::render::{
    text::TextRenderer, AnimationFrameRenderer, ChartRenderer, ClippingRenderer, EPaperRenderer,
    EnhancedChartRenderer, OLEDRenderer, OptimizedRenderer, PrimitiveRenderer, TFTRenderer,
};
use embedded_charts::style::{FillStyle, LineStyle, StrokeStyle};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::Size,
    mono_font::{ascii::FONT_4X6, MonoTextStyle},
    pixelcolor::{BinaryColor, PixelColor, Rgb565},
    prelude::Point,
    primitives::Rectangle,
};

type Series = StaticDataSeries<Point2D, 256>;

/// `AnimationFrameRenderer` needs a chart that is also an `AnimationRenderer`,
/// and no chart of the library implements that trait, so wrap one here.
struct FramedBar {
    chart: AnimatedBarChart<Rgb565>,
    frame_rate: u32,
}

impl Chart<Rgb565> for FramedBar {
    type Data = <AnimatedBarChart<Rgb565> as Chart<Rgb565>>::Data;
    type Config = <AnimatedBarChart<Rgb565> as Chart<Rgb565>>::Config;

    fn draw<D>(
        &self,
        data: &Self::Data,
        config: &Self::Config,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        self.chart.draw(data, config, viewport, target)
    }
}

impl AnimatedChart<Rgb565> for FramedBar {
    type AnimatedData = <AnimatedBarChart<Rgb565> as AnimatedChart<Rgb565>>::AnimatedData;

    fn draw_animated<D>(
        &self,
        data: &Self::Data,
        config: &Self::Config,
        viewport: Rectangle,
        target: &mut D,
        progress: Progress,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        self.chart
            .draw_animated(data, config, viewport, target, progress)
    }

    fn create_transition_animator(
        &self,
        from: Self::AnimatedData,
        to: Self::AnimatedData,
        easing: EasingFunction,
    ) -> ChartAnimator<Self::AnimatedData> {
        self.chart.create_transition_animator(from, to, easing)
    }

    fn extract_animated_data(&self, data: &Self::Data) -> ChartResult<Self::AnimatedData> {
        self.chart.extract_animated_data(data)
    }
}

impl AnimationRenderer<Rgb565> for FramedBar {
    fn needs_frame_update(&self) -> bool {
        black_box(true)
    }

    fn frame_rate(&self) -> u32 {
        self.frame_rate
    }

    fn set_frame_rate(&mut self, fps: u32) {
        self.frame_rate = fps;
    }
}

fn point(x: i32, y: i32) -> Point {
    Point::new(black_box(x), black_box(y))
}

fn point2d(x: f32, y: f32) -> Point2D {
    Point2D::new(black_box(x), black_box(y))
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(point(x, y), Size::new(black_box(w), black_box(h)))
}

type Plot<'a> = &'a mut dyn FnMut(i32, i32);
type LineKernel = fn(Point2D, Point2D, Plot<'_>);
type FillKernel = fn(Point2D, u32, u32, Plot<'_>);
type Drawn = Result<(), core::convert::Infallible>;

/// Every method of one platform. The calls go through opaque function pointers,
/// so the kernels keep their own symbols instead of being inlined into `main`.
fn platform<P: PlatformOptimized>(_platform: P) {
    for f in [P::fast_sqrt, P::fast_sin, P::fast_cos] {
        let f: fn(f32) -> f32 = black_box(f);
        black_box(f(black_box(2.5)));
        black_box(f(black_box(-4.0)));
    }

    let mut sum = 0i32;
    let mut plot = |x: i32, y: i32| sum = sum.wrapping_mul(31).wrapping_add(x ^ (y << 8));
    let line: LineKernel = black_box(|a, b, plot| P::draw_line_optimized(a, b, plot));
    // Shallow and steep, in both directions.
    line(point2d(1.0, 2.0), point2d(40.0, 9.0), &mut plot);
    line(point2d(30.0, 40.0), point2d(24.0, 3.0), &mut plot);
    let fill: FillKernel = black_box(|at, w, h, plot| P::fill_rect_optimized(at, w, h, plot));
    fill(point2d(3.0, 4.0), black_box(19), black_box(5), &mut plot);
    black_box(sum);
}

/// Every method of one display renderer, outside and inside a batch. The draw
/// calls are opaque function pointers, for the same reason as in `platform`.
fn display<C: PixelColor, R: OptimizedRenderer<C>>(renderer: &mut R, color: C) {
    black_box(renderer.display_type());
    let line: fn(&mut R, Point, Point, C, u32) -> Drawn = black_box(R::draw_line_optimized);
    let fill: fn(&mut R, Rectangle, C) -> Drawn = black_box(R::draw_filled_rect_optimized);
    for batch in [false, true] {
        if black_box(batch) {
            renderer.begin_batch();
        }
        let _ = line(
            renderer,
            point(1, 2),
            point(40, 30),
            black_box(color),
            black_box(2),
        );
        let _ = fill(renderer, rect(5, 6, 10, 8), black_box(color));
        if black_box(batch) {
            renderer.end_batch();
        }
    }
    black_box(renderer);
}

fn chart_renderer(target: &mut NullTarget) {
    let color = black_box(Rgb565::new(10, 50, 20));
    let line = LineStyle::solid(color).width(black_box(2));
    let stroke = StrokeStyle::new(color, black_box(1));
    let fill = FillStyle::solid(color);
    let area = rect(2, 3, 40, 30);

    black_box(ChartRenderer::draw_line(point(0, 0), point(30, 20), &line, target).is_ok());
    let points = black_box([point(0, 0), point(10, 20), point(30, 5)]);
    black_box(ChartRenderer::draw_polyline(&points, &line, target).is_ok());
    black_box(ChartRenderer::draw_filled_rectangle(area, &fill, target).is_ok());
    black_box(ChartRenderer::draw_rectangle(area, Some(&stroke), Some(&fill), target).is_ok());
    black_box(
        ChartRenderer::draw_circle(
            point(32, 24),
            black_box(10),
            Some(&stroke),
            Some(&fill),
            target,
        )
        .is_ok(),
    );
    // A zero spacing would never leave the loops of draw_grid.
    let spacing = Size::new(black_box(8).max(1), black_box(6).max(1));
    black_box(ChartRenderer::draw_grid(area, spacing, &line, target).is_ok());
    black_box(ChartRenderer::clear_area(area, color, target).is_ok());
}

fn clipping() {
    let bounds = rect(0, 0, W, H);
    black_box(ClippingRenderer::is_point_visible(point(5, 5), bounds));
    black_box(ClippingRenderer::is_rectangle_visible(
        rect(60, 40, 10, 10),
        bounds,
    ));
    // Both end points outside, on different sides.
    black_box(ClippingRenderer::clip_line(
        point(-10, -20),
        point(90, 70),
        bounds,
    ));
}

fn primitives(target: &mut NullTarget) {
    let color = black_box(Rgb565::new(20, 10, 5));
    let stroke = StrokeStyle::new(color, black_box(1));
    let fill = FillStyle::solid(color);

    black_box(
        PrimitiveRenderer::draw_triangle(
            point(5, 40),
            point(20, 4),
            point(45, 22),
            Some(&stroke),
            Some(&fill),
            target,
        )
        .is_ok(),
    );
    black_box(
        PrimitiveRenderer::draw_diamond(
            point(32, 24),
            black_box(12),
            Some(&stroke),
            Some(&fill),
            target,
        )
        .is_ok(),
    );
}

fn text(target: &mut NullTarget) {
    let style = MonoTextStyle::new(&FONT_4X6, black_box(Rgb565::new(31, 63, 31)));
    let label = black_box("no alloc");

    black_box(TextRenderer::draw_text(label, point(1, 1), &style, target).is_ok());
    black_box(TextRenderer::text_size::<Rgb565>(label, &FONT_4X6));
    black_box(
        TextRenderer::draw_centered_text(label, rect(0, 0, W, H), &style, &FONT_4X6, target)
            .is_ok(),
    );
}

fn chart_renderers(target: &mut NullTarget) {
    let viewport = rect(0, 0, W, H);
    let mut data = Series::new();
    for i in 0..black_box(6u8) {
        let _ = data.push(point2d(f32::from(i), f32::from(i * 3 + 1)));
    }
    let data = black_box(data);

    if let Ok(chart) = BarChart::<Rgb565>::builder().build() {
        black_box(
            EnhancedChartRenderer::render_chart(&chart, &data, chart.config(), viewport, target)
                .is_ok(),
        );
    }

    if let Ok(chart) = AnimatedBarChart::<Rgb565>::builder().build() {
        let mut framed = FramedBar {
            chart,
            frame_rate: black_box(30),
        };
        framed.set_frame_rate(black_box(25));
        let config = framed.chart.config();

        black_box(
            EnhancedChartRenderer::render_animated_chart(&framed, &data, config, viewport, target)
                .is_ok(),
        );

        let mut frames = AnimationFrameRenderer::new(black_box(framed.frame_rate()));
        black_box(frames.update(black_box(0)));
        black_box(frames.update(black_box(100)));
        frames.set_frame_rate(black_box(50));
        black_box(frames.frame_rate());
        black_box(
            frames
                .render_animated_chart(&framed, &data, config, viewport, target)
                .is_ok(),
        );
        black_box(frames.charts_need_update::<Rgb565>(&[&framed]));
        frames.reset();
        black_box(&frames);
        black_box(AnimationFrameRenderer::default().frame_rate());

        let config = config.clone();
        black_box(
            EnhancedChartRenderer::update_and_render(
                &mut framed,
                &data,
                black_box(16),
                &config,
                viewport,
                target,
            )
            .is_ok(),
        );
    }

    black_box(
        EnhancedChartRenderer::clear_viewport(viewport, black_box(Rgb565::new(0, 0, 0)), target)
            .is_ok(),
    );
}

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    platform(get_platform());
    platform(GenericPlatform);

    // The renderers own their display; black_box on the renderer keeps it.
    let on = black_box(BinaryColor::On);
    display(&mut OLEDRenderer::new(FrameBuffer::new()), on);
    display(
        &mut TFTRenderer::new(NullTarget::new()),
        Rgb565::new(5, 40, 9),
    );
    display(&mut EPaperRenderer::new(FrameBuffer::new()), on);

    let mut target = NullTarget::new();
    chart_renderer(&mut target);
    clipping();
    primitives(&mut target);
    text(&mut target);
    chart_renderers(&mut target);

    black_box(target.checksum());
    loop {
        core::hint::spin_loop();
    }
}
