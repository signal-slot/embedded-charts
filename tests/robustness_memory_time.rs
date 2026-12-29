//! Robustness properties for the sliding window and its memory statistics
//! (`src/memory.rs`) and for the time providers (`src/time.rs`).
//!
//! `ManagedSlidingWindow` is private to the crate, and the public types built
//! on it fix its capacity (`StreamingAnimator`: 100) or guard it
//! (`UnifiedStreamingBuffer<0>`), and need the `animations` feature. The source
//! file is therefore compiled into this test as a module, which reaches every
//! capacity under every feature set and math backend. Its own unit tests run
//! here a second time.
//!
//! Neither module draws, so there is no viewport assertion. `StdTimeProvider`
//! is left out: it takes no input, and testing it means waiting for real time.

mod robustness_support;

#[allow(dead_code)]
#[path = "../src/memory.rs"]
mod memory;

use std::cell::Cell;
use std::collections::VecDeque;
use std::mem::size_of;

use embedded_charts::time::{ManualTimeProvider, MonotonicTimeProvider, TimeProvider};
use memory::{ManagedSlidingWindow, MemoryStats};
use proptest::prelude::*;
use robustness_support::adversarial_f32;

// ------------------------------------------------------------- sliding window

#[derive(Debug, Clone, Copy)]
enum WindowOp {
    Push(u32),
    Clear,
    Reset,
}

fn window_op() -> impl Strategy<Value = WindowOp> {
    prop_oneof![
        20 => any::<u32>().prop_map(WindowOp::Push),
        1 => Just(WindowOp::Clear),
        1 => Just(WindowOp::Reset),
    ]
}

/// Runs `ops` on a window of capacity `N` and on a model that keeps the last
/// `N` items, comparing everything observable after each step.
fn run_window<const N: usize>(ops: &[WindowOp]) {
    let item = size_of::<u32>();
    let mut window = ManagedSlidingWindow::<u32, N>::new();
    let mut model = VecDeque::new();
    // Largest item count since `new` or `reset`; `clear` keeps it.
    let mut peak = 0;
    for (step, op) in ops.iter().enumerate() {
        match *op {
            WindowOp::Push(v) => {
                window.push(v);
                model.push_back(v);
                if model.len() > N {
                    model.pop_front();
                }
                peak = peak.max(model.len());
            }
            WindowOp::Clear => {
                window.clear();
                model.clear();
            }
            WindowOp::Reset => {
                window.reset();
                model.clear();
                peak = 0;
            }
        }
        let at = format!("N={N}, step {step}, {op:?}");
        assert_eq!(window.len(), model.len(), "{at}");
        assert_eq!(window.is_empty(), model.is_empty(), "{at}");
        assert_eq!(window.is_full(), N > 0 && model.len() == N, "{at}");
        assert!(window.iter().eq(model.iter().copied()), "{at}");
        let stats = window.memory_stats();
        assert_eq!(stats.total_allocated, N * item, "{at}");
        assert_eq!(stats.used, model.len() * item, "{at}");
        assert_eq!(stats.available, (N - model.len()) * item, "{at}");
        assert_eq!(stats.peak_usage, peak * item, "{at}");
    }
}

proptest! {
    #[test]
    fn window_matches_model(ops in proptest::collection::vec(window_op(), 0..200)) {
        run_window::<0>(&ops);
        run_window::<1>(&ops);
        run_window::<2>(&ops);
        run_window::<64>(&ops);
    }
}

/// A push into a window without slots divided by zero.
#[test]
fn push_into_zero_capacity_window_drops_the_item() {
    let mut window = ManagedSlidingWindow::<u32, 0>::new();
    window.push(1);
    window.push(2);
    assert_eq!(window.len(), 0);
    assert!(!window.is_full());
    assert_eq!(window.iter().next(), None);
    assert_eq!(*window.memory_stats(), MemoryStats::new(0));
}

// ---------------------------------------------------------- memory statistics

fn size() -> impl Strategy<Value = usize> {
    prop_oneof![
        Just(0usize),
        Just(1),
        Just(usize::MAX - 1),
        Just(usize::MAX),
        0usize..2000,
        any::<usize>(),
    ]
}

proptest! {
    #[test]
    fn memory_stats_any_sizes_and_threshold(
        total in size(),
        usages in proptest::collection::vec(size(), 0..12),
        threshold in adversarial_f32(),
    ) {
        let mut stats = MemoryStats::new(total);
        prop_assert_eq!(
            (stats.total_allocated, stats.used, stats.available, stats.peak_usage),
            (total, 0, total, 0)
        );
        let mut peak = 0;
        for used in std::iter::once(0).chain(usages) {
            stats.update_usage(used);
            peak = peak.max(used);
            prop_assert_eq!(stats.total_allocated, total);
            prop_assert_eq!(stats.used, used);
            prop_assert_eq!(stats.available, total.saturating_sub(used));
            prop_assert_eq!(stats.peak_usage, peak);

            let percent = stats.utilization_percent();
            prop_assert!(percent.is_finite() && percent >= 0.0, "{percent}");
            if total == 0 || used == 0 {
                prop_assert_eq!(percent, 0.0);
            } else if used <= total {
                // f32 rounding may miss 100 by one step.
                prop_assert!(percent <= 100.001, "{percent}");
            } else {
                prop_assert!(percent >= 99.999, "{percent}");
            }
            // False for a NaN threshold, as every comparison with NaN is.
            prop_assert_eq!(stats.is_above_threshold(threshold), percent > threshold);
        }
    }
}

// ----------------------------------------------------------------------- time

const WRAP_MS: u64 = 1 << 32;
const HALF_WRAP_MS: u64 = 1 << 31;

/// Any `u64`, favouring the places where something wraps or saturates.
fn time_value() -> impl Strategy<Value = u64> {
    let edges = prop_oneof![
        Just(0u64),
        Just(1),
        Just(999),
        Just(1000),
        Just(u64::from(u32::MAX)),
        Just(HALF_WRAP_MS * 1000),
        Just(WRAP_MS * 1000),
        Just(u64::MAX / 1_000_000),
        Just(u64::MAX),
    ];
    prop_oneof![
        (edges, -2000i64..2000).prop_map(|(edge, d)| edge.saturating_add_signed(d)),
        0u64..10_000_000,
        any::<u64>(),
    ]
}

fn millis() -> impl Strategy<Value = u32> {
    prop_oneof![
        Just(0u32),
        Just(1),
        Just(u32::MAX / 2),
        Just(u32::MAX / 2 + 1),
        Just(u32::MAX),
        0u32..10_000,
        any::<u32>(),
    ]
}

/// The calls on the `elapsed_*` side of a provider.
#[derive(Debug, Clone, Copy)]
enum Call {
    ElapsedMs,
    ElapsedUs,
    Reset,
}

fn call() -> impl Strategy<Value = Call> {
    prop_oneof![
        3 => Just(Call::ElapsedMs),
        3 => Just(Call::ElapsedUs),
        1 => Just(Call::Reset),
    ]
}

/// The documented behaviour of the elapsed calls, on the unwrapped clock.
struct Records {
    /// Time of the record of `elapsed_ms`, whole milliseconds, not wrapped.
    ms: u64,
    /// Time of the record of `elapsed_us`.
    us: u64,
}

impl Records {
    fn at(now_us: u64) -> Self {
        Self {
            ms: now_us / 1000,
            us: now_us,
        }
    }

    /// Checks the current time and then makes `call` on a provider whose clock
    /// reads `now_us`.
    fn check(&mut self, provider: &mut impl TimeProvider, now_us: u64, call: Call) {
        let now_ms = now_us / 1000;
        assert_eq!(provider.current_time_us(), now_us);
        assert_eq!(u64::from(provider.current_time_ms()), now_ms % WRAP_MS);
        match call {
            Call::ElapsedMs => {
                let got = u64::from(provider.elapsed_ms());
                if now_ms >= self.ms {
                    // Forwards: whole wraps are lost, and so is a rest of
                    // 2^31 ms or more.
                    let gap = (now_ms - self.ms) % WRAP_MS;
                    let want = if gap < HALF_WRAP_MS { gap } else { 0 };
                    assert_eq!(got, want, "from {} to {now_ms} ms", self.ms);
                } else {
                    let back = self.ms - now_ms;
                    if back <= HALF_WRAP_MS {
                        assert_eq!(got, 0, "back from {} to {now_ms} ms", self.ms);
                    } else {
                        // Looks like a step across the wrap.
                        let seen = (WRAP_MS - back % WRAP_MS) % WRAP_MS;
                        let want = if seen < HALF_WRAP_MS { seen } else { 0 };
                        assert_eq!(got, want, "back from {} to {now_ms} ms", self.ms);
                    }
                }
                self.ms = now_ms;
            }
            Call::ElapsedUs => {
                let want = now_us.saturating_sub(self.us);
                assert_eq!(provider.elapsed_us(), want);
                self.us = now_us;
            }
            Call::Reset => {
                provider.reset();
                *self = Self::at(now_us);
                assert_eq!(provider.current_time_us(), now_us);
            }
        }
        assert_eq!(u64::from(provider.last_time_ms()), self.ms % WRAP_MS);
        assert_eq!(provider.last_time_us(), self.us);
    }
}

#[derive(Debug, Clone, Copy)]
enum ManualOp {
    AdvanceMs(u32),
    AdvanceUs(u64),
    SetUs(u64),
    SetMs(u32),
}

fn manual_op() -> impl Strategy<Value = ManualOp> {
    prop_oneof![
        millis().prop_map(ManualOp::AdvanceMs),
        time_value().prop_map(ManualOp::AdvanceUs),
        time_value().prop_map(ManualOp::SetUs),
        millis().prop_map(ManualOp::SetMs),
    ]
}

/// How a hardware counter may move between two readings.
#[derive(Debug, Clone, Copy)]
enum Step {
    /// Any value at all.
    Jump(u64),
    /// Forwards, wrapping past `u64::MAX`.
    Forward(u64),
    /// Backwards, wrapping below 0.
    Back(u64),
}

impl Step {
    fn apply(self, value: u64) -> u64 {
        match self {
            Step::Jump(v) => v,
            Step::Forward(d) => value.wrapping_add(d),
            Step::Back(d) => value.wrapping_sub(d),
        }
    }
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        time_value().prop_map(Step::Jump),
        time_value().prop_map(Step::Forward),
        time_value().prop_map(Step::Back),
    ]
}

fn tick_rate() -> impl Strategy<Value = u32> {
    prop_oneof![
        Just(0u32),
        Just(1),
        Just(3),
        Just(1_000),
        Just(32_768),
        Just(999_999),
        Just(1_000_000),
        Just(1_000_001),
        Just(u32::MAX - 1),
        Just(u32::MAX),
        any::<u32>(),
    ]
}

/// The documented conversion: whole microseconds, rounded down, stopping at
/// `u64::MAX`; always 0 for a frequency of 0.
fn ticks_to_us(ticks: u64, rate: u32) -> u64 {
    (u128::from(ticks) * 1_000_000)
        .checked_div(u128::from(rate))
        .map_or(0, |us| u64::try_from(us).unwrap_or(u64::MAX))
}

type AnyTimer = MonotonicTimeProvider<fn() -> u64>;

proptest! {
    #[test]
    fn manual_provider(
        start in proptest::option::of(time_value()),
        ops in proptest::collection::vec((manual_op(), call()), 0..60),
    ) {
        let mut time = start.map_or_else(ManualTimeProvider::new, ManualTimeProvider::with_start_time);
        let mut now = start.unwrap_or(0);
        let mut records = Records::at(now);
        for (op, call) in ops {
            match op {
                ManualOp::AdvanceMs(d) => {
                    time.advance_ms(d);
                    now = now.saturating_add(u64::from(d) * 1000);
                }
                ManualOp::AdvanceUs(d) => {
                    time.advance_us(d);
                    now = now.saturating_add(d);
                }
                ManualOp::SetUs(t) => {
                    time.set_time_us(t);
                    now = t;
                }
                ManualOp::SetMs(t) => {
                    time.set_time_ms(t);
                    now = u64::from(t) * 1000;
                }
            }
            records.check(&mut time, now, call);
        }
    }

    #[test]
    fn monotonic_provider(
        start in time_value(),
        ops in proptest::collection::vec((step(), call()), 0..60),
    ) {
        let raw = Cell::new(start);
        let mut time = MonotonicTimeProvider::new(|| raw.get());
        let mut records = Records::at(start);
        for (step, call) in ops {
            raw.set(step.apply(raw.get()));
            records.check(&mut time, raw.get(), call);
        }
    }

    #[test]
    fn tick_provider(
        rate in tick_rate(),
        start in time_value(),
        ops in proptest::collection::vec((step(), call()), 0..60),
    ) {
        let ticks = Cell::new(start);
        let mut time = AnyTimer::from_ticks(|| ticks.get(), rate);
        let mut records = Records::at(ticks_to_us(start, rate));
        for (step, call) in ops {
            ticks.set(step.apply(ticks.get()));
            records.check(&mut time, ticks_to_us(ticks.get(), rate), call);
        }
    }

    /// The timer moves on every reading, also between the two of `reset`.
    #[test]
    fn timer_changing_on_every_reading(
        readings in proptest::collection::vec(time_value(), 1..20),
        calls in proptest::collection::vec(call(), 0..40),
    ) {
        let count = Cell::new(0usize);
        let mut time = MonotonicTimeProvider::new(|| {
            let i = count.get();
            count.set(i + 1);
            readings[i % readings.len()]
        });
        for call in calls {
            match call {
                Call::ElapsedMs => prop_assert!(time.elapsed_ms() <= u32::MAX / 2),
                Call::ElapsedUs => {
                    let last = time.last_time_us();
                    let next = readings[count.get() % readings.len()];
                    prop_assert_eq!(time.elapsed_us(), next.saturating_sub(last));
                }
                Call::Reset => time.reset(),
            }
        }
    }
}
