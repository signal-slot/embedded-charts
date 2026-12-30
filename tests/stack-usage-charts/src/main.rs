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
// Every `solo` image uses only its own scenario's part of this file.
#![cfg_attr(feature = "solo", allow(dead_code, unused_imports))]
#![no_main]

use core::hint::black_box;
use cortex_m_rt::{entry, exception};
use cortex_m_semihosting::{debug, hprintln};
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
#[cfg(feature = "solo")]
use embedded_charts::dashboard::PanelTarget;
#[cfg(not(feature = "parts"))]
use embedded_charts::dashboard::{GridPosition, SimpleDashboard};
use embedded_charts::grid::{GridSpacing, GridSystem};
#[cfg(feature = "solo")]
use embedded_charts::legend::{
    types::StandardLegendEntry, Legend, LegendBuilder, StandardLegend, StandardLegendBuilder,
    StandardLegendRenderer,
};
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

#[cfg(not(any(feature = "parts", feature = "solo")))]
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

#[cfg(not(any(feature = "parts", feature = "solo")))]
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
#[cfg(not(any(feature = "parts", feature = "solo")))]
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

#[cfg(not(any(feature = "parts", feature = "solo")))]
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

#[cfg(not(any(feature = "parts", feature = "solo")))]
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

/// Generic so that the `panel` images draw the same chart through a
/// `PanelTarget`.
#[cfg(not(feature = "parts"))]
#[inline(never)]
fn draw_curve<D: DrawTarget<Color = BinaryColor>>(fb: &mut D, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    fill(&mut data, 16);
    match CurveChart::builder().line_color(BinaryColor::On).build() {
        Ok(chart) => run(chart.draw(black_box(&data), chart.config(), viewport, fb)),
        Err(_) => false,
    }
}

#[cfg(not(any(feature = "parts", feature = "solo")))]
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

#[cfg(not(any(feature = "parts", feature = "solo")))]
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

#[cfg(not(any(feature = "parts", feature = "solo")))]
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

#[cfg(not(any(feature = "parts", feature = "solo")))]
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
fn draw_dashboard<D: DrawTarget<Color = BinaryColor>>(fb: &mut D, viewport: Rectangle) -> bool {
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

#[cfg(not(any(feature = "parts", feature = "solo")))]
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
            // Two whole chains, so the source of the `gridonly` build is as it
            // was: a const-generic `if` around `dashed()`, false for it, moved
            // its peak by 720 B on rustc 1.101.0.
            #[cfg(not(feature = "griddashed"))]
            {
                builder = builder.with_grid(
                    GridSystem::<BinaryColor>::builder()
                        .horizontal_linear(GridSpacing::Pixels(16))
                        .vertical_linear(GridSpacing::Pixels(16))
                        .build(),
                );
            }
            #[cfg(feature = "griddashed")]
            {
                builder = builder.with_grid(
                    GridSystem::<BinaryColor>::builder()
                        .horizontal_linear(GridSpacing::Pixels(16))
                        .vertical_linear(GridSpacing::Pixels(16))
                        .dashed()
                        .build(),
                );
            }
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
    // The script keeps only this row of the `griddashed` image.
    let gridonly = if cfg!(feature = "griddashed") {
        "griddashed"
    } else {
        "gridonly"
    };
    measure(gridonly, fb, |fb| {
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

/// Linear axes over the range of `fill(_, 32)`, as in `legendaxesgrid`.
#[cfg(feature = "solo")]
fn axes() -> (LinearAxis<f32, BinaryColor>, LinearAxis<f32, BinaryColor>) {
    (
        LinearAxis::new(0.0, 32.0, AxisOrientation::Horizontal, AxisPosition::Bottom),
        LinearAxis::new(0.0, 40.0, AxisOrientation::Vertical, AxisPosition::Left),
    )
}

/// A tick-based grid, or one with a line every 8 (x) and 10 (y) data units.
#[cfg(feature = "solo")]
fn grid<const TICKS: bool>() -> GridSystem<BinaryColor> {
    let builder = GridSystem::<BinaryColor>::builder();
    if TICKS {
        builder
            .horizontal_tick_based_f32()
            .vertical_tick_based_f32()
            .build()
    } else {
        builder
            .horizontal_linear(GridSpacing::DataUnits(10.0))
            .vertical_linear(GridSpacing::DataUnits(8.0))
            .build()
    }
}

/// The `legendaxesgrid` chart without its legend, with another kind of grid.
#[cfg(feature = "solo")]
#[inline(never)]
fn draw_line_grid<const TICKS: bool>(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    // The chart is built in its own block so the grid, axis and builder
    // temporaries are dropped before the draw call.
    let chart = {
        let (x_axis, y_axis) = axes();
        match LineChart::builder()
            .line_color(BinaryColor::On)
            .with_grid(grid::<TICKS>())
            .with_x_axis(x_axis)
            .with_y_axis(y_axis)
            .build()
        {
            Ok(c) => c,
            Err(_) => return false,
        }
    };
    let mut data = Series::new();
    fill(&mut data, 32);
    chart
        .draw(black_box(&data), chart.config(), viewport, fb)
        .is_ok()
}

/// The `scatter32` chart with axes and a tick-based grid.
#[cfg(feature = "solo")]
#[inline(never)]
fn draw_scatter_tick_grid(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let chart = {
        let (x_axis, y_axis) = axes();
        match ScatterChart::builder()
            .point_color(BinaryColor::On)
            .point_size(3)
            .with_grid(grid::<true>())
            .with_x_axis(x_axis)
            .with_y_axis(y_axis)
            .build()
        {
            Ok(c) => c,
            Err(_) => return false,
        }
    };
    let mut data = Series::new();
    fill(&mut data, 32);
    chart
        .draw(black_box(&data), chart.config(), viewport, fb)
        .is_ok()
}

/// The layers of `stacked_data`, filled in place instead of returned by value.
/// Not inlined, so that the series each layer is built in is gone afterwards.
#[cfg(feature = "solo")]
#[inline(never)]
fn fill_stacked(stacked: &mut StackedData<Point2D, 256>, n: u8) {
    for layer in 0..3u8 {
        let mut s = Series::new();
        for i in 0..n {
            let y = f32::from((i * 5 + layer * 3) % 11) + 2.0;
            let _ = s.push(Point2D::new(f32::from(i), y));
        }
        let _ = stacked.add_layer(s, "s", Rgb565::new(31, 63, 31));
    }
}

#[cfg(feature = "solo")]
#[inline(never)]
fn build_stacked_bars() -> ChartResult<AnimatedStackedBarChart<BinaryColor>> {
    AnimatedStackedBarChart::builder()
        .bar_width(StackedBarWidth::Fixed(12))
        .spacing(4)
        .build()
}

#[cfg(feature = "solo")]
#[inline(never)]
fn build_stacked_lines() -> ChartResult<AnimatedStackedLineChart<BinaryColor>> {
    AnimatedStackedLineChart::builder().build()
}

/// Draws a stacked chart that is kept in memory next to its data, and prints
/// the peak from the draw call on: the data, the chart and what drawing needs
/// below them. Filling the data and building the chart need more stack than
/// drawing, so in one number they could hide a change of the drawing code;
/// their peak is printed on a `setup` line of its own.
#[cfg(feature = "solo")]
#[inline(never)]
fn measure_stacked<T>(
    name: &str,
    fb: &mut FrameBuffer,
    viewport: Rectangle,
    n: u8,
    build: fn() -> ChartResult<T>,
) where
    T: Chart<BinaryColor, Data = StackedData<Point2D, 256>, Config = ChartConfig<BinaryColor>>,
{
    fb.clear();
    paint_stack();
    let top = cortex_m::register::msp::read();
    let (ok, setup, stack) = draw_stacked(black_box(fb), viewport, n, build, top);
    hprintln!("setup {} stack={}", name, setup);
    hprintln!(
        "{} ok={} stack={} fnv={:08x} lit={}",
        name,
        ok,
        stack,
        fb.fnv(),
        fb.lit()
    );
}

#[cfg(feature = "solo")]
#[inline(never)]
fn draw_stacked<T>(
    fb: &mut FrameBuffer,
    viewport: Rectangle,
    n: u8,
    build: fn() -> ChartResult<T>,
    top: u32,
) -> (bool, u32, u32)
where
    T: Chart<BinaryColor, Data = StackedData<Point2D, 256>, Config = ChartConfig<BinaryColor>>,
{
    let config = ChartConfig::<BinaryColor>::default();
    let mut data = StackedData::new();
    fill_stacked(&mut data, n);
    let chart = build();
    let setup = stack_used(top);
    paint_stack();
    // `black_box` on the reference keeps the whole chart value in memory.
    let ok = match black_box(&chart) {
        Ok(chart) => chart.draw(black_box(&data), &config, viewport, fb).is_ok(),
        Err(_) => false,
    };
    (ok, setup, stack_used(top))
}

/// A 3-entry legend from `StandardLegendBuilder`, rendered without a chart.
#[cfg(feature = "solo")]
#[inline(never)]
fn draw_legend_builder(fb: &mut FrameBuffer, viewport: Rectangle) -> ChartResult<()> {
    let legend = StandardLegendBuilder::<BinaryColor>::new()
        .position(LegendPosition::TopRight)
        .add_line_entry("a", BinaryColor::On)?
        .add_line_entry("b", BinaryColor::On)?
        .add_line_entry("c", BinaryColor::On)?
        .build()?;
    StandardLegendRenderer::new().render(black_box(&legend), viewport, fb)
}

/// The legend of `draw_legend_builder`, made with `StandardLegend::new` and
/// `add_entry`.
#[cfg(feature = "solo")]
#[inline(never)]
fn draw_legend_new(fb: &mut FrameBuffer, viewport: Rectangle) -> ChartResult<()> {
    let mut legend = StandardLegend::<BinaryColor>::new(LegendPosition::TopRight);
    for label in ["a", "b", "c"] {
        let entry_type = LegendEntryType::Line {
            color: BinaryColor::On,
            width: 2,
            pattern: LinePattern::Solid,
            marker: None,
        };
        legend.add_entry(StandardLegendEntry::new(label, entry_type)?)?;
    }
    StandardLegendRenderer::new().render(black_box(&legend), viewport, fb)
}

/// A gauge with the maximum of 8 threshold zones, the defaults removed.
#[cfg(feature = "solo")]
#[inline(never)]
fn draw_gauge_zones8(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let (on, off) = (BinaryColor::On, BinaryColor::Off);
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    let _ = data.push(Point2D::new(0.0, 65.0));
    match GaugeChart::builder()
        .value_range(0.0, 100.0)
        .radius(28)
        .clear_threshold_zones()
        .add_threshold_zone(0.0, 12.0, on)
        .add_threshold_zone(12.0, 25.0, off)
        .add_threshold_zone(25.0, 37.0, on)
        .add_threshold_zone(37.0, 50.0, off)
        .add_threshold_zone(50.0, 62.0, on)
        .add_threshold_zone(62.0, 75.0, off)
        .add_threshold_zone(75.0, 87.0, on)
        .add_threshold_zone(87.0, 100.0, off)
        .build()
    {
        Ok(chart) => chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok(),
        Err(_) => false,
    }
}

/// The longest curve (128 points, 255 interpolated) with area, markers, axes
/// and grid.
#[cfg(feature = "solo")]
#[inline(never)]
fn draw_curve_max(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    for i in 0..128u16 {
        let x = f32::from(i);
        let _ = data.push(Point2D::new(x, f32::from((i * 7) % 23) + x * 0.5));
    }
    let (x_axis, y_axis) = axes();
    match CurveChart::builder()
        .line_color(BinaryColor::On)
        .subdivisions(2)
        .fill_area(BinaryColor::On)
        .with_markers(MarkerStyle {
            shape: MarkerShape::Circle,
            size: 5,
            color: BinaryColor::On,
            visible: true,
        })
        .line_width(3)
        .with_x_axis(x_axis)
        .with_y_axis(y_axis)
        .with_grid(
            GridSystem::<BinaryColor>::builder()
                .horizontal_linear(GridSpacing::Pixels(16))
                .vertical_linear(GridSpacing::Pixels(16))
                .build(),
        )
        .build()
    {
        Ok(chart) => chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok(),
        Err(_) => false,
    }
}

/// Error bars in x and y without a chart, whose stack would hide theirs.
#[cfg(feature = "solo")]
#[inline(never)]
fn draw_error_bars_only(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = ErrorBarData::<16>::new();
    for i in 0..8u8 {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        let error = ErrorValue::symmetric(2.0).with_x(0.4);
        let _ = data.push(ErrorPoint::new(Point2D::new(x, y), error));
    }
    ErrorBarRenderer::<BinaryColor>::builder()
        .color(BinaryColor::On)
        .build()
        .draw(black_box(&data), viewport, fb)
        .is_ok()
}

// `legendbuilder16` and `compactbuilder8` show what long builder chains cost:
// each `add_*_entry(..)?` of a chain can leave another copy of the builder in
// the caller's frame. Adding the entries in place to a `StandardLegend::new`
// or `CompactLegend::new` value avoids it.

/// `draw_legend_builder` with the maximum of 16 entries.
#[cfg(feature = "solo")]
#[inline(never)]
fn draw_legend_builder16(fb: &mut FrameBuffer, viewport: Rectangle) -> ChartResult<()> {
    let on = BinaryColor::On;
    let legend = StandardLegendBuilder::<BinaryColor>::new()
        .position(LegendPosition::TopRight)
        .add_line_entry("a", on)?
        .add_line_entry("b", on)?
        .add_line_entry("c", on)?
        .add_line_entry("d", on)?
        .add_line_entry("e", on)?
        .add_line_entry("f", on)?
        .add_line_entry("g", on)?
        .add_line_entry("h", on)?
        .add_line_entry("i", on)?
        .add_line_entry("j", on)?
        .add_line_entry("k", on)?
        .add_line_entry("l", on)?
        .add_line_entry("m", on)?
        .add_line_entry("n", on)?
        .add_line_entry("o", on)?
        .add_line_entry("p", on)?
        .build()?;
    StandardLegendRenderer::new().render(black_box(&legend), viewport, fb)
}

/// A `CompactLegend` with the maximum of 8 entries from its builder. It has no
/// renderer: its size is computed and its symbols are drawn one by one.
#[cfg(feature = "solo")]
#[inline(never)]
fn draw_compact_builder8(fb: &mut FrameBuffer, viewport: Rectangle) -> ChartResult<()> {
    use embedded_charts::legend::{CompactLegendBuilder, LegendEntry, SymbolStyle};
    let on = BinaryColor::On;
    let legend = CompactLegendBuilder::<BinaryColor>::new()
        .position(LegendPosition::TopRight)
        .add_simple_entry("a", on)?
        .add_simple_entry("b", on)?
        .add_simple_entry("c", on)?
        .add_simple_entry("d", on)?
        .add_simple_entry("e", on)?
        .add_simple_entry("f", on)?
        .add_simple_entry("g", on)?
        .add_simple_entry("h", on)?
        .build()?;
    let legend = black_box(&legend);
    black_box(legend.calculate_size());
    for (i, entry) in legend.entries().iter().enumerate() {
        let at = viewport.top_left + Point::new((i % 6) as i32 * 20, (i / 6) as i32 * 20);
        let bounds = Rectangle::new(at, Size::new(18, 18));
        entry.render_symbol(bounds, &SymbolStyle::default(), fb)?;
    }
    Ok(())
}

/// A line chart in one dashboard panel, with a custom `GridBuilder` grid of
/// the maximum of 64 lines each way.
#[cfg(feature = "solo")]
#[inline(never)]
fn draw_panel_custom_grid(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    use embedded_charts::dashboard::{GridPosition, SimpleDashboard};
    let mut lines = [0i32; 64];
    for (i, line) in lines.iter_mut().enumerate() {
        *line = i as i32 * 2;
    }
    let chart = {
        let grid = GridSystem::<BinaryColor>::builder()
            .horizontal_custom(&lines)
            .vertical_custom(&lines)
            .build();
        match LineChart::builder()
            .line_color(BinaryColor::On)
            .with_grid(grid)
            .build()
        {
            Ok(c) => c,
            Err(_) => return false,
        }
    };
    let mut data = Series::new();
    fill(&mut data, 16);
    let panel = SimpleDashboard::new(2, 2, 2).get_viewport(GridPosition::new(0, 0), viewport);
    chart
        .draw(black_box(&data), chart.config(), panel, fb)
        .is_ok()
}

/// A plain line chart of 32 points, the data of `partsplain`: no axes, legend
/// or grid.
#[cfg(feature = "solo")]
#[inline(never)]
fn draw_line<D: DrawTarget<Color = BinaryColor>>(fb: &mut D, viewport: Rectangle) -> bool {
    let chart = match LineChart::builder().line_color(BinaryColor::On).build() {
        Ok(c) => c,
        Err(_) => return false,
    };
    let mut data = Series::new();
    fill(&mut data, 32);
    chart
        .draw(black_box(&data), chart.config(), viewport, fb)
        .is_ok()
}

// The `*panel` scenarios draw what their direct counterparts draw, into the
// same frame buffer, through a `PanelTarget`. The counterparts `line32`,
// `curve16own` and `dashboard2x2own` are built the same way, one per image, so
// that a pair differs by the wrapper only and not by how LTO treats the image.

#[cfg(feature = "solo")]
#[inline(never)]
fn draw_line_panel(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut panel = PanelTarget::new(fb);
    let ok = draw_line(&mut panel, viewport);
    ok & panel.finish().is_ok()
}

#[cfg(feature = "solo")]
#[inline(never)]
fn draw_curve_panel(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut panel = PanelTarget::new(fb);
    let ok = draw_curve(&mut panel, viewport);
    ok & panel.finish().is_ok()
}

/// One `PanelTarget` around the whole display, used for all four quadrants.
#[cfg(feature = "solo")]
#[inline(never)]
fn draw_dashboard_panel(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut panel = PanelTarget::new(fb);
    let ok = draw_dashboard(&mut panel, viewport);
    ok & panel.finish().is_ok()
}

/// One scenario per image. In a shared image LTO inlines the common chart code
/// differently, which adds up to 1984 bytes to the grid scenarios (stable).
#[cfg(feature = "solo")]
#[entry]
fn main() -> ! {
    static mut FB: FrameBuffer = FrameBuffer {
        bits: [0; W * H / 8],
    };
    let fb: &mut FrameBuffer = FB;
    let viewport = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));

    #[cfg(feature = "linetickgrid")]
    measure("linetickgrid", fb, |fb| {
        draw_line_grid::<true>(fb, viewport)
    });
    #[cfg(feature = "linedatagrid")]
    measure("linedatagrid", fb, |fb| {
        draw_line_grid::<false>(fb, viewport)
    });
    #[cfg(feature = "scattertickgrid")]
    measure("scattertickgrid", fb, |fb| {
        draw_scatter_tick_grid(fb, viewport)
    });
    #[cfg(feature = "stackedbarinplace")]
    measure_stacked("stackedbarinplace", fb, viewport, 6, build_stacked_bars);
    #[cfg(feature = "stackedlineinplace")]
    measure_stacked("stackedlineinplace", fb, viewport, 16, build_stacked_lines);
    #[cfg(feature = "legendbuilder")]
    measure("legendbuilder", fb, |fb| {
        draw_legend_builder(fb, viewport).is_ok()
    });
    #[cfg(feature = "legendnew")]
    measure("legendnew", fb, |fb| draw_legend_new(fb, viewport).is_ok());
    #[cfg(feature = "gaugezones8")]
    measure("gaugezones8", fb, |fb| draw_gauge_zones8(fb, viewport));
    #[cfg(feature = "curvemax")]
    measure("curvemax", fb, |fb| draw_curve_max(fb, viewport));
    #[cfg(feature = "errorbarsonly")]
    measure("errorbarsonly", fb, |fb| draw_error_bars_only(fb, viewport));
    #[cfg(feature = "legendbuilder16")]
    measure("legendbuilder16", fb, |fb| {
        draw_legend_builder16(fb, viewport).is_ok()
    });
    #[cfg(feature = "compactbuilder8")]
    measure("compactbuilder8", fb, |fb| {
        draw_compact_builder8(fb, viewport).is_ok()
    });
    #[cfg(feature = "panelcustomgrid")]
    measure("panelcustomgrid", fb, |fb| {
        draw_panel_custom_grid(fb, viewport)
    });
    #[cfg(feature = "line32")]
    measure("line32", fb, |fb| draw_line(fb, viewport));
    #[cfg(feature = "line32panel")]
    measure("line32panel", fb, |fb| draw_line_panel(fb, viewport));
    #[cfg(feature = "curve16own")]
    measure("curve16own", fb, |fb| draw_curve(fb, viewport));
    #[cfg(feature = "curve16panel")]
    measure("curve16panel", fb, |fb| draw_curve_panel(fb, viewport));
    #[cfg(feature = "dashboard2x2own")]
    measure("dashboard2x2own", fb, |fb| draw_dashboard(fb, viewport));
    #[cfg(feature = "dashboard2x2panel")]
    measure("dashboard2x2panel", fb, |fb| {
        draw_dashboard_panel(fb, viewport)
    });

    hprintln!("DONE");
    debug::exit(debug::EXIT_SUCCESS);
    loop {
        cortex_m::asm::nop();
    }
}
