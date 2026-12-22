//! `UnifiedStreamingBuffer::bounds()` after `update_config` changes
//! `auto_scale`.
#![cfg(feature = "animations")]

use embedded_charts::data::bounds::calculate_bounds;
use embedded_charts::data::streaming::*;
use embedded_charts::data::Point2D;

type B = UnifiedStreamingBuffer<16>;

fn cfg(auto_scale: bool) -> StreamingConfig {
    StreamingConfig::new().with_auto_scale(auto_scale)
}

fn buffer(auto_scale: bool) -> B {
    B::with_config(cfg(auto_scale))
}

fn push(buf: &mut B, x: f32, y: f32) {
    buf.push(Point2D::new(x, y)).unwrap();
}

fn parts(buf: &B) -> Option<(f32, f32, f32, f32)> {
    buf.bounds().map(|b| (b.min_x, b.max_x, b.min_y, b.max_y))
}

#[test]
fn switching_auto_scale_off_drops_the_bounds() {
    let mut buf = buffer(true);
    push(&mut buf, 0.0, 0.0);
    buf.update_config(cfg(false));
    assert_eq!(parts(&buf), None);
    push(&mut buf, 100.0, 100.0);
    assert_eq!(parts(&buf), None);
}

#[test]
fn switching_auto_scale_on_gives_the_bounds_of_the_stored_points() {
    let mut buf = buffer(false);
    push(&mut buf, 1.0, 1.0);
    push(&mut buf, -2.0, 3.0);
    buf.update_config(cfg(true));
    assert_eq!(parts(&buf), Some((-2.0, 1.0, 1.0, 3.0)));
}

#[test]
fn bounds_follow_further_pushes_after_switching_on() {
    let mut buf = buffer(false);
    for i in 0..16u8 {
        push(&mut buf, f32::from(i), f32::from(i));
    }
    buf.update_config(cfg(true));
    // Evicts (0, 0), which lies on the minimum of the recalculated bounds.
    push(&mut buf, 16.0, 16.0);
    assert_eq!(parts(&buf), Some((1.0, 16.0, 1.0, 16.0)));
    let want = calculate_bounds(buf.data()).unwrap();
    assert_eq!(buf.bounds().unwrap().min_x, want.min_x);
}

#[test]
fn switching_auto_scale_on_without_points_gives_none() {
    let mut buf = buffer(false);
    buf.update_config(cfg(true));
    assert_eq!(parts(&buf), None);
    push(&mut buf, 2.0, 5.0);
    assert_eq!(parts(&buf), Some((2.0, 2.0, 5.0, 5.0)));
}

#[test]
fn an_unrelated_change_keeps_the_bounds() {
    let mut buf = buffer(true);
    push(&mut buf, 1.0, 2.0);
    push(&mut buf, 3.0, 4.0);
    buf.update_config(cfg(true).with_memory_threshold(50.0));
    assert_eq!(parts(&buf), Some((1.0, 3.0, 2.0, 4.0)));
}

#[test]
fn an_unrelated_change_keeps_the_previous_bounds_of_a_nan_window() {
    let mut buf = buffer(true);
    push(&mut buf, 1.0, 2.0);
    push(&mut buf, 3.0, 4.0);
    // Fill the window with NaN points only, so that no stored point has
    // bounds and the previous ones are kept.
    for _ in 0..16 {
        push(&mut buf, f32::NAN, f32::NAN);
    }
    assert!(calculate_bounds(buf.data()).is_err());
    let before = parts(&buf);
    assert!(before.is_some());
    buf.update_config(cfg(true).with_memory_threshold(50.0));
    assert_eq!(parts(&buf), before);
}
