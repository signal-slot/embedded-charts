//! `AnimationFrameRenderer::update`: the unchecked addition, and the frames
//! reported after a pause. See `README.md` next to this file.
//!
//! Copy to the repository root's `tests/` and run it in release, without and
//! with overflow checks:
//!
//! ```text
//! cp tests/no-std-run/findings/frame-timer/frame_timer.rs tests/
//! CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=false cargo test --release --test frame_timer -- --nocapture --test-threads=1
//! CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true cargo test --release --test frame_timer -- --nocapture --test-threads=1
//! rm tests/frame_timer.rs
//! ```

#![cfg(feature = "animations")]

use embedded_charts::render::AnimationFrameRenderer;

/// Suspicion 1, smallest calls. The third time is earlier than the second, as
/// when the `u32` millisecond clock wraps.
#[test]
fn a_due_frame_after_the_clock_went_back() {
    let mut frames = AnimationFrameRenderer::new(1); // one frame per 1000 ms
    frames.update(0);
    frames.update(u32::MAX);
    frames.update(0);
    let due = frames.update(2001); // 2001 ms later
    println!("suspicion 1, smallest calls: update(2001) = {due}");
    assert!(due, "a frame is due");
}

/// Suspicion 1 with a clock that only counts up and wraps. The caller comes
/// every 100 ms, slower than 60 fps, so every call after the first is due. The
/// run covers two wraps of the clock (99 days of device time).
#[test]
fn a_slow_caller_across_two_clock_wraps() {
    const STEP: u32 = 100;
    let mut frames = AnimationFrameRenderer::new(60);
    let mut now = 0u32;
    frames.update(now);
    let calls = 2 * (1u64 << 32) / u64::from(STEP);
    for call in 1..=calls {
        let before = now;
        now = now.wrapping_add(STEP);
        let due = frames.update(now);
        // The step over the wrap itself counts as 0; the backlog of the slow
        // caller still makes that call due.
        if !due {
            println!(
                "suspicion 1, wrapping clock: call {call}, update({now}) after {before} = false"
            );
        }
        assert!(due, "call {call}: a frame is due");
    }
    println!("suspicion 1, wrapping clock: all {calls} calls true");
}

/// Suspicion 2. This only reports the count: nothing documents another one.
#[test]
fn calls_that_return_true_after_one_second_without_a_call() {
    let mut frames = AnimationFrameRenderer::new(60);
    frames.update(0);
    let mut count = 0;
    while frames.update(1000) {
        count += 1;
    }
    println!("suspicion 2: {count} calls in a row return true at the same time value");
}
