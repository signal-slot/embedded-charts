//! Elapsed time over several calls, with a timer the test can set.
//!
//! Integer arithmetic only, so the tests hold for every math backend.

use core::cell::Cell;
use embedded_charts::time::{ManualTimeProvider, MonotonicTimeProvider, TimeProvider};

#[test]
fn monotonic_elapsed_ms_counts_from_the_last_call() {
    let now_us = Cell::new(5_000_000_u64);
    let mut provider = MonotonicTimeProvider::new(|| now_us.get());

    now_us.set(now_us.get() + 10_000);
    assert_eq!(provider.elapsed_ms(), 10);
    now_us.set(now_us.get() + 3_000);
    assert_eq!(provider.elapsed_ms(), 3);
}

#[test]
fn monotonic_elapsed_us_counts_from_the_last_call() {
    let now_us = Cell::new(5_000_000_u64);
    let mut provider = MonotonicTimeProvider::new(|| now_us.get());

    now_us.set(now_us.get() + 10_000);
    assert_eq!(provider.elapsed_us(), 10_000);
    now_us.set(now_us.get() + 3_000);
    assert_eq!(provider.elapsed_us(), 3_000);
}

#[test]
fn from_ticks_counts_from_the_tick_count_at_construction() {
    let ticks = Cell::new(5_000_u64);
    let mut provider = MonotonicTimeProvider::<fn() -> u64>::from_ticks(|| ticks.get(), 1_000);

    ticks.set(ticks.get() + 10);
    assert_eq!(provider.elapsed_ms(), 10);
    assert_eq!(provider.elapsed_us(), 10_000);
}

#[test]
fn manual_set_time_replaces_the_current_time() {
    let mut provider = ManualTimeProvider::new();

    provider.set_time_ms(990);
    assert_eq!(provider.current_time_us(), 990_000);
    assert_eq!(provider.current_time_ms(), 990);

    // Backwards, and not a whole number of milliseconds.
    provider.set_time_us(123_456);
    assert_eq!(provider.current_time_us(), 123_456);
    assert_eq!(provider.current_time_ms(), 123);
}

#[test]
fn manual_last_times_start_at_the_start_time() {
    let provider = ManualTimeProvider::new();
    assert_eq!(provider.last_time_ms(), 0);
    assert_eq!(provider.last_time_us(), 0);

    let provider = ManualTimeProvider::with_start_time(5_000_999);
    assert_eq!(provider.last_time_ms(), 5_000);
    assert_eq!(provider.last_time_us(), 5_000_999);
}

#[test]
fn manual_update_last_time_ms_sets_where_elapsed_ms_counts_from() {
    let mut provider = ManualTimeProvider::new();
    provider.set_time_ms(100);

    provider.update_last_time_ms(40);
    assert_eq!(provider.last_time_ms(), 40);
    assert_eq!(provider.last_time_us(), 0);
    assert_eq!(provider.current_time_ms(), 100);

    assert_eq!(provider.elapsed_ms(), 60);
    assert_eq!(provider.last_time_ms(), 100);
}

#[test]
fn manual_update_last_time_us_sets_where_elapsed_us_counts_from() {
    let mut provider = ManualTimeProvider::new();
    provider.set_time_us(100_000);

    provider.update_last_time_us(40_000);
    assert_eq!(provider.last_time_us(), 40_000);
    assert_eq!(provider.last_time_ms(), 0);
    assert_eq!(provider.current_time_us(), 100_000);

    assert_eq!(provider.elapsed_us(), 60_000);
    assert_eq!(provider.last_time_us(), 100_000);
}

/// No test here has an upper time limit, so a loaded machine cannot fail it.
#[cfg(feature = "std")]
mod std_provider {
    use embedded_charts::time::{StdTimeProvider, TimeProvider};
    use std::thread::sleep;
    use std::time::Duration;

    const NAP_MS: u32 = 20;
    const NAP: Duration = Duration::from_millis(NAP_MS as u64);

    #[test]
    fn current_times_do_not_go_backwards() {
        let provider = StdTimeProvider::new();
        let mut last = (provider.current_time_ms(), provider.current_time_us());
        for _ in 0..1_000 {
            let now = (provider.current_time_ms(), provider.current_time_us());
            assert!(now.0 >= last.0 && now.1 >= last.1, "{now:?} after {last:?}");
            last = now;
        }
    }

    #[test]
    fn current_ms_and_us_are_the_same_clock() {
        let provider = StdTimeProvider::new();
        sleep(NAP);
        // The microseconds are read between two millisecond readings, so they
        // lie between them however long each step takes.
        let before = provider.current_time_ms();
        let us = provider.current_time_us();
        let after = provider.current_time_ms();
        assert!(before >= NAP_MS);
        assert!(u64::from(before) <= us / 1_000);
        assert!(us / 1_000 <= u64::from(after));
    }

    #[test]
    fn elapsed_is_at_least_the_time_slept() {
        let mut provider = StdTimeProvider::new();
        provider.reset();
        sleep(NAP);
        assert!(provider.elapsed_ms() >= NAP_MS);
        assert!(provider.elapsed_us() >= u64::from(NAP_MS) * 1_000);
    }

    #[test]
    fn last_times_are_the_ones_recorded() {
        let mut provider = StdTimeProvider::new();
        assert_eq!(provider.last_time_ms(), 0);
        assert_eq!(provider.last_time_us(), 0);

        provider.update_last_time_ms(12_345);
        provider.update_last_time_us(67_890);
        assert_eq!(provider.last_time_ms(), 12_345);
        assert_eq!(provider.last_time_us(), 67_890);
    }
}
