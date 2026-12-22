//! Time providers on boards that stay on for a long time.
//!
//! Integer arithmetic only, so the tests hold for every math backend.

use embedded_charts::time::{ManualTimeProvider, MonotonicTimeProvider, TimeProvider};

const DAY_S: u64 = 86_400;
const TEN_YEARS_S: u64 = 3650 * DAY_S;

/// Microseconds that `from_ticks` reports for a fixed tick count.
fn ticks_to_us(ticks: u64, ticks_per_second: u32) -> u64 {
    MonotonicTimeProvider::<fn() -> u64>::from_ticks(move || ticks, ticks_per_second)
        .current_time_us()
}

#[test]
fn from_ticks_is_exact_after_24_hours_at_240_mhz() {
    let ticks = 240_000_000 * DAY_S;
    assert_eq!(ticks_to_us(ticks, 240_000_000), DAY_S * 1_000_000);
    // 7 us and 239 ticks later: the partial microsecond is rounded down.
    assert_eq!(
        ticks_to_us(ticks + 7 * 240 + 239, 240_000_000),
        DAY_S * 1_000_000 + 7
    );
}

#[test]
fn from_ticks_is_exact_after_10_years_at_240_mhz() {
    let ticks = 240_000_000 * TEN_YEARS_S + 240_000_000 - 1;
    assert_eq!(
        ticks_to_us(ticks, 240_000_000),
        TEN_YEARS_S * 1_000_000 + 999_999
    );
}

#[test]
fn from_ticks_is_exact_at_32768_hz_and_1_mhz() {
    let slow = 32_768 * TEN_YEARS_S;
    assert_eq!(ticks_to_us(slow, 32_768), TEN_YEARS_S * 1_000_000);
    assert_eq!(ticks_to_us(slow + 1, 32_768), TEN_YEARS_S * 1_000_000 + 30);
    assert_eq!(
        ticks_to_us(slow + 32_767, 32_768),
        TEN_YEARS_S * 1_000_000 + 999_969
    );

    let fast = 1_000_000 * TEN_YEARS_S + 123_456;
    assert_eq!(ticks_to_us(fast, 1_000_000), fast);
}

#[test]
fn from_ticks_matches_wide_arithmetic() {
    let rates = [1, 3, 32_768, 1_000_000, 240_000_000, u32::MAX];
    let counts = [
        0,
        1,
        999_999,
        u64::from(u32::MAX),
        u64::MAX / 1_000_000,
        u64::MAX / 1_000_000 + 1,
        u64::MAX / 2,
        u64::MAX,
    ];
    for rate in rates {
        for ticks in counts {
            let exact = u128::from(ticks) * 1_000_000 / u128::from(rate);
            let expected = u64::try_from(exact).unwrap_or(u64::MAX);
            assert_eq!(ticks_to_us(ticks, rate), expected, "{ticks} at {rate} Hz");
        }
    }
}

#[test]
fn from_ticks_saturates_instead_of_overflowing() {
    assert_eq!(ticks_to_us(u64::MAX, 1), u64::MAX);
    assert_eq!(ticks_to_us(u64::MAX, 1_000_000), u64::MAX);
}

#[test]
fn from_ticks_with_a_rate_of_zero_reports_time_zero() {
    assert_eq!(ticks_to_us(0, 0), 0);
    assert_eq!(ticks_to_us(u64::MAX, 0), 0);
}

#[test]
fn manual_advance_saturates() {
    let mut time = ManualTimeProvider::with_start_time(u64::MAX - 1);
    time.advance_ms(1);
    assert_eq!(time.current_time_us(), u64::MAX);

    let mut time = ManualTimeProvider::with_start_time(1);
    time.advance_us(u64::MAX);
    assert_eq!(time.current_time_us(), u64::MAX);
}

/// A manual clock `before_ms` milliseconds ahead of the `u32` millisecond wrap.
fn before_wrap(before_ms: u64) -> ManualTimeProvider {
    ManualTimeProvider::with_start_time((u64::from(u32::MAX) + 1 - before_ms) * 1000)
}

#[test]
fn elapsed_ms_counts_across_the_wrap() {
    let mut time = before_wrap(5);
    time.advance_ms(10);
    assert_eq!(time.elapsed_ms(), 10);
    time.advance_ms(3);
    assert_eq!(time.elapsed_ms(), 3);
}

#[test]
fn elapsed_ms_counts_across_the_wrap_with_a_monotonic_timer() {
    let now_us = core::cell::Cell::new((u64::from(u32::MAX) - 4) * 1000);
    let mut time = MonotonicTimeProvider::new(|| now_us.get());
    now_us.set(now_us.get() + 10_000);
    assert_eq!(time.elapsed_ms(), 10);
}

#[test]
fn elapsed_ms_is_zero_for_a_clock_set_backwards() {
    let mut time = ManualTimeProvider::with_start_time(1_000_000);
    time.set_time_ms(990);
    assert_eq!(time.elapsed_ms(), 0);
    // Counting goes on from the earlier time.
    time.advance_ms(5);
    assert_eq!(time.elapsed_ms(), 5);

    // Backwards across the wrap: from 5 ms after it to 5 ms before it.
    let mut time = before_wrap(0);
    time.advance_ms(5);
    let _ = time.elapsed_ms();
    time.set_time_us((u64::from(u32::MAX) - 4) * 1000);
    assert_eq!(time.elapsed_ms(), 0);
}

#[test]
fn elapsed_ms_splits_the_u32_range_in_half() {
    let half = 1u32 << 31;

    let mut time = ManualTimeProvider::new();
    time.advance_ms(half - 1);
    assert_eq!(time.elapsed_ms(), half - 1);

    let mut time = ManualTimeProvider::new();
    time.advance_ms(half);
    assert_eq!(time.elapsed_ms(), 0);
}
