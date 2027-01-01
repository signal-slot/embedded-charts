//! `UnifiedStreamingBuffer::bounds()` with a config copied from another
//! buffer, which carries that buffer's private note that its window is sorted
//! by x.
#![cfg(feature = "animations")]

use embedded_charts::data::bounds::calculate_bounds;
use embedded_charts::data::streaming::*;
use embedded_charts::data::Point2D;

type B = UnifiedStreamingBuffer<4>;

const UNSORTED: [(f32, f32); 4] = [(1.0, 5.0), (7.0, 1.0), (3.0, 9.0), (8.0, 4.0)];
const SORTED: [(f32, f32); 4] = [(1.0, 5.0), (3.0, 1.0), (7.0, 9.0), (8.0, 4.0)];

fn cfg(auto_scale: bool) -> StreamingConfig {
    StreamingConfig::new().with_auto_scale(auto_scale)
}

fn push(buf: &mut B, x: f32, y: f32) {
    buf.push(Point2D::new(x, y)).unwrap();
}

fn fill(buf: &mut B, points: &[(f32, f32)]) {
    for &(x, y) in points {
        push(buf, x, y);
    }
}

/// The config of a buffer whose window is sorted by x.
fn copied_config() -> StreamingConfig {
    let mut source = B::with_config(cfg(true));
    fill(&mut source, &[(1.0, 1.0), (2.0, 2.0), (3.0, 3.0)]);
    *source.config()
}

fn parts(buf: &B) -> (f32, f32, f32, f32) {
    let b = buf.bounds().unwrap();
    (b.min_x, b.max_x, b.min_y, b.max_y)
}

fn assert_exact(buf: &B) {
    let w = calculate_bounds(buf.data()).unwrap();
    assert_eq!(parts(buf), (w.min_x, w.max_x, w.min_y, w.max_y));
}

/// Pushes points with increasing and then with unordered x, checking the
/// bounds after each push.
fn push_more(buf: &mut B) {
    for (x, y) in [
        (10.0, 6.0),
        (11.0, 5.0),
        (12.0, 5.5),
        (13.0, 5.2),
        (2.0, 5.1),
        (14.0, 5.3),
        (6.0, 5.4),
        (15.0, 5.0),
        (16.0, 5.0),
        (17.0, 5.0),
    ] {
        push(buf, x, y);
        assert_exact(buf);
    }
}

#[test]
fn copied_config_on_an_unsorted_window() {
    let mut buf = B::with_config(cfg(false));
    fill(&mut buf, &UNSORTED);
    buf.update_config(copied_config());
    assert_exact(&buf);
    // Evicts (1, 5), which is on min_x only.
    push(&mut buf, 9.0, 5.0);
    assert_eq!(buf.bounds().unwrap().min_x, 3.0);
    assert_exact(&buf);
    push_more(&mut buf);
}

#[test]
fn copied_config_on_a_sorted_window() {
    let mut buf = B::with_config(cfg(false));
    fill(&mut buf, &SORTED);
    buf.update_config(copied_config());
    assert_exact(&buf);
    push(&mut buf, 9.0, 5.0);
    assert_exact(&buf);
    push_more(&mut buf);
}

#[test]
fn with_config_and_a_copied_config() {
    let mut buf = B::with_config(copied_config());
    for (x, y) in UNSORTED {
        push(&mut buf, x, y);
        assert_exact(&buf);
    }
    push(&mut buf, 9.0, 5.0);
    assert_exact(&buf);
    push_more(&mut buf);
}

#[test]
fn reset_with_config_and_a_copied_config() {
    let mut buf = B::with_config(cfg(true));
    fill(&mut buf, &SORTED);
    buf.reset_with_config(copied_config());
    for (x, y) in UNSORTED {
        push(&mut buf, x, y);
        assert_exact(&buf);
    }
    push(&mut buf, 9.0, 5.0);
    assert_exact(&buf);
    push_more(&mut buf);
}
