//! `time`: the manual and the monotonic provider. The only clock is a number
//! that the case generates.

use crate::Frame;
use crate::{Rng, Sum};
use core::cell::Cell;
use embedded_charts::time::{ManualTimeProvider, MonotonicTimeProvider, TimeProvider};

/// A time in microseconds, often near a limit: zero, the wrap of the `u32`
/// milliseconds, half of that range and the end of `u64`.
fn start(rng: &mut Rng) -> u64 {
    const WRAP_US: u64 = (1 << 32) * 1_000;
    let near = u64::from(rng.uint(0, 2_000_000));
    match rng.uint(0, 4) {
        0 => near,
        1 => WRAP_US - 1_000_000 + near,
        2 => WRAP_US / 2 - 1_000_000 + near,
        3 => u64::MAX - near,
        _ => u64::from(rng.uint(0, i32::MAX as u32)) * u64::from(rng.uint(1, 1_000_000)),
    }
}

/// A step in milliseconds, up to past the whole `u32` range.
fn step_ms(rng: &mut Rng) -> u32 {
    let near = rng.uint(0, 2_000);
    match rng.uint(0, 5) {
        0 => 0,
        1 => (1 << 31) - 1_000 + near,
        2 => u32::MAX - near,
        _ => near,
    }
}

/// Everything a provider reports, without recording anything.
fn read(t: &impl TimeProvider, sum: &mut Sum) {
    sum.u32(t.current_time_ms());
    u64_(sum, t.current_time_us());
    sum.u32(t.last_time_ms());
    u64_(sum, t.last_time_us());
}

fn u64_(sum: &mut Sum, v: u64) {
    sum.bytes(&v.to_le_bytes());
}

/// The calls that a provider has through the trait.
fn trait_call(t: &mut impl TimeProvider, rng: &mut Rng, sum: &mut Sum) {
    match rng.uint(0, 4) {
        0 => sum.u32(t.elapsed_ms()),
        1 => u64_(sum, t.elapsed_us()),
        2 => t.reset(),
        3 => t.update_last_time_ms(step_ms(rng)),
        _ => t.update_last_time_us(start(rng)),
    }
}

pub fn manual(_: u32, rng: &mut Rng, _: &mut Frame, sum: &mut Sum) -> bool {
    let mut t = match rng.uint(0, 3) {
        0 => ManualTimeProvider::new(),
        1 => ManualTimeProvider::default(),
        _ => ManualTimeProvider::with_start_time(start(rng)),
    };
    for _ in 0..40 {
        match rng.uint(0, 7) {
            0 => t.advance_ms(step_ms(rng)),
            1 => t.advance_us(u64::from(step_ms(rng))),
            2 => t.set_time_us(start(rng)),
            3 => t.set_time_ms(step_ms(rng)),
            _ => trait_call(&mut t, rng, sum),
        }
        read(&t, sum);
    }
    true
}

/// Moves the generated clock: mostly forwards, sometimes back or far away.
fn tick(clock: &Cell<u64>, rng: &mut Rng) {
    let now = clock.get();
    let step = u64::from(rng.uint(0, 3_000_000));
    clock.set(match rng.uint(0, 9) {
        0 => now,
        1 => now.saturating_sub(step),
        2 => start(rng),
        3 => now.saturating_add(step * 1_000_000),
        _ => now.saturating_add(step),
    });
}

fn drive(mut t: impl TimeProvider, clock: &Cell<u64>, rng: &mut Rng, sum: &mut Sum) {
    for _ in 0..40 {
        if rng.flag() {
            tick(clock, rng);
        } else {
            trait_call(&mut t, rng, sum);
        }
        read(&t, sum);
    }
}

/// `new` on a microsecond clock, `from_ticks` on a tick counter.
pub fn monotonic(_: u32, rng: &mut Rng, _: &mut Frame, sum: &mut Sum) -> bool {
    let clock = Cell::new(start(rng));
    let read_clock = || clock.get();
    if rng.one_in(4) {
        drive(MonotonicTimeProvider::new(read_clock), &clock, rng, sum);
    } else {
        let rate = match rng.uint(0, 8) {
            0 => 0,
            1 => 1,
            2 => 1_000,
            3 => 32_768,
            4 => 1_000_000,
            5 => 168_000_000,
            6 => u32::MAX,
            _ => rng.uint(1, i32::MAX as u32),
        };
        sum.u32(rate);
        let t = MonotonicTimeProvider::<fn() -> u64>::from_ticks(read_clock, rate);
        drive(t, &clock, rng, sum);
    }
    true
}
