//! Time abstraction layer for animation systems.
//!
//! This module provides a time abstraction that works in both std and no_std environments.
//! It allows the animation system to work with different timer sources while maintaining
//! a consistent API.
//!
//! # Wraps
//!
//! [`Microseconds`] is a `u64`; [`Milliseconds`] is a `u32` and wraps after
//! 2^32 ms, about 49.7 days. The providers here count in microseconds and give
//! milliseconds as whole microseconds divided by 1000, keeping the low 32 bits.
//!
//! [`TimeProvider::elapsed_ms`] counts across that millisecond wrap if it is
//! called often enough. A wrap of the raw hardware timer behind a
//! [`MonotonicTimeProvider`] is not handled: see that type.

/// Time value in milliseconds.
///
/// Wraps to 0 after [`u32::MAX`], that is every 2^32 ms (about 49.7 days).
pub type Milliseconds = u32;

/// Time value in microseconds.
pub type Microseconds = u64;

/// Trait for providing time information to the animation system.
///
/// This trait abstracts time operations to support both std and no_std environments.
/// Implementations can use system clocks, hardware timers, or external time sources.
pub trait TimeProvider {
    /// Get the current time in milliseconds since some reference point.
    ///
    /// The reference point doesn't matter as long as it's consistent.
    /// This is typically used for calculating elapsed time between calls.
    /// The value wraps to 0 after [`u32::MAX`]; [`elapsed_ms`](Self::elapsed_ms)
    /// relies on an implementation wrapping there and not stopping.
    fn current_time_ms(&self) -> Milliseconds;

    /// Get the current time in microseconds since some reference point.
    ///
    /// This provides higher precision timing for fine-grained animations.
    /// The reference point should be the same as `current_time_ms()`.
    fn current_time_us(&self) -> Microseconds;

    /// Calculate elapsed time in milliseconds since the last call.
    ///
    /// The last time is the one recorded by the previous `elapsed_ms()` or
    /// [`reset`](Self::reset); before either, the providers in this module
    /// count from their creation. [`elapsed_us`](Self::elapsed_us) keeps its
    /// own record, so calling one does not affect the other. Both ends are
    /// whole milliseconds, so the results of successive calls add up without
    /// losing the fractions, and a step shorter than 1 ms can give 0 or 1.
    ///
    /// [`Milliseconds`] wraps after about 49.7 days, so the result is the
    /// wrapping difference `current - last` when that is less than half the
    /// `u32` range (2^31 ms, about 24.8 days), and 0 otherwise. A step across
    /// the wrap is therefore counted, as long as the calls are less than
    /// 2^31 ms apart. After a longer gap the result is wrong: it is 0, or,
    /// from 2^32 ms on, can be the gap with whole wraps of 2^32 ms removed.
    /// A clock that goes backwards by up to 2^31 ms gives 0; one that goes
    /// back further looks like a step across the wrap and gives a positive
    /// result. Either way the earlier time is recorded, and counting goes on
    /// from it.
    fn elapsed_ms(&mut self) -> Milliseconds {
        let current = self.current_time_ms();
        let last = self.last_time_ms();
        self.update_last_time_ms(current);
        let delta = current.wrapping_sub(last);
        if delta <= Milliseconds::MAX / 2 {
            delta
        } else {
            0
        }
    }

    /// Calculate elapsed time in microseconds since the last call.
    ///
    /// The last time is the one recorded by the previous `elapsed_us()` or
    /// [`reset`](Self::reset); before either, the providers in this module
    /// count from their creation. [`elapsed_ms`](Self::elapsed_ms) keeps its
    /// own record.
    ///
    /// The result is `current - last`, or 0 if the clock has gone backwards,
    /// for example because a raw timer wrapped. There is no wrap handling: the
    /// time since the last call is then lost, and counting goes on from the
    /// earlier time.
    fn elapsed_us(&mut self) -> Microseconds {
        let current = self.current_time_us();
        let last = self.last_time_us();
        self.update_last_time_us(current);
        current.saturating_sub(last)
    }

    /// Get the last recorded time in milliseconds.
    ///
    /// This is used internally by `elapsed_ms()`.
    fn last_time_ms(&self) -> Milliseconds;

    /// Get the last recorded time in microseconds.
    ///
    /// This is used internally by `elapsed_us()`.
    fn last_time_us(&self) -> Microseconds;

    /// Update the last recorded time in milliseconds.
    ///
    /// This is used internally by `elapsed_ms()` and `reset()`.
    fn update_last_time_ms(&mut self, time: Milliseconds);

    /// Update the last recorded time in microseconds.
    ///
    /// This is used internally by `elapsed_us()` and `reset()`.
    fn update_last_time_us(&mut self, time: Microseconds);

    /// Reset the time provider to start fresh timing.
    ///
    /// This records the current time as the last time of both
    /// [`elapsed_ms`](Self::elapsed_ms) and [`elapsed_us`](Self::elapsed_us),
    /// which then count from this moment. The clock itself is not changed:
    /// `current_time_ms()` and `current_time_us()` do not restart at 0.
    fn reset(&mut self) {
        let current_ms = self.current_time_ms();
        let current_us = self.current_time_us();
        self.update_last_time_ms(current_ms);
        self.update_last_time_us(current_us);
    }
}

/// A monotonic time provider for no_std environments.
///
/// This implementation uses a user-provided timer function to get the current time.
/// It's designed to work with hardware timers or other monotonic time sources.
///
/// The provider keeps no count of its own: every reading is what the timer
/// function returns at that moment, so the provider needs no polling to keep
/// time. It does not extend a narrow hardware counter. A 32-bit microsecond
/// counter wraps after about 71.6 minutes, and the time reported then jumps
/// back: an elapsed call that sees the lower value returns 0 (see
/// [`TimeProvider::elapsed_ms`] for steps back of more than 2^31 ms), and one
/// made a full period or more after the last can return too little. Such a
/// counter has to be extended to 64 bits inside the timer function, which must
/// then run at least once per period of the counter: if only the provider calls
/// it, read the time at least that often.
#[derive(Debug)]
pub struct MonotonicTimeProvider<F>
where
    F: Fn() -> Microseconds,
{
    /// Function to get current time in microseconds.
    timer_fn: F,
    /// Last recorded time in milliseconds.
    last_ms: Milliseconds,
    /// Last recorded time in microseconds.
    last_us: Microseconds,
}

impl<F> MonotonicTimeProvider<F>
where
    F: Fn() -> Microseconds,
{
    /// Create a new monotonic time provider with the given timer function.
    ///
    /// The timer function should return the current time in microseconds
    /// from a monotonic source (e.g., hardware timer, system tick counter).
    /// It must not wrap before [`u64::MAX`]. It is called once here and again
    /// for every reading of the time.
    ///
    /// # Example
    ///
    /// ```rust
    /// use embedded_charts::time::MonotonicTimeProvider;
    ///
    /// // Example with a hypothetical hardware timer
    /// fn hardware_timer_get_us() -> u64 {
    ///     // Mock implementation - in real use, this would read from hardware
    ///     1000
    /// }
    ///
    /// let timer = MonotonicTimeProvider::new(|| {
    ///     // Get microseconds from hardware timer
    ///     hardware_timer_get_us()
    /// });
    /// ```
    pub fn new(timer_fn: F) -> Self {
        let current_us = timer_fn();
        Self {
            timer_fn,
            last_ms: (current_us / 1000) as Milliseconds,
            last_us: current_us,
        }
    }

    /// Create a new monotonic time provider with a tick-based timer.
    ///
    /// This is useful when you have a timer that increments at a known frequency.
    ///
    /// # Arguments
    ///
    /// * `get_ticks` - Function that returns the current tick count. It should
    ///   not wrap before [`u64::MAX`]; a narrower counter has to be extended
    ///   first, as described for [`MonotonicTimeProvider`].
    /// * `ticks_per_second` - Number of ticks per second (timer frequency), in
    ///   whole hertz, so at most `u32::MAX` (about 4.29 GHz). With 0 the
    ///   provider always reports time 0.
    ///
    /// The tick count is converted to whole microseconds, rounded down. The
    /// whole count is converted each time, so the rounding does not add up,
    /// whether or not the frequency divides evenly. If the result does not fit
    /// [`Microseconds`], it stays at `u64::MAX`, and the time stops there.
    ///
    /// A slow timer advances in steps of one tick (at 1 Hz, by a whole second
    /// at a time). Above 1 MHz several ticks make up one microsecond, so two
    /// readings can be equal although the counter has moved.
    ///
    /// The type parameter of `MonotonicTimeProvider` in front of `from_ticks`
    /// is not used by it and cannot be inferred, so it has to be written out;
    /// any function type such as `fn() -> u64` will do.
    ///
    /// # Example
    ///
    /// ```rust
    /// use embedded_charts::time::{MonotonicTimeProvider, TimeProvider};
    ///
    /// // Stand-in for reading a hardware counter; it always returns 5000 ticks
    /// fn hardware_timer_get_ticks() -> u64 {
    ///     5_000
    /// }
    ///
    /// // A 1 MHz timer (1,000,000 ticks per second)
    /// let mut timer =
    ///     MonotonicTimeProvider::<fn() -> u64>::from_ticks(hardware_timer_get_ticks, 1_000_000);
    /// assert_eq!(timer.current_time_ms(), 5);
    ///
    /// // Milliseconds since the previous call (here: since creation)
    /// let elapsed_ms = timer.elapsed_ms();
    /// assert_eq!(elapsed_ms, 0); // the stand-in counter does not advance
    /// ```
    ///
    /// A frequency that does not divide into whole microseconds:
    ///
    /// ```rust
    /// use embedded_charts::time::{MonotonicTimeProvider, TimeProvider};
    ///
    /// // Mock hardware timer function
    /// fn hardware_timer_get_ticks() -> u64 {
    ///     // Mock implementation - in real use, this would read from hardware
    ///     49_152
    /// }
    ///
    /// // A 32.768 kHz timer (32,768 ticks per second)
    /// let timer = MonotonicTimeProvider::<fn() -> u64>::from_ticks(hardware_timer_get_ticks, 32_768);
    ///
    /// assert_eq!(timer.current_time_us(), 1_500_000);
    /// assert_eq!(timer.current_time_ms(), 1500);
    /// ```
    pub fn from_ticks<G>(
        get_ticks: G,
        ticks_per_second: u32,
    ) -> MonotonicTimeProvider<impl Fn() -> Microseconds>
    where
        G: Fn() -> u64,
    {
        let timer_fn = move || {
            let ticks = get_ticks();
            let rate = u64::from(ticks_per_second);
            if rate == 0 {
                return 0;
            }
            // Whole seconds and the remainder are converted separately so that
            // `ticks * 1_000_000` cannot overflow. The remainder is below
            // `u32::MAX`, so its product fits in `u64`.
            (ticks / rate)
                .saturating_mul(1_000_000)
                .saturating_add(ticks % rate * 1_000_000 / rate)
        };

        let current_us = timer_fn();
        MonotonicTimeProvider {
            timer_fn,
            last_ms: (current_us / 1000) as Milliseconds,
            last_us: current_us,
        }
    }
}

impl<F> TimeProvider for MonotonicTimeProvider<F>
where
    F: Fn() -> Microseconds,
{
    fn current_time_ms(&self) -> Milliseconds {
        ((self.timer_fn)() / 1000) as Milliseconds
    }

    fn current_time_us(&self) -> Microseconds {
        (self.timer_fn)()
    }

    fn last_time_ms(&self) -> Milliseconds {
        self.last_ms
    }

    fn last_time_us(&self) -> Microseconds {
        self.last_us
    }

    fn update_last_time_ms(&mut self, time: Milliseconds) {
        self.last_ms = time;
    }

    fn update_last_time_us(&mut self, time: Microseconds) {
        self.last_us = time;
    }
}

/// A simple time provider for testing and simulation.
///
/// This provider allows manual control of time, useful for testing animations
/// or when you want to control timing externally.
///
/// The time is kept in microseconds. Changing it does not touch the last times
/// of [`elapsed_ms`](TimeProvider::elapsed_ms) and
/// [`elapsed_us`](TimeProvider::elapsed_us), so the next call measures from the
/// previous one, whether the time was advanced or set.
#[derive(Debug, Clone)]
pub struct ManualTimeProvider {
    /// Current time in microseconds.
    current_us: Microseconds,
    /// Last recorded time in milliseconds.
    last_ms: Milliseconds,
    /// Last recorded time in microseconds.
    last_us: Microseconds,
}

impl ManualTimeProvider {
    /// Create a new manual time provider starting at time zero.
    pub fn new() -> Self {
        Self {
            current_us: 0,
            last_ms: 0,
            last_us: 0,
        }
    }

    /// Create a new manual time provider starting at the specified time,
    /// in microseconds. Elapsed time is counted from there.
    pub fn with_start_time(start_us: Microseconds) -> Self {
        Self {
            current_us: start_us,
            last_ms: (start_us / 1000) as Milliseconds,
            last_us: start_us,
        }
    }

    /// Advance time by the specified number of milliseconds.
    ///
    /// The time stops at `u64::MAX` microseconds instead of overflowing.
    pub fn advance_ms(&mut self, delta_ms: Milliseconds) {
        self.advance_us((delta_ms as Microseconds) * 1000);
    }

    /// Advance time by the specified number of microseconds.
    ///
    /// The time stops at `u64::MAX` microseconds instead of overflowing.
    pub fn advance_us(&mut self, delta_us: Microseconds) {
        self.current_us = self.current_us.saturating_add(delta_us);
    }

    /// Set the current time to the specified value in microseconds.
    pub fn set_time_us(&mut self, time_us: Microseconds) {
        self.current_us = time_us;
    }

    /// Set the current time to the specified value in milliseconds.
    ///
    /// This sets the microsecond time to `time_ms * 1000`, at most `u32::MAX`
    /// milliseconds. It does not move on past the millisecond wrap: setting a
    /// small value after a large one puts the clock backwards, which
    /// [`elapsed_us`](TimeProvider::elapsed_us) reports as 0 and
    /// [`elapsed_ms`](TimeProvider::elapsed_ms) takes for a step across the
    /// wrap if it is more than 2^31 ms. Use [`advance_ms`](Self::advance_ms)
    /// to cross the wrap.
    pub fn set_time_ms(&mut self, time_ms: Milliseconds) {
        self.current_us = (time_ms as Microseconds) * 1000;
    }
}

impl Default for ManualTimeProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl TimeProvider for ManualTimeProvider {
    fn current_time_ms(&self) -> Milliseconds {
        (self.current_us / 1000) as Milliseconds
    }

    fn current_time_us(&self) -> Microseconds {
        self.current_us
    }

    fn last_time_ms(&self) -> Milliseconds {
        self.last_ms
    }

    fn last_time_us(&self) -> Microseconds {
        self.last_us
    }

    fn update_last_time_ms(&mut self, time: Milliseconds) {
        self.last_ms = time;
    }

    fn update_last_time_us(&mut self, time: Microseconds) {
        self.last_us = time;
    }
}

/// Standard library time provider using `std::time::Instant`.
///
/// This provider uses the system's monotonic clock and is only available
/// when the `std` feature is enabled.
///
/// Time starts at 0 when the provider is created. The millisecond value wraps
/// after about 49.7 days, as described for [`Milliseconds`].
#[cfg(feature = "std")]
#[derive(Debug)]
pub struct StdTimeProvider {
    /// Reference point for time calculations.
    start_time: std::time::Instant,
    /// Last recorded time in milliseconds.
    last_ms: Milliseconds,
    /// Last recorded time in microseconds.
    last_us: Microseconds,
}

#[cfg(feature = "std")]
impl StdTimeProvider {
    /// Create a new standard library time provider.
    pub fn new() -> Self {
        let now = std::time::Instant::now();
        Self {
            start_time: now,
            last_ms: 0,
            last_us: 0,
        }
    }
}

#[cfg(feature = "std")]
impl Default for StdTimeProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "std")]
impl TimeProvider for StdTimeProvider {
    fn current_time_ms(&self) -> Milliseconds {
        self.start_time.elapsed().as_millis() as Milliseconds
    }

    fn current_time_us(&self) -> Microseconds {
        self.start_time.elapsed().as_micros() as Microseconds
    }

    fn last_time_ms(&self) -> Milliseconds {
        self.last_ms
    }

    fn last_time_us(&self) -> Microseconds {
        self.last_us
    }

    fn update_last_time_ms(&mut self, time: Milliseconds) {
        self.last_ms = time;
    }

    fn update_last_time_us(&mut self, time: Microseconds) {
        self.last_us = time;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_manual_time_provider() {
        let mut provider = ManualTimeProvider::new();

        assert_eq!(provider.current_time_ms(), 0);
        assert_eq!(provider.current_time_us(), 0);

        provider.advance_ms(100);
        assert_eq!(provider.current_time_ms(), 100);
        assert_eq!(provider.current_time_us(), 100_000);

        provider.advance_us(500);
        assert_eq!(provider.current_time_ms(), 100);
        assert_eq!(provider.current_time_us(), 100_500);
    }

    #[test]
    fn test_manual_time_provider_elapsed() {
        let mut provider = ManualTimeProvider::new();

        // First call should return 0 (no time has passed)
        assert_eq!(provider.elapsed_ms(), 0);

        provider.advance_ms(50);
        assert_eq!(provider.elapsed_ms(), 50);

        provider.advance_ms(25);
        assert_eq!(provider.elapsed_ms(), 25);
    }

    #[test]
    fn test_monotonic_time_provider() {
        use core::cell::RefCell;

        let counter = RefCell::new(0u64);
        let timer_fn = || {
            let mut c = counter.borrow_mut();
            *c += 1000; // Advance by 1ms each call
            *c
        };

        let provider = MonotonicTimeProvider::new(timer_fn);

        let first_time = provider.current_time_us();
        let second_time = provider.current_time_us();

        assert!(second_time > first_time);
        assert_eq!(second_time - first_time, 1000); // 1ms difference
    }

    // #[test]
    // fn test_monotonic_time_provider_from_ticks() {
    //     // TODO: Fix type inference issues with closure types
    //     // This test is temporarily disabled due to complex type inference
    // }

    #[cfg(feature = "std")]
    #[test]
    fn test_std_time_provider() {
        let provider = StdTimeProvider::new();

        let first_time = provider.current_time_ms();
        std::thread::sleep(std::time::Duration::from_millis(10));
        let second_time = provider.current_time_ms();

        assert!(second_time >= first_time + 10);
    }

    #[test]
    fn test_time_provider_reset() {
        let mut provider = ManualTimeProvider::new();

        provider.advance_ms(100);
        let _ = provider.elapsed_ms(); // This should be 100

        provider.advance_ms(50);
        provider.reset();

        provider.advance_ms(25);
        let elapsed = provider.elapsed_ms();

        assert_eq!(elapsed, 25); // Should only count from reset point
    }
}
