//! Cases of the time providers that `tests/time_long_uptime.rs` and the tests
//! inside `src/time.rs` leave open.
//!
//! Integer arithmetic only, so the tests hold for every math backend.

use core::cell::Cell;
use embedded_charts::time::{ManualTimeProvider, MonotonicTimeProvider, TimeProvider};

/// One wrap of the millisecond value, in milliseconds.
const WRAP_MS: u64 = 1 << 32;
/// One wrap of the millisecond value, in microseconds.
const WRAP_US: u64 = WRAP_MS * 1000;
/// Half of the millisecond range: the first gap `elapsed_ms` does not count.
const HALF: u32 = 1 << 31;

/// The type parameter in front of `from_ticks` is unused but must be named.
type AnyTimer = MonotonicTimeProvider<fn() -> u64>;

/// Exact microseconds for a tick count.
fn exact_us(ticks: u64, rate: u32) -> u64 {
    (u128::from(ticks) * 1_000_000 / u128::from(rate)) as u64
}

#[test]
fn elapsed_adds_up_for_rates_that_do_not_divide_evenly() {
    for rate in [3, 7, 1_024, 32_768, 999_999, 1_000_001, 1_193_182, u32::MAX] {
        let start = 12_345;
        let ticks = Cell::new(start);
        let mut time = AnyTimer::from_ticks(|| ticks.get(), rate);
        let (mut sum_us, mut sum_ms) = (0, 0);
        // Steps of different sizes, many of them shorter than 1 us or 1 ms.
        for step in (0..2_000u64).map(|i| i % 11 * i % 101) {
            ticks.set(ticks.get() + step);
            sum_us += time.elapsed_us();
            sum_ms += u64::from(time.elapsed_ms());
            let now = exact_us(ticks.get(), rate);
            assert_eq!(time.current_time_us(), now, "{rate} Hz");
            assert_eq!(sum_us, now - exact_us(start, rate), "{rate} Hz");
            assert_eq!(
                sum_ms,
                now / 1000 - exact_us(start, rate) / 1000,
                "{rate} Hz"
            );
        }
    }
}

#[test]
fn a_1_hz_timer_advances_by_whole_seconds() {
    let ticks = Cell::new(5);
    let mut time = AnyTimer::from_ticks(|| ticks.get(), 1);
    assert_eq!(time.elapsed_ms(), 0);
    ticks.set(6);
    assert_eq!(time.elapsed_ms(), 1_000);
    assert_eq!(time.elapsed_us(), 1_000_000);
}

#[test]
fn ticks_shorter_than_a_microsecond_can_read_as_no_time() {
    let ticks = Cell::new(0);
    let mut time = AnyTimer::from_ticks(|| ticks.get(), 4_000_000);
    ticks.set(3);
    assert_eq!(time.elapsed_us(), 0);
    ticks.set(4);
    assert_eq!(time.elapsed_us(), 1);
}

#[test]
fn a_wrap_of_a_32_bit_microsecond_timer_loses_that_step() {
    let raw = Cell::new(u32::MAX - 4_000);
    let mut time = MonotonicTimeProvider::new(|| u64::from(raw.get()));

    // 10 ms later the counter has wrapped and reads lower than before.
    raw.set(raw.get().wrapping_add(10_000));
    assert_eq!(time.current_time_us(), 5_999);
    assert_eq!(time.elapsed_us(), 0);
    assert_eq!(time.elapsed_ms(), 0);

    // Counting goes on from the lower value.
    raw.set(raw.get() + 2_000);
    assert_eq!(time.elapsed_us(), 2_000);
    assert_eq!(time.elapsed_ms(), 2);
}

#[test]
fn a_full_period_of_the_raw_timer_between_two_polls_is_not_seen() {
    let raw = Cell::new(1_000u32);
    let mut time = MonotonicTimeProvider::new(|| u64::from(raw.get()));
    // One whole period of 2^32 us and 3 ms more.
    raw.set(raw.get() + 3_000);
    assert_eq!(time.elapsed_us(), 3_000);
    assert_eq!(time.elapsed_ms(), 3);
}

#[test]
fn a_wrap_of_a_32_bit_tick_counter_loses_that_step() {
    // 240 MHz: the counter wraps after about 17.9 s.
    let raw = Cell::new(u32::MAX - 239);
    let mut time = AnyTimer::from_ticks(|| u64::from(raw.get()), 240_000_000);
    raw.set(raw.get().wrapping_add(480));
    assert_eq!(time.elapsed_us(), 0);
    assert_eq!(time.elapsed_ms(), 0);
    raw.set(raw.get() + 240_000);
    assert_eq!(time.elapsed_us(), 1_000);
    assert_eq!(time.elapsed_ms(), 1);
}

#[test]
fn manual_provider_at_the_u64_limit() {
    let mut time = ManualTimeProvider::with_start_time(u64::MAX);
    assert_eq!(time.current_time_us(), u64::MAX);
    assert_eq!(time.current_time_ms(), (u64::MAX / 1000) as u32);
    time.advance_us(1);
    time.advance_ms(u32::MAX);
    assert_eq!(time.current_time_us(), u64::MAX);
    assert_eq!(time.elapsed_us(), 0);
    assert_eq!(time.elapsed_ms(), 0);

    time.set_time_us(0);
    assert_eq!(time.elapsed_us(), 0);
    time.set_time_us(u64::MAX);
    assert_eq!(time.elapsed_us(), u64::MAX);
}

#[test]
fn manual_provider_at_the_u32_millisecond_limit() {
    let mut time = ManualTimeProvider::new();
    time.set_time_ms(u32::MAX);
    assert_eq!(time.current_time_ms(), u32::MAX);
    assert_eq!(time.current_time_us(), u64::from(u32::MAX) * 1000);
    time.advance_ms(1);
    assert_eq!(time.current_time_ms(), 0);
    assert_eq!(time.current_time_us(), WRAP_US);

    let mut time = ManualTimeProvider::new();
    time.advance_ms(u32::MAX);
    assert_eq!(time.elapsed_ms(), 0);
    assert_eq!(time.elapsed_us(), u64::from(u32::MAX) * 1000);
}

#[test]
fn gaps_of_a_whole_wrap_or_more_lose_whole_wraps() {
    for (gap_ms, counted) in [
        (WRAP_MS, 0),
        (WRAP_MS + 5, 5),
        (WRAP_MS + u64::from(HALF) - 1, HALF - 1),
        (WRAP_MS + u64::from(HALF), 0),
        (3 * WRAP_MS + 7, 7),
    ] {
        let mut time = ManualTimeProvider::new();
        time.advance_us(gap_ms * 1000);
        assert_eq!(time.elapsed_ms(), counted, "gap of {gap_ms} ms");
    }
}

#[test]
fn a_step_back_of_more_than_half_the_range_counts_as_a_wrap() {
    for (back_ms, counted) in [(HALF, 0), (HALF + 1, HALF - 1), (u32::MAX, 1)] {
        let mut time = ManualTimeProvider::new();
        time.set_time_ms(u32::MAX);
        let _ = time.elapsed_ms();
        time.set_time_ms(u32::MAX - back_ms);
        assert_eq!(time.elapsed_ms(), counted, "{back_ms} ms back");
    }
}

#[test]
fn set_time_ms_after_a_large_value_reads_as_a_wrap() {
    let mut time = ManualTimeProvider::new();
    time.set_time_ms(u32::MAX - 4);
    let _ = time.elapsed_ms();
    let _ = time.elapsed_us();
    time.set_time_ms(5);
    assert_eq!(time.elapsed_ms(), 10);
    assert_eq!(time.elapsed_us(), 0);
}

#[test]
fn elapsed_ms_and_elapsed_us_keep_their_own_last_time() {
    let mut time = ManualTimeProvider::new();
    time.advance_ms(10);
    assert_eq!(time.elapsed_ms(), 10);
    time.advance_ms(5);
    assert_eq!(time.elapsed_us(), 15_000);
    assert_eq!(time.elapsed_ms(), 5);
}

#[test]
fn reset_keeps_the_clock_and_restarts_both_counts() {
    let mut time = ManualTimeProvider::with_start_time(WRAP_US - 2_000);
    time.advance_ms(7);
    time.reset();
    assert_eq!(time.current_time_us(), WRAP_US + 5_000);
    assert_eq!(time.current_time_ms(), 5);
    assert_eq!(time.elapsed_ms(), 0);
    assert_eq!(time.elapsed_us(), 0);
}

#[test]
fn a_monotonic_provider_counts_across_the_millisecond_wrap_from_ticks() {
    // 32,768 Hz, one second before the millisecond wrap.
    let ticks = Cell::new((WRAP_MS - 1_000) * 32_768 / 1_000);
    let mut time = AnyTimer::from_ticks(|| ticks.get(), 32_768);
    let before = time.current_time_ms();
    ticks.set(ticks.get() + 2 * 32_768);
    assert!(time.current_time_ms() < before);
    assert_eq!(time.elapsed_ms(), 2_000);
    assert_eq!(time.elapsed_us(), 2_000_000);
}

/// The clock of `StdTimeProvider` cannot be moved, so the last recorded time is
/// put just before the wrap instead.
#[cfg(feature = "std")]
#[test]
fn std_provider_elapsed_ms_across_the_wrap() {
    let mut time = embedded_charts::time::StdTimeProvider::new();
    time.update_last_time_ms(u32::MAX - 4);
    let before = time.current_time_ms();
    let elapsed = time.elapsed_ms();
    let after = time.current_time_ms();
    assert!((before + 5..=after + 5).contains(&elapsed), "{elapsed}");
}
