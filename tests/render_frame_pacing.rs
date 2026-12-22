//! `AnimationFrameRenderer` keeps its frame rate, and `draw_grid` stays in its area.

#[cfg(feature = "animations")]
mod frames {
    use embedded_charts::render::AnimationFrameRenderer;

    const RATES: [u32; 4] = [1, 30, 60, 120];
    /// Uneven steps, none longer than a frame at 120 fps
    const STEPS: [u32; 8] = [1, 7, 3, 8, 2, 5, 4, 6];

    /// Update in uneven steps for `duration` ms after `start`, checking after
    /// every call that exactly the frames that are due have been rendered
    fn run(renderer: &mut AnimationFrameRenderer, fps: u32, start: u32, duration: u32) -> u64 {
        assert!(
            !renderer.update(start),
            "the first call only starts the clock"
        );
        let (mut elapsed, mut frames) = (0, 0u64);
        for step in STEPS.into_iter().cycle() {
            elapsed += step.min(duration - elapsed);
            frames += u64::from(renderer.update(start + elapsed));
            assert_eq!(
                frames,
                u64::from(elapsed) * u64::from(fps) / 1000,
                "{fps} fps after {elapsed} ms from {start}"
            );
            if elapsed == duration {
                break;
            }
        }
        frames
    }

    /// The times, in ms after `start`, of the frames of a call every millisecond
    fn frame_times(renderer: &mut AnimationFrameRenderer, start: u32, duration: u32) -> Vec<u32> {
        (1..=duration)
            .filter(|ms| renderer.update(start + ms))
            .collect()
    }

    #[test]
    fn the_frame_rate_is_right_over_ten_seconds() {
        for fps in RATES {
            let mut renderer = AnimationFrameRenderer::new(fps);
            assert_eq!(run(&mut renderer, fps, 500, 10_000), u64::from(fps) * 10);
        }
    }

    #[test]
    fn a_late_call_is_made_up_for() {
        for fps in RATES {
            // One step of one and a half frames, then two of a third
            let third = 1000 / fps / 3;
            let mut renderer = AnimationFrameRenderer::new(fps);
            renderer.update(0);
            let (mut now, mut frames) = (0, 0u64);
            for step in [9 * third / 2, third, third].into_iter().cycle() {
                now += step;
                frames += u64::from(renderer.update(now));
                let due = u64::from(now) * u64::from(fps) / 1000;
                assert!(
                    frames <= due && due - frames <= 1,
                    "{fps} fps: {frames} of {due} at {now}"
                );
                if now >= 10_000 {
                    break;
                }
            }
        }
    }

    #[test]
    fn a_long_stall_leaves_one_pending_frame() {
        for fps in RATES {
            let mut renderer = AnimationFrameRenderer::new(fps);
            renderer.update(0);
            let now = 60_000;
            let burst: Vec<bool> = (0..5).map(|_| renderer.update(now)).collect();
            assert_eq!(burst, [true, true, false, false, false], "{fps} fps");
            // Then the normal pace again
            let times = frame_times(&mut renderer, now, 10_000);
            assert_eq!(times.len(), fps as usize * 10, "{fps} fps");
            assert!(times.windows(2).all(|w| w[1] - w[0] >= 1000 / fps));
        }
    }

    #[test]
    fn a_new_frame_rate_causes_no_burst_and_no_long_pause() {
        for old in RATES {
            for new in RATES {
                // Change just before a frame of the old rate and in between
                for before in [1000 / old - 1, 500 / old, 2500 / old] {
                    let mut renderer = AnimationFrameRenderer::new(old);
                    renderer.update(0);
                    frame_times(&mut renderer, 0, before);
                    renderer.set_frame_rate(new);
                    let times = frame_times(&mut renderer, before, 3000);
                    let what = format!("{old} to {new} fps after {before} ms: {times:?}");
                    let period = 1000 / new;
                    assert!(times[0] <= period + 1, "{what}");
                    assert!(
                        times.windows(2).all(|w| {
                            let gap = w[1] - w[0];
                            gap == period || gap == period + 1
                        }),
                        "{what}"
                    );
                    assert!(times.len() <= 3 * new as usize + 1, "{what}");
                }
            }
        }
    }

    #[test]
    fn times_at_the_end_of_the_range_do_not_overflow() {
        for fps in RATES {
            let mut renderer = AnimationFrameRenderer::new(fps);
            run(&mut renderer, fps, u32::MAX - 10_000, 10_000);

            // The longest possible step, twice
            let mut renderer = AnimationFrameRenderer::new(fps);
            for _ in 0..2 {
                renderer.update(0);
                assert!(renderer.update(u32::MAX), "{fps} fps");
            }
            assert!(renderer.update(u32::MAX), "{fps} fps: pending frame");
            assert!(!renderer.update(u32::MAX), "{fps} fps");
        }
    }
}
