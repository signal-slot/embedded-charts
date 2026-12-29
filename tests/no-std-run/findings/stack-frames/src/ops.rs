//! The operations whose stack and instructions are measured: `sort_by_x` on a
//! series of `IntPoint`.

use core::fmt;
use core::hint::black_box;

use embedded_charts::data::IntPoint;
use embedded_charts::prelude::*;

use crate::platform::{now, stack_of};
use crate::util::{Rng, Sum};

/// What [`sort`] sorts.
type Ints = StaticDataSeries<IntPoint, 256>;

/// What an operation reports: whether every call succeeded, and the instructions
/// of the library's sort call (0 where there is no clock).
type Done = (bool, u32);

/// Runs `call` with the clock around it.
#[inline(always)]
fn timed(call: impl FnOnce() -> bool) -> Done {
    let start = now();
    let ok = call();
    (ok, now().wrapping_sub(start))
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
pub fn run(out: &mut impl fmt::Write) -> fmt::Result {
    // On the stack of this function, so not counted.
    let ints = &mut Ints::new();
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
        "OP {name} ok={} sum={:08x} stack={stack} instructions={instructions}",
        u8::from(ok),
        sum_of(data)
    )
}
