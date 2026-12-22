//! `AnimationFrameRenderer` loses no time when the millisecond clock wraps.

#![cfg(feature = "animations")]

use embedded_charts::render::AnimationFrameRenderer;

const RATES: [u32; 4] = [1, 30, 60, 120];

/// The answers of `update` for a clock that starts at `start` and advances in
/// uneven steps for more than ten seconds
fn frames(fps: u32, start: u32) -> Vec<bool> {
    let mut renderer = AnimationFrameRenderer::new(fps);
    let mut now = start;
    let mut frames = vec![renderer.update(now)];
    // Short steps, a step of a few frames and a stall
    for step in [1, 7, 3, 40, 16, 17, 250, 5].into_iter().cycle().take(300) {
        now = now.wrapping_add(step);
        frames.push(renderer.update(now));
    }
    frames
}

#[test]
fn the_frames_across_the_wrap_are_the_same_as_from_zero() {
    for fps in RATES {
        // The wrap falls inside a short step, a long step and on a step's end
        for before in [1, 100, 101, 300, 339] {
            assert_eq!(
                frames(fps, u32::MAX - before),
                frames(fps, 0),
                "{fps} fps from u32::MAX - {before}"
            );
        }
    }
}

/// The frames of a call every millisecond for one second after `start`
fn one_second(renderer: &mut AnimationFrameRenderer, start: u32) -> usize {
    (1..=1000)
        .filter(|&ms| renderer.update(start.wrapping_add(ms)))
        .count()
}

#[test]
fn a_clock_that_goes_back_counts_no_time() {
    for fps in RATES {
        // In the middle of the range and back across the wrap
        for now in [5_000, 0] {
            let mut renderer = AnimationFrameRenderer::new(fps);
            renderer.update(now);
            let back = now.wrapping_sub(1);
            assert!(!renderer.update(back), "{fps} fps back from {now}");
            // Time counts again from the new value
            assert_eq!(one_second(&mut renderer, back), fps as usize);
        }
    }
}

#[test]
fn a_jump_of_half_the_range_is_the_longest_step() {
    const HALF: u32 = u32::MAX / 2;
    for fps in RATES {
        for start in [0, 1_000, u32::MAX - 100] {
            // A stall: one frame now, one pending
            let mut renderer = AnimationFrameRenderer::new(fps);
            renderer.update(start);
            let now = start.wrapping_add(HALF);
            let burst = [(); 3].map(|()| renderer.update(now));
            assert_eq!(burst, [true, true, false], "{fps} fps from {start}");
            assert_eq!(one_second(&mut renderer, now), fps as usize);

            // One millisecond more reads as a clock that went backwards
            let mut renderer = AnimationFrameRenderer::new(fps);
            renderer.update(start);
            let now = start.wrapping_add(HALF + 1);
            assert!(!renderer.update(now), "{fps} fps from {start}");
            assert_eq!(one_second(&mut renderer, now), fps as usize);
        }
    }
}
