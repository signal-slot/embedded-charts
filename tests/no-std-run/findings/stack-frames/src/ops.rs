//! The operations whose stack and instructions are measured. The charts are
//! those of tests/stack-usage-charts: each builds its data and its chart on its
//! own stack and draws once into a 128x64 one-bit frame.

use core::fmt;
use core::hint::black_box;

use embedded_charts::data::IntPoint;
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::BinaryColor;

use crate::frame::{Frame, Rng, Sum, VIEWPORT};
use crate::platform::{now, stack_of};

type Series = StaticDataSeries<Point2D, 256>;
/// What [`sort`] sorts.
type Ints = StaticDataSeries<IntPoint, 256>;

/// What an operation reports: whether every call succeeded, and the instructions
/// of the library's draw or sort call (0 where there is no clock).
type Done = (bool, u32);

/// Runs `call` with the clock around it.
#[inline(always)]
fn timed(call: impl FnOnce() -> bool) -> Done {
    let start = now();
    let ok = call();
    (ok, now().wrapping_sub(start))
}

/// `n` points of a wavy ramp.
#[inline(always)]
fn fill(data: &mut Series, n: u8) {
    for i in 0..n {
        let x = f32::from(i);
        let _ = data.push(Point2D::new(x, f32::from((i * 7) % 23) + x * 0.5));
    }
}

#[inline(never)]
fn line_32(fb: &mut Frame) -> Done {
    let mut data = Series::new();
    fill(&mut data, 32);
    let Ok(chart) = LineChart::builder().line_color(BinaryColor::On).build() else {
        return (false, 0);
    };
    let data = black_box(&data);
    timed(|| chart.draw(data, chart.config(), VIEWPORT, fb).is_ok())
}

#[inline(never)]
fn line_32_smoothed(fb: &mut Frame) -> Done {
    let mut data = Series::new();
    fill(&mut data, 32);
    let Ok(chart) = LineChart::builder()
        .line_color(BinaryColor::On)
        .smooth(true)
        .build()
    else {
        return (false, 0);
    };
    let data = black_box(&data);
    timed(|| chart.draw(data, chart.config(), VIEWPORT, fb).is_ok())
}

#[inline(never)]
fn curve_16(fb: &mut Frame) -> Done {
    let mut data = Series::new();
    fill(&mut data, 16);
    let Ok(chart) = CurveChart::builder().line_color(BinaryColor::On).build() else {
        return (false, 0);
    };
    let data = black_box(&data);
    timed(|| chart.draw(data, chart.config(), VIEWPORT, fb).is_ok())
}

#[inline(never)]
fn gauge_3_zones(fb: &mut Frame) -> Done {
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    let _ = data.push(Point2D::new(0.0, 65.0));
    let Ok(chart) = GaugeChart::builder()
        .gauge_type(GaugeType::Semicircle)
        .value_range(0.0, 100.0)
        .radius(28)
        .add_threshold_zone(0.0, 50.0, BinaryColor::On)
        .add_threshold_zone(50.0, 80.0, BinaryColor::On)
        .add_threshold_zone(80.0, 100.0, BinaryColor::On)
        .build()
    else {
        return (false, 0);
    };
    let data = black_box(&data);
    timed(|| chart.draw(data, chart.config(), VIEWPORT, fb).is_ok())
}

#[inline(never)]
fn scatter_32(fb: &mut Frame) -> Done {
    let mut data = Series::new();
    fill(&mut data, 32);
    let Ok(chart) = ScatterChart::builder()
        .point_color(BinaryColor::On)
        .point_size(3)
        .build()
    else {
        return (false, 0);
    };
    let data = black_box(&data);
    timed(|| chart.draw(data, chart.config(), VIEWPORT, fb).is_ok())
}

/// Error bars over a line. The instructions are those of both draw calls.
#[inline(never)]
fn error_bars_8(fb: &mut Frame) -> Done {
    let mut series = Series::new();
    fill(&mut series, 8);
    let mut data = ErrorBarData::<16>::new();
    for p in series.iter() {
        let _ = data.push(ErrorPoint::new(p, ErrorValue::symmetric(2.0)));
    }
    let Ok(bounds) = data.bounds() else {
        return (false, 0);
    };
    let line = {
        let Ok(chart) = LineChart::builder().line_color(BinaryColor::On).build() else {
            return (false, 0);
        };
        let series = black_box(&series);
        timed(|| chart.draw(series, chart.config(), VIEWPORT, fb).is_ok())
    };
    let renderer = ErrorBarRenderer::<BinaryColor>::builder()
        .color(BinaryColor::On)
        .build();
    let data = black_box(&data);
    let bars = timed(|| {
        renderer
            .draw_with_bounds(data, VIEWPORT, &bounds, fb)
            .is_ok()
    });
    (line.0 && bars.0, line.1 + bars.1)
}

/// The order of the points before they are sorted.
#[derive(Clone, Copy)]
enum Order {
    Random,
    Sorted,
    Reversed,
}

fn load(data: &mut Ints, n: u32, order: Order) {
    let mut rng = Rng::new(n);
    data.clear();
    for i in 0..n {
        let x = match order {
            Order::Random => rng.below(1000),
            Order::Sorted => i,
            Order::Reversed => n - i,
        };
        let _ = data.push(IntPoint::new(x as i32, i as i32));
    }
}

/// Sorts a series that the caller holds.
#[inline(never)]
fn sort(data: &mut Ints) -> Done {
    timed(|| {
        data.sort_by_x();
        true
    })
}

/// The same with the series, 2,060 bytes, on the stack.
#[inline(never)]
fn sort_with_data(kept: &mut Ints) -> Done {
    let mut data = Ints::new();
    for p in kept.iter() {
        let _ = data.push(p);
    }
    let done = sort(black_box(&mut data));
    kept.clear();
    (done.0 && kept.extend(data.iter()).is_ok(), done.1)
}

fn sum_of(data: &Ints) -> u32 {
    let mut sum = Sum::new();
    for p in data.iter() {
        sum.add(p.x as u32);
        sum.add(p.y as u32);
    }
    sum.0
}

/// Runs every operation once and prints its `OP` line.
///
/// # Errors
///
/// Only those of `out`.
pub fn run(out: &mut impl fmt::Write, frame: &mut Frame) -> fmt::Result {
    type Draw = fn(&mut Frame) -> Done;
    const CHARTS: [(&str, Draw); 6] = [
        ("line_32", line_32),
        ("line_32_smoothed", line_32_smoothed),
        ("curve_16", curve_16),
        ("gauge_3_zones", gauge_3_zones),
        ("scatter_32", scatter_32),
        ("error_bars_8", error_bars_8),
    ];
    // On the stack of this function, so not counted.
    let ints = &mut Ints::new();
    for (name, draw) in CHARTS {
        frame.clear();
        let mut done = (false, 0);
        let stack = stack_of(|| done = draw(frame));
        writeln!(
            out,
            "OP {name} ok={} sum={:08x} lit={} stack={stack} instructions={}",
            u8::from(done.0),
            frame.sum(),
            frame.lit(),
            done.1
        )?;
    }
    for n in [16, 64, 256] {
        for (order, text) in [
            (Order::Random, "random"),
            (Order::Sorted, "sorted"),
            (Order::Reversed, "reversed"),
        ] {
            load(ints, n, order);
            let mut done = (false, 0);
            let stack = stack_of(|| done = sort(ints));
            print_sort(out, format_args!("sort_{n}_{text}"), ints, stack, done)?;
        }
    }
    load(ints, 256, Order::Reversed);
    let mut done = (false, 0);
    let stack = stack_of(|| done = sort_with_data(ints));
    print_sort(out, format_args!("sort_256_with_data"), ints, stack, done)
}

fn print_sort(
    out: &mut impl fmt::Write,
    name: fmt::Arguments,
    data: &Ints,
    stack: u32,
    (ok, instructions): Done,
) -> fmt::Result {
    writeln!(
        out,
        "OP {name} ok={} sum={:08x} lit=- stack={stack} instructions={instructions}",
        u8::from(ok),
        sum_of(data)
    )
}
