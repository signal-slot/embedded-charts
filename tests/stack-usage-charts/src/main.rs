//! Stack-usage scenarios for the chart types that `tests/stack-usage` (the
//! line/bar/pie board replica) does not cover: gauge, scatter, stacked bars,
//! stacked lines, curve, heatmap, box plot, error bars, a legend with axes and
//! grid, and a 2x2 dashboard layout.
//!
//! The harness (frame buffer, stack painting, semihosting output, memory map)
//! is the one of `tests/stack-usage`; see its docs. Each scenario builds its
//! data on its own stack, builds the chart and draws once into a 128x64
//! one-bit frame buffer, and prints:
//!
//! ```text
//! <name> ok=<bool> stack=<bytes> fnv=<hex> lit=<pixels>
//! ```
//!
//! `scripts/stack_usage_charts.sh` builds this, runs it and prints a table.
#![no_std]
#![no_main]

use core::hint::black_box;
use cortex_m_rt::{entry, exception};
use cortex_m_semihosting::{debug, hprintln};
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
#[cfg(not(feature = "parts"))]
use embedded_charts::dashboard::{GridPosition, SimpleDashboard};
use embedded_charts::grid::{GridSpacing, GridSystem};
use embedded_charts::legend::{
    DefaultLegend, DefaultLegendRenderer, LegendEntryType, LegendPosition, LegendRenderer,
};
use embedded_charts::prelude::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};

const W: usize = 128;
const H: usize = 64;
const PAINT: u32 = 0xA5A5_A5A5;

#[exception]
unsafe fn HardFault(ef: &cortex_m_rt::ExceptionFrame) -> ! {
    hprintln!("HARDFAULT pc={:08x} lr={:08x}", ef.pc(), ef.lr());
    debug::exit(debug::EXIT_FAILURE);
    loop {
        cortex_m::asm::nop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    hprintln!("PANIC");
    debug::exit(debug::EXIT_FAILURE);
    loop {
        cortex_m::asm::nop();
    }
}

/// One bit per pixel, row-major, as an SSD1306 driver keeps it.
struct FrameBuffer {
    bits: [u8; W * H / 8],
}

impl FrameBuffer {
    fn clear(&mut self) {
        self.bits = [0; W * H / 8];
    }

    fn fnv(&self) -> u32 {
        let mut h: u32 = 0x811C_9DC5;
        for b in self.bits {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
        h
    }

    fn lit(&self) -> u32 {
        self.bits.iter().map(|b| b.count_ones()).sum()
    }
}

impl OriginDimensions for FrameBuffer {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for FrameBuffer {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                let i = p.y as usize * W + p.x as usize;
                let mask = 1u8 << (i % 8);
                if c.is_on() {
                    self.bits[i / 8] |= mask;
                } else {
                    self.bits[i / 8] &= !mask;
                }
            }
        }
        Ok(())
    }
}

extern "C" {
    /// End of .data/.bss: the lowest address the stack may grow down to.
    static mut __sheap: u32;
}

/// Fills the free stack below the current stack pointer with a pattern.
#[inline(never)]
fn paint_stack() {
    // No exception may push a frame into the region while it is painted.
    cortex_m::interrupt::free(|_| {
        let low = core::ptr::addr_of_mut!(__sheap);
        // Leave a margin for this function's own frame.
        let high = (cortex_m::register::msp::read() - 128) as *mut u32;
        let mut p = low;
        while p < high {
            // SAFETY: [__sheap, MSP - 128) is unused stack space on this
            // single-stack, heap-less firmware, and interrupts are off.
            unsafe {
                p.write_volatile(PAINT);
                p = p.add(1);
            }
        }
    });
}

/// Bytes of stack used below `top` since the last `paint_stack`.
#[inline(never)]
fn stack_used(top: u32) -> u32 {
    let mut p = core::ptr::addr_of!(__sheap);
    // SAFETY: reads inside the stack region painted by `paint_stack`.
    unsafe {
        while (p as u32) < top && p.read_volatile() == PAINT {
            p = p.add(1);
        }
    }
    top.saturating_sub(p as u32)
}

fn measure(name: &str, fb: &mut FrameBuffer, draw: impl FnOnce(&mut FrameBuffer) -> bool) {
    fb.clear();
    paint_stack();
    let top = cortex_m::register::msp::read();
    let ok = draw(black_box(fb));
    let stack = stack_used(top);
    hprintln!(
        "{} ok={} stack={} fnv={:08x} lit={}",
        name,
        ok,
        stack,
        fb.fnv(),
        fb.lit()
    );
}

type Series = StaticDataSeries<Point2D, 256>;

/// Fills `n` points of a wavy ramp.
fn fill(data: &mut Series, n: u8) {
    for i in 0..n {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        let _ = data.push(Point2D::new(x, y));
    }
}

#[cfg(not(feature = "parts"))]
fn run<T>(r: ChartResult<T>) -> bool {
    r.is_ok()
}

#[cfg(not(feature = "parts"))]
#[inline(never)]
fn draw_gauge(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    let _ = data.push(Point2D::new(0.0, 65.0));
    match GaugeChart::builder()
        .gauge_type(GaugeType::Semicircle)
        .value_range(0.0, 100.0)
        // The default radius (80) does not fit a 128x64 target: the arcs
        // would be clipped away and nothing would be drawn.
        .radius(28)
        .add_threshold_zone(0.0, 50.0, BinaryColor::On)
        .add_threshold_zone(50.0, 80.0, BinaryColor::On)
        .add_threshold_zone(80.0, 100.0, BinaryColor::On)
        .build()
    {
        Ok(chart) => run(chart.draw(black_box(&data), chart.config(), viewport, fb)),
        Err(_) => false,
    }
}

#[cfg(not(feature = "parts"))]
#[inline(never)]
fn draw_scatter(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    fill(&mut data, 32);
    match ScatterChart::builder()
        .point_color(BinaryColor::On)
        .point_size(3)
        .build()
    {
        Ok(chart) => run(chart.draw(black_box(&data), chart.config(), viewport, fb)),
        Err(_) => false,
    }
}

/// Three layers of `n` points each.
#[cfg(not(feature = "parts"))]
fn stacked_data(n: u8) -> StackedData<Point2D, 256> {
    let mut stacked = StackedData::<Point2D, 256>::new();
    for layer in 0..3u8 {
        let mut s = Series::new();
        for i in 0..n {
            let y = f32::from((i * 5 + layer * 3) % 11) + 2.0;
            let _ = s.push(Point2D::new(f32::from(i), y));
        }
        let _ = stacked.add_layer(s, "s", Rgb565::new(31, 63, 31));
    }
    stacked
}

#[cfg(not(feature = "parts"))]
#[inline(never)]
fn draw_stacked_bars(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let data = stacked_data(6);
    match AnimatedStackedBarChart::<BinaryColor>::builder()
        .bar_width(StackedBarWidth::Fixed(12))
        .spacing(4)
        .build()
    {
        Ok(chart) => run(chart.draw(
            black_box(&data),
            &ChartConfig::<BinaryColor>::default(),
            viewport,
            fb,
        )),
        Err(_) => false,
    }
}

#[cfg(not(feature = "parts"))]
#[inline(never)]
fn draw_stacked_lines(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let data = stacked_data(16);
    match AnimatedStackedLineChart::<BinaryColor>::builder().build() {
        Ok(chart) => run(chart.draw(
            black_box(&data),
            &ChartConfig::<BinaryColor>::default(),
            viewport,
            fb,
        )),
        Err(_) => false,
    }
}

#[cfg(not(feature = "parts"))]
#[inline(never)]
fn draw_curve(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    fill(&mut data, 16);
    match CurveChart::builder().line_color(BinaryColor::On).build() {
        Ok(chart) => run(chart.draw(black_box(&data), chart.config(), viewport, fb)),
        Err(_) => false,
    }
}

#[cfg(not(feature = "parts"))]
#[inline(never)]
fn draw_heatmap(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = HeatmapData::<8, 4>::new();
    for r in 0..4 {
        for c in 0..8 {
            let _ = data.set(c, r, (c * 4 + r * 3) as f32);
        }
    }
    let ramp = match ColorRamp::<BinaryColor, 8>::from_colors(&[BinaryColor::Off, BinaryColor::On])
    {
        Ok(r) => r,
        Err(_) => return false,
    };
    match HeatmapChart::<BinaryColor>::builder().ramp(ramp).build() {
        Ok(chart) => run(chart.draw(black_box(&data), viewport, fb)),
        Err(_) => false,
    }
}

#[cfg(not(feature = "parts"))]
#[inline(never)]
fn draw_boxplot(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = BoxPlotData::<8>::new();
    for i in 0..5u8 {
        let b = f32::from(i) * 3.0;
        if let Ok(s) = BoxPlotStats::new(b, b + 4.0, b + 6.0, b + 9.0, b + 14.0) {
            let _ = data.push(s);
        }
    }
    match BoxPlotChart::<BinaryColor>::builder()
        .box_color(BinaryColor::On)
        .median_color(BinaryColor::On)
        .whisker_color(BinaryColor::On)
        .build()
    {
        Ok(chart) => run(chart.draw(black_box(&data), viewport, fb)),
        Err(_) => false,
    }
}

#[cfg(not(feature = "parts"))]
#[inline(never)]
fn draw_error_bars(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut series = Series::new();
    fill(&mut series, 8);
    let mut data = ErrorBarData::<16>::new();
    for p in series.iter() {
        let _ = data.push(ErrorPoint::new(p, ErrorValue::symmetric(2.0)));
    }
    let Ok(bounds) = data.bounds() else {
        return false;
    };
    // The two renderers are built and drawn in their own blocks so their
    // builder temporaries are dropped before the next draw runs.
    let a = {
        let line = match LineChart::builder().line_color(BinaryColor::On).build() {
            Ok(c) => c,
            Err(_) => return false,
        };
        line.draw(black_box(&series), line.config(), viewport, fb)
            .is_ok()
    };
    let b = {
        let renderer = ErrorBarRenderer::<BinaryColor>::builder()
            .color(BinaryColor::On)
            .build();
        renderer
            .draw_with_bounds(black_box(&data), viewport, &bounds, fb)
            .is_ok()
    };
    a && b
}

#[cfg(not(feature = "parts"))]
#[inline(never)]
fn draw_legend_axes_grid(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    // The chart is built in its own block so the grid, axis and builder
    // temporaries are dropped before the draw call, and the data in a block
    // of its own so it is dropped before the legend is built.
    let chart = {
        let grid = GridSystem::<BinaryColor>::builder()
            .horizontal_linear(GridSpacing::Pixels(16))
            .vertical_linear(GridSpacing::Pixels(16))
            .build();
        let x_axis = LinearAxis::<f32, BinaryColor>::new(
            0.0,
            32.0,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        );
        let y_axis = LinearAxis::<f32, BinaryColor>::new(
            0.0,
            40.0,
            AxisOrientation::Vertical,
            AxisPosition::Left,
        );
        match LineChart::builder()
            .line_color(BinaryColor::On)
            .with_grid(grid)
            .with_x_axis(x_axis)
            .with_y_axis(y_axis)
            .build()
        {
            Ok(c) => c,
            Err(_) => return false,
        }
    };
    let mut ok = {
        let mut data = Series::new();
        fill(&mut data, 32);
        chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok()
    };
    ok &= {
        let mut legend = DefaultLegend::<BinaryColor>::new(LegendPosition::TopRight);
        let mut ok = true;
        for label in ["a", "b", "c"] {
            ok &= legend
                .add_entry(
                    label,
                    LegendEntryType::Line {
                        color: BinaryColor::On,
                        width: 1,
                        pattern: LinePattern::Solid,
                        marker: None,
                    },
                )
                .is_ok();
        }
        let renderer = DefaultLegendRenderer::<BinaryColor>::new();
        ok & renderer.render(&legend, viewport, fb).is_ok()
    };
    ok
}

#[cfg(not(feature = "parts"))]
#[inline(never)]
fn draw_dashboard(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    // Each quadrant builds its chart and data in its own block, so the
    // builder and per-quadrant data temporaries are dropped before the next
    // quadrant runs and only the line/scatter data stays live across both.
    let dash = SimpleDashboard::new(2, 2, 2);
    let mut ok = true;
    let mut data = Series::new();
    fill(&mut data, 16);
    {
        if let Ok(chart) = LineChart::builder().line_color(BinaryColor::On).build() {
            let vp = dash.get_viewport(GridPosition::new(0, 0), viewport);
            ok &= chart.draw(black_box(&data), chart.config(), vp, fb).is_ok();
        }
    }
    {
        if let Ok(chart) = ScatterChart::builder().point_color(BinaryColor::On).build() {
            let vp = dash.get_viewport(GridPosition::new(0, 1), viewport);
            ok &= chart.draw(black_box(&data), chart.config(), vp, fb).is_ok();
        }
    }
    {
        let mut g = StaticDataSeries::<Point2D, 1>::new();
        let _ = g.push(Point2D::new(0.0, 40.0));
        if let Ok(chart) = GaugeChart::builder()
            .value_range(0.0, 100.0)
            .radius(12)
            .build()
        {
            let vp = dash.get_viewport(GridPosition::new(1, 0), viewport);
            ok &= chart.draw(black_box(&g), chart.config(), vp, fb).is_ok();
        }
    }
    {
        let mut h = HeatmapData::<4, 2>::new();
        for c in 0..4 {
            let _ = h.set(c, 0, c as f32);
            let _ = h.set(c, 1, (3 - c) as f32);
        }
        if let Ok(ramp) =
            ColorRamp::<BinaryColor, 8>::from_colors(&[BinaryColor::Off, BinaryColor::On])
        {
            if let Ok(chart) = HeatmapChart::<BinaryColor>::builder().ramp(ramp).build() {
                let vp = dash.get_viewport(GridPosition::new(1, 1), viewport);
                ok &= chart.draw(&h, vp, fb).is_ok();
            }
        }
    }
    ok
}

#[cfg(not(feature = "parts"))]
#[entry]
fn main() -> ! {
    static mut FB: FrameBuffer = FrameBuffer {
        bits: [0; W * H / 8],
    };
    // `#[entry]` turns the `static mut` into a `&'static mut` owned by `main`.
    let fb: &mut FrameBuffer = FB;
    let viewport = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));

    hprintln!(
        "embedded-charts stack usage (remaining chart types) on QEMU mps2-an505, {}x{} 1bpp",
        W,
        H
    );
    hprintln!(
        "sizes series256={} stacked256={} gauge={} scatter={} curve={} heatmap={} boxplot={} errorbar={}",
        core::mem::size_of::<Series>(),
        core::mem::size_of::<StackedData<Point2D, 256>>(),
        core::mem::size_of::<GaugeChart<BinaryColor>>(),
        core::mem::size_of::<ScatterChart<BinaryColor>>(),
        core::mem::size_of::<CurveChart<BinaryColor>>(),
        core::mem::size_of::<HeatmapChart<BinaryColor>>(),
        core::mem::size_of::<BoxPlotChart<BinaryColor>>(),
        core::mem::size_of::<ErrorBarRenderer<BinaryColor>>(),
    );

    measure("gauge", fb, |fb| draw_gauge(fb, viewport));
    measure("scatter32", fb, |fb| draw_scatter(fb, viewport));
    measure("stackedbar3x6", fb, |fb| draw_stacked_bars(fb, viewport));
    measure("stackedline3x16", fb, |fb| draw_stacked_lines(fb, viewport));
    measure("curve16", fb, |fb| draw_curve(fb, viewport));
    measure("heatmap8x4", fb, |fb| draw_heatmap(fb, viewport));
    measure("boxplot5", fb, |fb| draw_boxplot(fb, viewport));
    measure("errorbars8", fb, |fb| draw_error_bars(fb, viewport));
    measure("legendaxesgrid", fb, |fb| {
        draw_legend_axes_grid(fb, viewport)
    });
    measure("dashboard2x2", fb, |fb| draw_dashboard(fb, viewport));

    hprintln!("DONE");
    debug::exit(debug::EXIT_SUCCESS);
    loop {
        cortex_m::asm::nop();
    }
}

/// The `draw_legend_axes_grid` chart with only some of its parts, one
/// specialised function per scenario. Built only with `--features parts`:
/// sharing one `LineChart::draw` between these scenarios and the combined one
/// changes how LTO inlines it, which would move the numbers of the existing
/// scenarios, so the part scenarios run in a separate firmware image.
#[cfg(feature = "parts")]
#[inline(never)]
fn draw_line_parts<const LEGEND: bool, const AXES: bool, const GRID: bool>(
    fb: &mut FrameBuffer,
    viewport: Rectangle,
) -> bool {
    // The chart is built in its own block so the grid, axis and builder
    // temporaries are dropped before the draw call, the data in a block of
    // its own so it is dropped before the legend is built, and the legend in
    // a block of its own so it does not share the frame with the chart.
    let chart = {
        let mut builder = LineChart::builder().line_color(BinaryColor::On);
        if GRID {
            builder = builder.with_grid(
                GridSystem::<BinaryColor>::builder()
                    .horizontal_linear(GridSpacing::Pixels(16))
                    .vertical_linear(GridSpacing::Pixels(16))
                    .build(),
            );
        }
        if AXES {
            builder = builder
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
                ));
        }
        match builder.build() {
            Ok(c) => c,
            Err(_) => return false,
        }
    };
    let mut ok = {
        let mut data = Series::new();
        fill(&mut data, 32);
        chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok()
    };
    if LEGEND {
        ok &= {
            let mut legend = DefaultLegend::<BinaryColor>::new(LegendPosition::TopRight);
            let mut ok = true;
            for label in ["a", "b", "c"] {
                ok &= legend
                    .add_entry(
                        label,
                        LegendEntryType::Line {
                            color: BinaryColor::On,
                            width: 1,
                            pattern: LinePattern::Solid,
                            marker: None,
                        },
                    )
                    .is_ok();
            }
            let renderer = DefaultLegendRenderer::<BinaryColor>::new();
            ok & renderer.render(&legend, viewport, fb).is_ok()
        };
    }
    ok
}

#[cfg(feature = "parts")]
#[entry]
fn main() -> ! {
    static mut FB: FrameBuffer = FrameBuffer {
        bits: [0; W * H / 8],
    };
    let fb: &mut FrameBuffer = FB;
    let viewport = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));

    hprintln!("embedded-charts stack usage (legend/axes/grid parts) on QEMU mps2-an505");
    hprintln!("sizes series256={}", core::mem::size_of::<Series>());

    measure("partsplain", fb, |fb| {
        draw_line_parts::<false, false, false>(fb, viewport)
    });
    measure("legendonly", fb, |fb| {
        draw_line_parts::<true, false, false>(fb, viewport)
    });
    measure("axesonly", fb, |fb| {
        draw_line_parts::<false, true, false>(fb, viewport)
    });
    measure("gridonly", fb, |fb| {
        draw_line_parts::<false, false, true>(fb, viewport)
    });
    measure("partsall", fb, |fb| {
        draw_line_parts::<true, true, true>(fb, viewport)
    });

    hprintln!("DONE");
    debug::exit(debug::EXIT_SUCCESS);
    loop {
        cortex_m::asm::nop();
    }
}
