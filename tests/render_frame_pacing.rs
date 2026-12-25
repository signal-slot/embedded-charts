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
            const LONGEST: u32 = u32::MAX / 2;
            let mut renderer = AnimationFrameRenderer::new(fps);
            for _ in 0..2 {
                renderer.update(0);
                assert!(renderer.update(LONGEST), "{fps} fps");
            }
            assert!(renderer.update(LONGEST), "{fps} fps: pending frame");
            assert!(!renderer.update(LONGEST), "{fps} fps");
        }
    }
}

mod grid {
    use core::convert::Infallible;
    use embedded_charts::{
        render::ChartRenderer,
        style::{LinePattern, LineStyle},
    };
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
    use std::collections::BTreeSet;

    /// Keeps every pixel drawn, wherever it is
    #[derive(Default)]
    struct Canvas(BTreeSet<(i32, i32)>);

    impl Dimensions for Canvas {
        fn bounding_box(&self) -> Rectangle {
            Rectangle::new(Point::new(-50, -50), Size::new(200, 200))
        }
    }

    impl DrawTarget for Canvas {
        type Color = Rgb565;
        type Error = Infallible;

        fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
            &mut self,
            pixels: I,
        ) -> Result<(), Infallible> {
            self.0.extend(pixels.into_iter().map(|p| (p.0.x, p.0.y)));
            Ok(())
        }
    }

    fn grid(area: Rectangle, spacing: Size, style: &LineStyle<Rgb565>) -> BTreeSet<(i32, i32)> {
        let mut canvas = Canvas::default();
        ChartRenderer::draw_grid(area, spacing, style, &mut canvas).unwrap();
        canvas.0
    }

    #[test]
    fn draw_grid_stays_inside_its_area() {
        let solid = LineStyle::solid(Rgb565::RED).width(1);
        let sizes = [0, 1, 2, 10, 11, 40, 41];
        let spacings = [0, 1, 3, 5, 10, 39, 40, 100];
        for origin in [Point::zero(), Point::new(7, 13), Point::new(-21, -4)] {
            for (width, height) in sizes.into_iter().flat_map(|w| sizes.map(|h| (w, h))) {
                for (dx, dy) in spacings.into_iter().flat_map(|x| spacings.map(|y| (x, y))) {
                    let area = Rectangle::new(origin, Size::new(width, height));
                    let (width, height) = (width as i32, height as i32);
                    // Lines every `spacing` pixels, all of them inside the area
                    let on_line = |at: i32, spacing: u32| spacing > 0 && at % spacing as i32 == 0;
                    let expected: BTreeSet<_> = (0..width)
                        .flat_map(|x| (0..height).map(move |y| (x, y)))
                        .filter(|&(x, y)| on_line(x, dx) || on_line(y, dy))
                        .map(|(x, y)| (origin.x + x, origin.y + y))
                        .collect();
                    let spacing = Size::new(dx, dy);
                    assert_eq!(grid(area, spacing, &solid), expected, "{area:?} {spacing}");

                    for pattern in [
                        LinePattern::Dashed,
                        LinePattern::Dotted,
                        LinePattern::DashDot,
                    ] {
                        let style = solid.pattern(pattern);
                        let drawn = grid(area, spacing, &style);
                        assert!(drawn.is_subset(&expected), "{area:?} {spacing}");
                    }
                }
            }
        }
    }
}
