//! `UnifiedStreamingBuffer::bounds()` must equal a fresh `calculate_bounds`
//! over the window after every push (bit for bit), including pushes that evict
//! the point on a bound, ties, NaN points and auto-scale toggling.
#![cfg(feature = "animations")]

use embedded_charts::data::bounds::calculate_bounds;
use embedded_charts::data::streaming::*;
use embedded_charts::data::Point2D;

/// Expected bounds: a fresh `calculate_bounds`, or none when the window has no
/// valid point (it errs).
fn check<const N: usize>(buf: &UnifiedStreamingBuffer<N>) {
    let want = calculate_bounds(buf.data()).ok();
    match (buf.bounds(), want) {
        (Some(a), Some(b)) => {
            assert_eq!(a.min_x.to_bits(), b.min_x.to_bits());
            assert_eq!(a.max_x.to_bits(), b.max_x.to_bits());
            assert_eq!(a.min_y.to_bits(), b.min_y.to_bits());
            assert_eq!(a.max_y.to_bits(), b.max_y.to_bits());
        }
        (None, None) => {}
        (a, b) => panic!("bounds {a:?} != {b:?}"),
    }
}

fn run<const N: usize>(seq: &[(f32, f32)]) {
    let mut buf = UnifiedStreamingBuffer::<N>::with_config(cfg(true));
    for &(x, y) in seq {
        push_check(&mut buf, x, y);
    }
}

fn sequences(n: usize) -> Vec<Vec<(f32, f32)>> {
    let f = |i: usize| i as f32;
    let mut v = Vec::new();
    // monotonic up and down
    v.push((0..n).map(|i| (f(i), f(i))).collect());
    v.push((0..n).map(|i| (-f(i), 100.0 - f(i))).collect());
    // oldest is min, then max, then both
    v.push(
        (0..n)
            .map(|i| (f(i), if i % 8 == 0 { -50.0 } else { f(i % 5) }))
            .collect(),
    );
    v.push(
        (0..n)
            .map(|i| (f(i), if i % 8 == 0 { 50.0 } else { f(i % 5) }))
            .collect(),
    );
    v.push(
        (0..n)
            .map(|i| (f(i), if i % 4 == 0 { 50.0 } else { -50.0 }))
            .collect(),
    );
    // ties on the bounds, constant series
    v.push((0..n).map(|i| (f(i % 3), f(i % 2))).collect());
    v.push((0..n).map(|_| (1.0, 1.0)).collect());
    // signed zeros
    v.push(
        (0..n)
            .map(|i| {
                (
                    if i % 2 == 0 { 0.0 } else { -0.0 },
                    if i % 3 == 0 { -0.0 } else { 0.0 },
                )
            })
            .collect(),
    );
    // pseudo-random
    let mut s = 12345u32;
    v.push(
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                let a = (s >> 16) as f32 % 17.0;
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                ((s >> 16) as f32 % 11.0, a)
            })
            .collect(),
    );
    // NaN and infinities mixed in
    v.push(
        (0..n)
            .map(|i| match i % 7 {
                3 => (f32::NAN, f(i)),
                5 => (f(i), f32::NAN),
                6 => (f(i), f32::INFINITY),
                4 => (f32::NEG_INFINITY, f(i)),
                _ => (f(i % 9), f(i % 4)),
            })
            .collect(),
    );
    // all NaN, then valid points
    v.push(
        (0..n)
            .map(|i| {
                if i < 10 {
                    (f32::NAN, f32::NAN)
                } else {
                    (f(i), f(i))
                }
            })
            .collect(),
    );
    // valid points, then all NaN until the window has none left
    v.push(
        (0..n)
            .map(|i| if i < 3 { (f(i), f(i)) } else { (f32::NAN, 1.0) })
            .collect(),
    );
    v
}

#[test]
fn bounds_match_rescan_small_windows() {
    for seq in sequences(60) {
        run::<4>(&seq);
        run::<8>(&seq);
        run::<1>(&seq);
    }
}

#[test]
fn bounds_match_rescan_n256() {
    for seq in sequences(800) {
        run::<256>(&seq);
    }
}

/// y that stays off the bounds for half of the evictions (in windows of 4 and
/// more), so that a push reaches the upkeep of the x bounds.
fn inner_y(i: usize) -> f32 {
    [1.0, 0.0, 2.0, 3.0][i % 4]
}

fn run_windows(seq: &[(f32, f32)]) {
    run::<1>(seq);
    run::<2>(seq);
    run::<4>(seq);
    run::<5>(seq);
    run::<8>(seq);
    run::<16>(seq);
}

#[test]
fn x_bounds_follow_increasing_and_equal_x_over_a_wrapped_window() {
    let increasing: Vec<_> = (0..80).map(|i| (i as f32, inner_y(i))).collect();
    run_windows(&increasing);
    // runs of equal x, and one x for the whole series
    let steps: Vec<_> = (0..80).map(|i| ((i / 3) as f32, inner_y(i))).collect();
    run_windows(&steps);
    let equal: Vec<_> = (0..80).map(|i| (7.0, inner_y(i))).collect();
    run_windows(&equal);
}

#[test]
fn x_bounds_after_a_late_point_and_its_eviction() {
    // Late by a little (the point before the oldest one left has an inner y,
    // so its eviction is not hidden by a rescan for y), below every x in the
    // window, and equal to an old x.
    for late in [36.5, 38.5, -1.0, 34.0] {
        for at in 40..44 {
            let seq: Vec<_> = (0..80)
                .map(|i| (if i == at { late } else { i as f32 }, inner_y(i)))
                .collect();
            run_windows(&seq);
        }
    }
}

#[test]
fn x_bounds_keep_the_sign_of_zero() {
    let zeros = [0.0, -0.0];
    // every order of the signs in runs of one to three points
    for run_length in 1..4 {
        let seq: Vec<_> = (0..80)
            .map(|i| (zeros[(i / run_length) % 2], inner_y(i)))
            .collect();
        run_windows(&seq);
    }
    // the oldest x is one zero, then the other, below increasing x
    let seq: Vec<_> = (0..80)
        .map(|i| {
            let x = if i < 24 {
                zeros[(i / 5) % 2]
            } else {
                (i - 24) as f32
            };
            (x, inner_y(i))
        })
        .collect();
    run_windows(&seq);
}

#[test]
fn x_bounds_skip_nan_points_at_the_oldest_end() {
    for gap in 1..7 {
        let seq: Vec<_> = (0..80)
            .map(|i| {
                if i % 11 < gap {
                    if i % 2 == 0 {
                        (f32::NAN, inner_y(i))
                    } else {
                        (i as f32, f32::NAN)
                    }
                } else {
                    (i as f32, inner_y(i))
                }
            })
            .collect();
        run_windows(&seq);
    }
}

#[test]
fn evicting_a_nan_point_whose_x_equals_max_x_keeps_max_x() {
    let mut buf = UnifiedStreamingBuffer::<3>::new();
    push_check(&mut buf, 5.0, f32::NAN);
    push_check(&mut buf, 1.0, 0.0);
    push_check(&mut buf, 5.0, 0.0);
    // evicts the first point, which was never part of the bounds
    push_check(&mut buf, f32::NAN, f32::NAN);
}

#[test]
fn x_bounds_after_auto_scale_was_off() {
    let mut buf = UnifiedStreamingBuffer::<8>::with_config(cfg(true));
    for i in 0..20 {
        push_check(&mut buf, i as f32, inner_y(i));
    }
    // unsorted points arrive while nothing tracks the bounds or the order
    buf.update_config(cfg(false));
    for (i, x) in [50.0, 10.0, 40.0, 30.0].into_iter().enumerate() {
        buf.push(Point2D::new(x, inner_y(i))).unwrap();
    }
    buf.update_config(cfg(true));
    for i in 0..20 {
        push_check(&mut buf, 60.0 + i as f32, inner_y(i));
    }
}

#[test]
fn bounds_after_clear_reset_and_auto_scale_toggle() {
    let mut buf = UnifiedStreamingBuffer::<4>::with_config(cfg(true));
    for i in 0..6 {
        push_check(&mut buf, i as f32, i as f32);
    }
    // pushes with auto-scale off leave bounds untouched; turning it back on
    // must resynchronise on the next push.
    buf.update_config(cfg(false));
    for i in 0..10 {
        buf.push(Point2D::new(100.0 + i as f32, -(i as f32)))
            .unwrap();
    }
    buf.update_config(cfg(true));
    push_check(&mut buf, 200.0, 0.0);
    buf.clear();
    assert!(buf.bounds().is_none());
    for i in 0..9 {
        push_check(&mut buf, -(i as f32), 3.0);
    }
    buf.reset_with_config(cfg(true));
    assert!(buf.bounds().is_none());
    for i in 0..9 {
        push_check(&mut buf, i as f32, 1.0);
    }
}

/// Auto-scale as given; the memory threshold is lifted so a full window
/// keeps accepting pushes (evictions are the point of these tests).
fn cfg(auto_scale: bool) -> StreamingConfig {
    StreamingConfig::new()
        .with_auto_scale(auto_scale)
        .with_memory_threshold(101.0)
}

/// Push, then compare `bounds()` with the oracle.
fn push_check<const N: usize>(buf: &mut UnifiedStreamingBuffer<N>, x: f32, y: f32) {
    buf.push(Point2D::new(x, y)).unwrap();
    check(buf);
}
