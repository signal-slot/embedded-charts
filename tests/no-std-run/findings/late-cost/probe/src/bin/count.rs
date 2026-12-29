//! The operations of README.md between two marker functions, so that the plugin
//! `count.c` can count their instructions. Prints the name and a checksum of
//! the result of each; the counts come in the same order.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[path = "../platform.rs"]
mod platform;

use core::{fmt::Write, hint::black_box};
use embedded_charts::axes::{Axis, AxisOrientation, AxisPosition, LinearAxis, LinearAxisBuilder};
use embedded_charts::data::aggregation::{AggregationConfig, AggregationStrategy, DataAggregation};
use embedded_charts::grid::{
    GridContainer, GridSpacing, GridStyle, GridSystem, LinearGrid, MajorGridStyle,
};
use embedded_charts::prelude::*;
use embedded_graphics::{prelude::*, primitives::Rectangle};
use late_cost_probe::{Frame, Sum};

// In assembly, so that their length does not depend on the compiler: two
// instructions from `mark_start` to its return, none counted of `mark_stop`.
#[cfg(target_os = "none")]
core::arch::global_asm!(
    ".syntax unified",
    ".section .text.markers,\"ax\",%progbits",
    ".global mark_start",
    ".thumb_func",
    "mark_start: nop",
    "bx lr",
    ".global mark_stop",
    ".thumb_func",
    "mark_stop: nop",
    "nop",
    "bx lr",
);
#[cfg(target_os = "none")]
extern "C" {
    fn mark_start();
    fn mark_stop();
}
#[cfg(not(target_os = "none"))]
unsafe fn mark_start() {}
#[cfg(not(target_os = "none"))]
unsafe fn mark_stop() {}

/// `f` between the markers.
#[inline(always)]
fn counted<R>(f: impl FnOnce() -> R) -> R {
    // SAFETY: the markers do nothing.
    unsafe { mark_start() };
    let result = black_box(f());
    // SAFETY: the markers do nothing.
    unsafe { mark_stop() };
    result
}

/// Between the markers: 2 in `mark_start`, 2 `nop`, 2n in the loop, 1 `bl`.
fn known_loop(n: u32) {
    #[cfg(target_os = "none")]
    // SAFETY: changes registers that a C function may change, and the flags.
    unsafe {
        core::arch::asm!(
            "bl mark_start", "nop", "nop", "2: subs r0, #1", "bne 2b", "bl mark_stop",
            inout("r0") n => _, clobber_abi("C"), options(nostack)
        );
    }
    let _ = n;
}

fn axis(
    orientation: AxisOrientation,
    position: AxisPosition,
    max: f32,
) -> Option<LinearAxis<f32, Rgb565>> {
    LinearAxisBuilder::new(orientation, position)
        .range(0.0, max)
        .tick_count(5)
        .build()
        .ok()
}

fn grid(pattern: LinePattern) -> GridSystem<Rgb565> {
    let line = LineStyle::solid(Rgb565::GREEN).pattern(pattern);
    let style = GridStyle::new().with_major(MajorGridStyle::new(line));
    let mut grid = GridSystem::new();
    grid.set_horizontal_grid(GridContainer::Linear(
        LinearGrid::horizontal(GridSpacing::Pixels(10)).with_style(style.clone()),
    ));
    grid.set_vertical_grid(GridContainer::Linear(
        LinearGrid::vertical(GridSpacing::Pixels(16)).with_style(style),
    ));
    grid
}

/// Counts `draw` on an empty frame and prints the frame's checksum.
fn count_draw(
    out: &mut platform::Console,
    name: &str,
    frame: &mut Frame,
    draw: impl FnOnce(&mut Frame) -> bool,
) {
    frame.reset(Point::zero());
    let frame = black_box(frame);
    let ok = counted(|| draw(frame));
    let _ = writeln!(
        out,
        "{name} ok={ok} sum={:08x} lit={}",
        frame.sum(),
        frame.lit()
    );
}

fn median<const N: usize>(out: &mut platform::Console) {
    let mut data = StaticDataSeries::<Point2D, N>::new();
    for i in 0..N as u32 {
        let y = ((i.wrapping_mul(2_654_435_761) >> 16) % 1000) as f32 / 8.0;
        let _ = data.push(Point2D::new(i as f32, y));
    }
    let config = AggregationConfig::new()
        .with_strategy(AggregationStrategy::Median)
        .with_target_points(16);
    let (data, config) = (black_box(&data), black_box(&config));
    let result = counted(|| data.aggregate::<32>(config));
    let mut sum = Sum::new();
    if let Ok(result) = &result {
        for p in result.iter() {
            sum.f32(p.x);
            sum.f32(p.y);
        }
    }
    let _ = writeln!(out, "median-{N} ok={} sum={:08x}", result.is_ok(), sum.0);
}

fn wide_line(out: &mut platform::Console, frame: &mut Frame) {
    const VALUES: [f32; 12] = [
        3.0, 7.5, 5.25, 12.0, 9.5, 15.75, 11.0, 18.5, 14.25, 8.0, 10.5, 4.75,
    ];
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for (i, y) in black_box(VALUES).into_iter().enumerate() {
        let _ = data.push(Point2D::new(i as f32, y));
    }
    for width in [1, 5, 15] {
        let name = match width {
            1 => "line-1px",
            5 => "line-5px",
            _ => "line-15px",
        };
        let chart = LineChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(black_box(width))
            .build();
        let Ok(chart) = chart else { return };
        let area = black_box(frame.bounding_box());
        count_draw(out, name, frame, |f| {
            chart.draw(&data, chart.config(), area, f).is_ok()
        });
    }
}

fn run() {
    static mut FRAME: Frame = Frame::new();
    // SAFETY: `run` is called once, and there is one thread.
    let frame = unsafe { &mut *core::ptr::addr_of_mut!(FRAME) };
    let out = &mut platform::Console::new();
    for n in [1, 1000, 1_000_000] {
        known_loop(n);
        let _ = writeln!(out, "loop-{n} expected={}", 5 + 2 * n);
    }
    median::<64>(out);
    median::<1024>(out);

    // Steps of 5, 0.2 and 5e10
    for (name, max) in [("axes", 20.0), ("axes-fine", 1.0), ("axes-large", 2.0e11)] {
        let x = axis(AxisOrientation::Horizontal, AxisPosition::Bottom, max);
        let y = axis(AxisOrientation::Vertical, AxisPosition::Left, max);
        if let (Some(x), Some(y)) = (black_box(x), black_box(y)) {
            let area = black_box(Rectangle::new(Point::new(26, 4), Size::new(94, 44)));
            count_draw(out, name, frame, |f| {
                x.draw(area, f).is_ok() && y.draw(area, f).is_ok()
            });
        }
    }
    let whole = black_box(frame.bounding_box());
    for (name, pattern) in [
        ("grid-solid", LinePattern::Solid),
        ("grid-dashed", LinePattern::Dashed),
    ] {
        let grid = black_box(grid(black_box(pattern)));
        count_draw(out, name, frame, |f| grid.draw(whole, f).is_ok());
    }
    wide_line(out, frame);
    let _ = writeln!(out, "DONE");
}

#[cfg(not(target_os = "none"))]
fn main() {
    run();
}
