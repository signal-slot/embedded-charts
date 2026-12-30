//! Cortex-M instructions needed to draw one frame of each chart type.
//!
//! QEMU runs with `-icount shift=0`, so every instruction advances the
//! emulated clock by 1 ns. SysTick runs from the 20 MHz core clock of
//! `mps2-an505` and therefore ticks once per 50 instructions; the ARMv6-M
//! build runs on `mps2-an385`, 25 MHz and 40 instructions. It is read just
//! before and just after the draw call. A loop of known length checks that
//! factor on every run.
//!
//! The scenes take their data and builders from
//! `tests/stack-usage-charts/src/main.rs`. They draw into a target that only
//! counts calls, so the numbers hold no frame buffer or bus work.
//!
//! `scripts/instr_count.sh` builds this, runs it and prints a table. Output:
//!
//! ```text
//! <name> ok=<bool> instr=<n> fills=<n> pixels=<n>
//! ```
//!
//! Every scene is an image of its own, built with the cargo feature of its
//! name: in a shared image LTO inlines the common chart code differently, so
//! that one row would depend on which other scenes are compiled in.
#![no_std]
// Every image uses only its own scene's part of this file.
#![allow(dead_code, unused_imports)]
#![no_main]

use core::hint::black_box;
use cortex_m::peripheral::{syst::SystClkSource, SYST};
use cortex_m_rt::{entry, exception};
use cortex_m_semihosting::{debug, hprintln};
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::dashboard::{GridPosition, SimpleDashboard};
use embedded_charts::grid::{GridSpacing, GridSystem};
use embedded_charts::legend::{
    types::StandardLegendEntry, DefaultLegend, DefaultLegendRenderer, Legend, LegendEntryType,
    LegendPosition, LegendRenderer, StandardLegend, StandardLegendRenderer,
};
use embedded_charts::prelude::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};

const W: u32 = 128;
const H: u32 = 64;

/// 1 GHz of instructions (`shift=0`) over the SysTick clock: 20 MHz on
/// `mps2-an505`, 25 MHz on `mps2-an385`, where the ARMv6-M build runs.
const INSTR_PER_TICK: u32 = if cfg!(armv6m) { 40 } else { 50 };
/// Largest difference accepted between two counts of the same thing.
const TOLERANCE: u32 = 2 * INSTR_PER_TICK;
const SYST_MAX: u32 = 0x00FF_FFFF;
/// Iterations of the calibration loop, two instructions each.
const CALIBRATION_LOOPS: u32 = 1_000_000;

fn fail() -> ! {
    debug::exit(debug::EXIT_FAILURE);
    loop {
        cortex_m::asm::nop();
    }
}

#[exception]
unsafe fn HardFault(ef: &cortex_m_rt::ExceptionFrame) -> ! {
    hprintln!("HARDFAULT pc={:08x} lr={:08x}", ef.pc(), ef.lr());
    fail()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    hprintln!("PANIC");
    fail()
}

/// A draw target that only counts what it is given. The sinks are not inlined
/// and pass their arguments to `black_box`, so the work that produces them
/// cannot be optimised away.
#[derive(Default)]
struct Counter {
    fills: u32,
    pixels: u32,
}

impl Counter {
    #[inline(never)]
    fn pixel(&mut self, pixel: Pixel<BinaryColor>) {
        black_box(pixel);
        self.pixels += 1;
    }

    #[inline(never)]
    fn solid(&mut self, area: &Rectangle, color: BinaryColor) {
        black_box((area, color));
        self.fills += 1;
    }

    #[inline(never)]
    fn contiguous(&mut self, area: &Rectangle) {
        black_box(area);
        self.fills += 1;
    }
}

impl OriginDimensions for Counter {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for Counter {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for pixel in pixels {
            self.pixel(pixel);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        self.solid(area, color);
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Self::Color>,
    {
        self.contiguous(area);
        // A display reads every colour, so producing them is part of the draw.
        for color in colors {
            black_box(color);
        }
        Ok(())
    }
}

/// Instructions that `f` takes, to the nearest SysTick tick, and its result.
/// Fails the run if the 24-bit counter wrapped.
#[inline(never)]
fn count<R>(f: impl FnOnce() -> R) -> (u32, R) {
    // Writing any value clears the counter and COUNTFLAG; the reload value is
    // loaded on the next tick.
    // SAFETY: nothing else uses SysTick, and its interrupt is off.
    unsafe { (*SYST::PTR).cvr.write(0) };
    while SYST::get_current() == 0 {}
    let start = SYST::get_current();
    let result = f();
    let end = SYST::get_current();
    // COUNTFLAG: the counter reached zero since it was cleared.
    // SAFETY: as above.
    if unsafe { (*SYST::PTR).csr.read() } & (1 << 16) != 0 {
        hprintln!("WRAP: a measurement does not fit the 24-bit SysTick counter");
        fail();
    }
    (((start - end) & SYST_MAX) * INSTR_PER_TICK, result)
}

/// Counts a loop of known length and fails the run if the count is off.
fn calibrate() {
    // `scripts/instr_count.sh --calibration-expect` sets this to show that a
    // wrong value fails the run.
    let expected: u32 = match option_env!("INSTR_COUNT_CALIBRATION_EXPECT") {
        Some(v) => match v.parse() {
            Ok(v) => v,
            Err(_) => fail(),
        },
        None => 2 * CALIBRATION_LOOPS,
    };
    let (measured, ()) = count(|| {
        // SAFETY: only counts a register down to zero.
        unsafe {
            core::arch::asm!(
                "1:",
                "subs {n}, {n}, #1",
                "bne 1b",
                n = inout(reg) CALIBRATION_LOOPS => _,
                options(nomem, nostack),
            );
        }
    });
    let ok = measured.abs_diff(expected) <= TOLERANCE;
    hprintln!(
        "calibration: ok={} instr={} expected={}",
        ok,
        measured,
        expected
    );
    if !ok {
        fail();
    }
}

/// Counts one frame of a scene, twice, and prints its row.
#[inline(never)]
fn measure(name: &str, mut draw: impl FnMut(&mut Counter) -> bool) {
    let mut first = Counter::default();
    let (a, ok_a) = count(|| draw(black_box(&mut first)));
    let mut second = Counter::default();
    let (b, ok_b) = count(|| draw(black_box(&mut second)));
    if a.abs_diff(b) > TOLERANCE {
        hprintln!("UNSTABLE {} first={} second={}", name, a, b);
        fail();
    }
    hprintln!(
        "{} ok={} instr={} fills={} pixels={}",
        name,
        ok_a && ok_b,
        a,
        first.fills,
        first.pixels
    );
}

/// For a scene whose chart or data could not be built.
fn not_built(name: &str) {
    hprintln!("{} ok=false instr=0 fills=0 pixels=0", name);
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

/// The gauge with its three default zones, and with `EXTRA` three more.
#[inline(never)]
fn gauge<const EXTRA: bool>(name: &str, viewport: Rectangle) {
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    let _ = data.push(Point2D::new(0.0, 65.0));
    let mut builder = GaugeChart::builder()
        .gauge_type(GaugeType::Semicircle)
        .value_range(0.0, 100.0)
        .radius(28);
    if EXTRA {
        builder = builder
            .add_threshold_zone(0.0, 50.0, BinaryColor::On)
            .add_threshold_zone(50.0, 80.0, BinaryColor::On)
            .add_threshold_zone(80.0, 100.0, BinaryColor::On);
    }
    let Ok(chart) = builder.build() else {
        return not_built(name);
    };
    let chart = black_box(&chart);
    measure(name, |t| {
        chart
            .draw(black_box(&data), chart.config(), viewport, t)
            .is_ok()
    });
}

#[inline(never)]
fn scatter(name: &str, viewport: Rectangle) {
    let mut data = Series::new();
    fill(&mut data, 32);
    let Ok(chart) = ScatterChart::builder()
        .point_color(BinaryColor::On)
        .point_size(3)
        .build()
    else {
        return not_built(name);
    };
    let chart = black_box(&chart);
    measure(name, |t| {
        chart
            .draw(black_box(&data), chart.config(), viewport, t)
            .is_ok()
    });
}

/// Three layers of `n` points each.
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

#[inline(never)]
fn stacked_bars(name: &str, viewport: Rectangle) {
    let data = stacked_data(6);
    let Ok(chart) = AnimatedStackedBarChart::<BinaryColor>::builder()
        .bar_width(StackedBarWidth::Fixed(12))
        .spacing(4)
        .build()
    else {
        return not_built(name);
    };
    let chart = black_box(&chart);
    let config = ChartConfig::<BinaryColor>::default();
    measure(name, |t| {
        chart
            .draw(black_box(&data), black_box(&config), viewport, t)
            .is_ok()
    });
}

#[inline(never)]
fn stacked_lines(name: &str, viewport: Rectangle) {
    let data = stacked_data(16);
    let Ok(chart) = AnimatedStackedLineChart::<BinaryColor>::builder().build() else {
        return not_built(name);
    };
    let chart = black_box(&chart);
    let config = ChartConfig::<BinaryColor>::default();
    measure(name, |t| {
        chart
            .draw(black_box(&data), black_box(&config), viewport, t)
            .is_ok()
    });
}

#[inline(never)]
fn curve(name: &str, viewport: Rectangle) {
    let mut data = Series::new();
    fill(&mut data, 16);
    let Ok(chart) = CurveChart::builder().line_color(BinaryColor::On).build() else {
        return not_built(name);
    };
    let chart = black_box(&chart);
    measure(name, |t| {
        chart
            .draw(black_box(&data), chart.config(), viewport, t)
            .is_ok()
    });
}

#[inline(never)]
fn heatmap(name: &str, viewport: Rectangle) {
    let mut data = HeatmapData::<8, 4>::new();
    for r in 0..4 {
        for c in 0..8 {
            let _ = data.set(c, r, (c * 4 + r * 3) as f32);
        }
    }
    let Ok(ramp) = ColorRamp::<BinaryColor, 8>::from_colors(&[BinaryColor::Off, BinaryColor::On])
    else {
        return not_built(name);
    };
    let Ok(chart) = HeatmapChart::<BinaryColor>::builder().ramp(ramp).build() else {
        return not_built(name);
    };
    let chart = black_box(&chart);
    measure(name, |t| chart.draw(black_box(&data), viewport, t).is_ok());
}

#[inline(never)]
fn boxplot(name: &str, viewport: Rectangle) {
    let mut data = BoxPlotData::<8>::new();
    for i in 0..5u8 {
        let b = f32::from(i) * 3.0;
        if let Ok(s) = BoxPlotStats::new(b, b + 4.0, b + 6.0, b + 9.0, b + 14.0) {
            let _ = data.push(s);
        }
    }
    let Ok(chart) = BoxPlotChart::<BinaryColor>::builder()
        .box_color(BinaryColor::On)
        .median_color(BinaryColor::On)
        .whisker_color(BinaryColor::On)
        .build()
    else {
        return not_built(name);
    };
    let chart = black_box(&chart);
    measure(name, |t| chart.draw(black_box(&data), viewport, t).is_ok());
}

/// The error bars alone, without the line chart of the stack scenario.
#[inline(never)]
fn error_bars(name: &str, viewport: Rectangle) {
    let mut series = Series::new();
    fill(&mut series, 8);
    let mut data = ErrorBarData::<16>::new();
    for p in series.iter() {
        let _ = data.push(ErrorPoint::new(p, ErrorValue::symmetric(2.0)));
    }
    let Ok(bounds) = data.bounds() else {
        return not_built(name);
    };
    let renderer = ErrorBarRenderer::<BinaryColor>::builder()
        .color(BinaryColor::On)
        .build();
    let renderer = black_box(&renderer);
    measure(name, |t| {
        renderer
            .draw_with_bounds(black_box(&data), viewport, black_box(&bounds), t)
            .is_ok()
    });
}

/// The legend of the `legendaxesgrid` scenario: three line entries, top right.
fn three_entries() -> Option<DefaultLegend<BinaryColor>> {
    let mut legend = DefaultLegend::<BinaryColor>::new(LegendPosition::TopRight);
    for label in ["a", "b", "c"] {
        legend
            .add_entry(
                label,
                LegendEntryType::Line {
                    color: BinaryColor::On,
                    width: 1,
                    pattern: LinePattern::Solid,
                    marker: None,
                },
            )
            .ok()?;
    }
    Some(legend)
}

/// The `legendnew` scenario of the stack harness: a `StandardLegend` with three
/// line entries, rendered without a chart.
#[inline(never)]
fn legend(name: &str, viewport: Rectangle) {
    let mut legend = StandardLegend::<BinaryColor>::new(LegendPosition::TopRight);
    for label in ["a", "b", "c"] {
        let entry_type = LegendEntryType::Line {
            color: BinaryColor::On,
            width: 2,
            pattern: LinePattern::Solid,
            marker: None,
        };
        let Ok(entry) = StandardLegendEntry::new(label, entry_type) else {
            return not_built(name);
        };
        if legend.add_entry(entry).is_err() {
            return not_built(name);
        }
    }
    let renderer = StandardLegendRenderer::new();
    measure(name, |t| {
        black_box(&renderer)
            .render(black_box(&legend), viewport, t)
            .is_ok()
    });
}

#[inline(never)]
fn line_axes_grid_legend(name: &str, viewport: Rectangle) {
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
    let Ok(chart) = LineChart::builder()
        .line_color(BinaryColor::On)
        .with_grid(grid)
        .with_x_axis(x_axis)
        .with_y_axis(y_axis)
        .build()
    else {
        return not_built(name);
    };
    let mut data = Series::new();
    fill(&mut data, 32);
    let Some(legend) = three_entries() else {
        return not_built(name);
    };
    let renderer = DefaultLegendRenderer::<BinaryColor>::new();
    let chart = black_box(&chart);
    measure(name, |t| {
        let drawn = chart
            .draw(black_box(&data), chart.config(), viewport, t)
            .is_ok();
        drawn
            & black_box(&renderer)
                .render(black_box(&legend), viewport, t)
                .is_ok()
    });
}

/// The four draws of the 2x2 dashboard; the charts and viewports are made
/// before the window.
#[inline(never)]
fn dashboard(name: &str, viewport: Rectangle) {
    let dash = SimpleDashboard::new(2, 2, 2);
    let at = |row, col| dash.get_viewport(GridPosition::new(row, col), viewport);
    let mut data = Series::new();
    fill(&mut data, 16);
    let mut value = StaticDataSeries::<Point2D, 1>::new();
    let _ = value.push(Point2D::new(0.0, 40.0));
    let mut cells = HeatmapData::<4, 2>::new();
    for c in 0..4 {
        let _ = cells.set(c, 0, c as f32);
        let _ = cells.set(c, 1, (3 - c) as f32);
    }
    let (Ok(line), Ok(scatter), Ok(gauge), Ok(ramp)) = (
        LineChart::builder().line_color(BinaryColor::On).build(),
        ScatterChart::builder().point_color(BinaryColor::On).build(),
        GaugeChart::builder()
            .value_range(0.0, 100.0)
            .radius(12)
            .build(),
        ColorRamp::<BinaryColor, 8>::from_colors(&[BinaryColor::Off, BinaryColor::On]),
    ) else {
        return not_built(name);
    };
    let Ok(heatmap) = HeatmapChart::<BinaryColor>::builder().ramp(ramp).build() else {
        return not_built(name);
    };
    let (line, scatter) = (black_box(&line), black_box(&scatter));
    let (gauge, heatmap) = (black_box(&gauge), black_box(&heatmap));
    let areas = black_box([at(0, 0), at(0, 1), at(1, 0), at(1, 1)]);
    measure(name, |t| {
        let mut ok = line
            .draw(black_box(&data), line.config(), areas[0], t)
            .is_ok();
        ok &= scatter
            .draw(black_box(&data), scatter.config(), areas[1], t)
            .is_ok();
        ok &= gauge
            .draw(black_box(&value), gauge.config(), areas[2], t)
            .is_ok();
        ok &= heatmap.draw(black_box(&cells), areas[3], t).is_ok();
        ok
    });
}

#[entry]
fn main() -> ! {
    let Some(mut peripherals) = cortex_m::Peripherals::take() else {
        fail()
    };
    let syst = &mut peripherals.SYST;
    syst.set_clock_source(SystClkSource::Core);
    syst.set_reload(SYST_MAX);
    syst.clear_current();
    syst.enable_counter();

    calibrate();

    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));
    #[cfg(feature = "gauge")]
    gauge::<false>("gauge", viewport);
    #[cfg(feature = "gauge3extra")]
    gauge::<true>("gauge3extra", viewport);
    #[cfg(feature = "scatter32")]
    scatter("scatter32", viewport);
    #[cfg(feature = "stackedbar3x6")]
    stacked_bars("stackedbar3x6", viewport);
    #[cfg(feature = "stackedline3x16")]
    stacked_lines("stackedline3x16", viewport);
    #[cfg(feature = "curve16")]
    curve("curve16", viewport);
    #[cfg(feature = "heatmap8x4")]
    heatmap("heatmap8x4", viewport);
    #[cfg(feature = "boxplot5")]
    boxplot("boxplot5", viewport);
    #[cfg(feature = "errorbars8")]
    error_bars("errorbars8", viewport);
    #[cfg(feature = "legend3")]
    legend("legend3", viewport);
    #[cfg(feature = "lineaxesgridlegend")]
    line_axes_grid_legend("lineaxesgridlegend", viewport);
    #[cfg(feature = "dashboard2x2")]
    dashboard("dashboard2x2", viewport);

    let _ = viewport;

    hprintln!("DONE");
    debug::exit(debug::EXIT_SUCCESS);
    loop {
        cortex_m::asm::nop();
    }
}
