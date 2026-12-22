//! Animations end exactly on their target, and the progress of
//! `TimeBasedProgress` is not 100 before the duration is reached.
//!
//! The animation code is `f32` and integer arithmetic only, the same on every
//! math backend, so all comparisons are exact.

#![cfg(feature = "animations")]

use embedded_charts::animation::{
    ChartAnimator, EasingFunction, Interpolatable, MultiStateAnimator, TimeBasedProgress,
};
use embedded_charts::data::point::{IntPoint, Point2D};
use embedded_charts::data::series::StaticDataSeries;
use embedded_charts::time::ManualTimeProvider;

type Values = heapless::Vec<f32, 4>;
type Series = StaticDataSeries<Point2D, 256>;

const EASINGS: [EasingFunction; 4] = [
    EasingFunction::Linear,
    EasingFunction::EaseIn,
    EasingFunction::EaseOut,
    EasingFunction::EaseInOut,
];

fn clock(ms: u32) -> ManualTimeProvider {
    let mut clock = ManualTimeProvider::new();
    clock.set_time_ms(ms);
    clock
}

fn values(items: &[f32]) -> Values {
    Values::from_slice(items).unwrap()
}

fn series(points: &[(f32, f32)]) -> Series {
    let mut series = Series::new();
    for &(x, y) in points {
        series.push(Point2D::new(x, y)).unwrap();
    }
    series
}

/// The progress `elapsed` ms after the start, by both ways of asking.
fn progress_at(mut timeline: TimeBasedProgress, elapsed: u32) -> (u8, u8) {
    let by_elapsed = timeline.progress_from_elapsed(elapsed);
    assert_eq!(timeline.progress_from_time(&clock(0)), 0);
    let by_time = timeline.progress_from_time(&clock(elapsed));
    (by_elapsed, by_time)
}

// --- progress before the duration is reached -------------------------------

#[test]
fn progress_is_below_100_one_ms_before_a_long_duration_ends() {
    let timeline = TimeBasedProgress::new(16_777_217);
    assert_eq!(progress_at(timeline, 16_777_216), (99, 99));

    let mut timeline = TimeBasedProgress::new(16_777_217);
    timeline.progress_from_time(&clock(0));
    assert!(!timeline.is_complete(&clock(16_777_216)));

    let timeline = TimeBasedProgress::new(1 << 31);
    assert_eq!(progress_at(timeline, u32::MAX / 2), (99, 99));
}

#[test]
fn looping_progress_is_below_100_one_ms_before_a_long_cycle_ends() {
    let timeline = TimeBasedProgress::new_looping(16_777_217);
    assert_eq!(progress_at(timeline, 16_777_216), (99, 99));

    let timeline = TimeBasedProgress::new_looping(u32::MAX);
    assert_eq!(timeline.progress_from_elapsed(u32::MAX - 1), 99);
}

// --- percentages are rounded down, not one low -----------------------------

#[test]
fn every_whole_percent_of_the_duration_is_reported_exactly() {
    for looping in [false, true] {
        for elapsed in 0..100 {
            let mut timeline = TimeBasedProgress::new(100);
            timeline.set_looping(looping);
            let expected = elapsed as u8;
            assert_eq!(progress_at(timeline, elapsed), (expected, expected));
        }
    }
}

#[test]
fn progress_is_the_percentage_rounded_down() {
    for duration in [1, 3, 7, 100, 999, 1000, 4096, 16_777_217, 1 << 31, u32::MAX] {
        for part in 0..=200u64 {
            let elapsed = (u64::from(duration - 1) * part / 200) as u32;
            let expected = (u64::from(elapsed) * 100 / u64::from(duration)) as u8;
            for looping in [false, true] {
                let mut timeline = TimeBasedProgress::new(duration);
                timeline.set_looping(looping);
                assert_eq!(
                    timeline.progress_from_elapsed(elapsed),
                    expected,
                    "{elapsed} of {duration} ms, looping {looping}"
                );
            }
        }
    }
}

// --- integer end values ----------------------------------------------------

#[test]
fn integer_animations_end_on_the_target() {
    let cases = [(0, 16_777_219), (i32::MIN, -1), (16_777_219, -2)];
    for (from, to) in cases {
        assert_eq!(from.interpolate(to, 1.0), Some(to));
        let start = IntPoint::new(from, to);
        let end = IntPoint::new(to, from);
        assert_eq!(start.interpolate(end, 1.0), Some(end));
        for easing in EASINGS {
            let animator = ChartAnimator::new(from, to, easing);
            assert_eq!(animator.value_at(100), Some(to), "{easing:?}");
            let animator = ChartAnimator::new(start, end, easing);
            assert_eq!(animator.value_at(100), Some(end), "{easing:?}");
        }
    }
}

// --- float end values ------------------------------------------------------

#[test]
fn f32_animations_end_on_the_target() {
    for (from, to) in [(-0.2f32, 0.1f32), (1e20, 1.0), (1.0, 1e-20)] {
        for easing in EASINGS {
            let animator = ChartAnimator::new(from, to, easing);
            assert_eq!(animator.value_at(100), Some(to), "{from} {easing:?}");
            let mut out = 0.0;
            assert!(animator.value_into(100, &mut out));
            assert_eq!(out, to, "{from} {easing:?}");

            let mut keyframes = MultiStateAnimator::<f32, 3>::new();
            keyframes.add_keyframe(0, from, easing).unwrap();
            keyframes.add_keyframe(100, to, easing).unwrap();
            assert_eq!(keyframes.value_at(100), Some(to));
        }
    }
}

#[test]
fn point_vec_and_series_animations_end_on_the_target() {
    let from = Point2D::new(-0.2, 1e20);
    let to = Point2D::new(0.1, 1.0);
    assert_eq!(from.interpolate(to, 1.0), Some(to));

    let start = values(&[-0.2, 1e20]);
    let end = values(&[0.1, 1.0, 7.0]);
    // The shorter length is kept at the end as everywhere else.
    let animator = ChartAnimator::new(start, end, EasingFunction::Linear);
    assert_eq!(animator.value_at(100).unwrap(), [0.1, 1.0]);

    let animator = ChartAnimator::new(
        series(&[(-0.2, 1e20)]),
        series(&[(0.1, 1.0), (7.0, 7.0)]),
        EasingFunction::Linear,
    );
    assert_eq!(animator.value_at(100).unwrap().as_slice(), [to]);
}

// --- ends that are far apart or not finite ---------------------------------

#[test]
fn widest_finite_range_gives_no_nan_or_infinity() {
    for (from, to) in [(f32::MIN, f32::MAX), (f32::MAX, f32::MIN)] {
        let animator = ChartAnimator::new(from, to, EasingFunction::Linear);
        assert_eq!(animator.value_at(0), Some(from));
        assert_eq!(animator.value_at(50), Some(0.0));
        assert_eq!(animator.value_at(100), Some(to));
        for progress in 0..=100 {
            assert!(animator.value_at(progress).unwrap().is_finite());
        }

        let point = Point2D::new(from, to);
        let other = Point2D::new(to, from);
        assert_eq!(point.interpolate(other, 0.0), Some(point));
        assert_eq!(point.interpolate(other, 0.5), Some(Point2D::new(0.0, 0.0)));
        assert_eq!(point.interpolate(other, 1.0), Some(other));
        assert_eq!(
            values(&[from]).interpolate(values(&[to]), 0.5).unwrap(),
            [0.0]
        );
    }
}

/// What the docs of `Interpolatable` say about NaN and infinite ends.
#[test]
fn non_finite_ends_behave_as_documented() {
    let inf = f32::INFINITY;
    let nan = f32::NAN;
    for (from, to) in [(nan, 1.0), (1.0, nan), (inf, 1.0), (1.0, inf), (-inf, inf)] {
        let at = |t| from.interpolate(to, t).unwrap();
        assert_eq!(at(0.0).to_bits(), from.to_bits(), "{from} -> {to}");
        assert_eq!(at(1.0).to_bits(), to.to_bits(), "{from} -> {to}");
    }
    assert!(nan.interpolate(1.0, 0.5).unwrap().is_nan());
    assert!(1.0f32.interpolate(nan, 0.5).unwrap().is_nan());
    assert!(inf.interpolate(1.0, 0.5).unwrap().is_nan());
    assert!(inf.interpolate(inf, 0.5).unwrap().is_nan());
    assert!((-inf).interpolate(inf, 0.5).unwrap().is_nan());
    assert_eq!(1.0f32.interpolate(inf, 0.5), Some(inf));
    assert_eq!(1.0f32.interpolate(-inf, 0.5), Some(-inf));
}

// --- everything strictly between the ends is unchanged ---------------------

#[test]
fn results_between_the_ends_match_the_old_formulas() {
    fn old_f32(from: f32, to: f32, t: f32) -> f32 {
        from + (to - from) * t
    }
    fn old_i32(from: i32, to: i32, t: f32) -> i32 {
        let delta = (i64::from(to) - i64::from(from)) as f32;
        i64::from(from)
            .saturating_add((delta * t) as i64)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    }

    const FLOATS: [f32; 12] = [
        -1e30,
        -1e20,
        -1234.5,
        -0.2,
        -1e-20,
        0.0,
        0.1,
        1.0,
        3.3,
        320.0,
        16_777_216.0,
        1e30,
    ];
    const INTS: [i32; 9] = [
        i32::MIN,
        -16_777_219,
        -101,
        -1,
        0,
        7,
        4097,
        16_777_219,
        i32::MAX,
    ];

    // Every eased progress of an animator strictly between its ends, and a few
    // values outside the range.
    let mut progresses = [0.0f32; 99 * 4 + 3];
    for (i, t) in progresses.iter_mut().enumerate().take(99 * 4) {
        *t = EASINGS[i / 99].apply((i % 99 + 1) as f32 / 100.0);
        assert!(*t > 0.0 && *t < 1.0);
    }
    progresses[396..].copy_from_slice(&[-0.5, 1.0 / 3.0, 1.5]);

    for t in progresses {
        for from in FLOATS {
            for to in FLOATS {
                let expected = old_f32(from, to, t).to_bits();
                let back = old_f32(to, from, t).to_bits();
                let at = format_args!("{from} -> {to} at {t}");
                assert_eq!(from.interpolate(to, t).unwrap().to_bits(), expected, "{at}");

                let point = Point2D::new(from, to)
                    .interpolate(Point2D::new(to, from), t)
                    .unwrap();
                assert_eq!((point.x.to_bits(), point.y.to_bits()), (expected, back));

                let vec = values(&[from]).interpolate(values(&[to]), t).unwrap();
                assert_eq!(vec[0].to_bits(), expected, "{at}");

                let line = series(&[(from, to)])
                    .interpolate(series(&[(to, from)]), t)
                    .unwrap();
                let point = line.as_slice()[0];
                assert_eq!((point.x.to_bits(), point.y.to_bits()), (expected, back));
            }
        }
        for from in INTS {
            for to in INTS {
                let expected = old_i32(from, to, t);
                assert_eq!(from.interpolate(to, t), Some(expected), "{from} {to} {t}");
                assert_eq!(
                    IntPoint::new(from, to).interpolate(IntPoint::new(to, from), t),
                    Some(IntPoint::new(expected, old_i32(to, from, t)))
                );
            }
        }
    }
}
